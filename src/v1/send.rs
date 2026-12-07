//! The exchange every People coroutine runs.
//!
//! [`gpeople_request`], [`gpeople_request_json`] and
//! [`gpeople_request_with`] build the authorized request (the
//! `Authorization` header value, JSON in and out); [`gpeople_send`] asks it
//! with one [`HttpSend`] and parses either the 2xx body or the People error
//! envelope into [`GpeopleSendError`]. A 3xx fails with
//! [`GpeopleSendError::UnexpectedRedirect`]: People calls follow no
//! redirect.
//!
//! People API reference: <https://developers.google.com/people/api/rest>.
//!
//! # Example
//!
//! A raw call, as a passthrough command would send one:
//!
//! ```rust,no_run
//! # #[cfg(feature = "std")]
//! # fn main() {
//! use io_gpeople::v1::{
//!     client::{GpeopleClient, GpeopleClientStd, IO},
//!     send::{gpeople_api_url, gpeople_request, gpeople_send},
//! };
//! use secrecy::SecretString;
//! use serde_json::Value;
//!
//! let http_auth = SecretString::from("Bearer token");
//! let opts = Default::default();
//! let mut client = GpeopleClientStd::new(http_auth.clone(), opts);
//! let mut url = gpeople_api_url(&["people", "me"]).unwrap();
//! url.query_pairs_mut().append_pair("personFields", "names");
//! let request = gpeople_request(&http_auth, "GET", url).unwrap();
//! let me: Value = client.run(gpeople_send(IO, request)).unwrap();
//!
//! println!("{me}");
//! # }
//! # #[cfg(not(feature = "std"))]
//! # fn main() {}
//! ```

use core::fmt;

use alloc::{
    boxed::Box,
    format,
    string::{String, ToString},
    vec::Vec,
};

use io_free::{io::Io, vocab::Yields};
use io_http::{
    coroutine::{HttpSend, HttpSendError, HttpSendParams, http_send},
    rfc3986::{
        path::{HttpUrlBuildError, http_url_build},
        query::{HttpQuerySerializeError, http_query_field_serialize},
        redact::HttpUrlLog,
    },
    rfc9110::{request::HttpRequest, response::HttpResponse, send::HttpRedirect},
    rfc9112::send::Http11SendError,
};
use log::{debug, trace};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use url::Url;

/// Base URL for the Google People API v1.
pub const GPEOPLE_API_BASE: &str = "https://people.googleapis.com/v1/";

/// The People API URL of `segments` under [`GPEOPLE_API_BASE`], each one
/// percent-encoded as a single path segment, so that an identifier can
/// never read as a path separator, a query or a fragment. A method rides
/// on the last segment (`people:batchGet`).
///
/// A segment the URL would drop or resolve names no resource and is
/// refused: an empty one, `.`, `..`, or one holding a tab or a line
/// break.
pub fn gpeople_api_url(segments: &[&str]) -> Result<Url, GpeopleSendError> {
    http_url_build(GPEOPLE_API_BASE, segments).map_err(|err| match err {
        HttpUrlBuildError::InvalidBaseUrl(err, _) => GpeopleSendError::ParseUrl(err),
        HttpUrlBuildError::InvalidSegment(segment) => {
            let reason = format!("path segment {segment:?} would not reach the server");
            GpeopleSendError::InvalidRequest(reason)
        }
    })
}

/// Joins field mask values into the comma-separated string the People
/// API expects for a `personFields`-style mask.
///
/// A value that is not a unit enum variant or a scalar is refused.
pub fn to_field_mask<T: Serialize>(fields: &[T]) -> Result<String, GpeopleSendError> {
    let names: Vec<String> = http_query_field_serialize("", fields)?
        .into_iter()
        .map(|(_, name)| name)
        .collect();

    Ok(names.join(","))
}

/// The People API URL of the `<collection>/<id>` resource name, then `tail`
/// (a `:method`, a `/sub:method` or nothing), the id one encoded segment.
pub(crate) fn resource_url(
    collection: &str,
    resource_name: &str,
    tail: &str,
) -> Result<Url, GpeopleSendError> {
    let invalid = || {
        let err = format!("Resource name {resource_name:?} is not {collection}/<id>");
        GpeopleSendError::InvalidRequest(err)
    };

    let id = resource_name
        .strip_prefix(collection)
        .and_then(|name| name.strip_prefix('/'))
        .filter(|id| !matches!(*id, "" | "." | ".."))
        .ok_or_else(invalid)?;

    let mut tail = tail.split('/');
    let last = format!("{id}{}", tail.next().unwrap_or_default());
    let segments = [collection, last.as_str()].into_iter().chain(tail);

    http_url_build(GPEOPLE_API_BASE, segments).map_err(|err| match err {
        HttpUrlBuildError::InvalidBaseUrl(err, _) => GpeopleSendError::ParseUrl(err),
        HttpUrlBuildError::InvalidSegment(_) => invalid(),
    })
}

/// Placeholder response type for People API operations that return no body
/// (e.g. DELETE).
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq)]
pub struct GpeopleNoResponse;

impl<'de> Deserialize<'de> for GpeopleNoResponse {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let _ = serde::de::IgnoredAny::deserialize(deserializer)?;
        Ok(Self)
    }
}

/// Errors that can occur during a People exchange.
pub enum GpeopleSendError {
    /// The HTTP exchange failed: the connection could not open
    /// ([`HttpSendError::Connect`]), was lost ([`HttpSendError::Net`]),
    /// or the response could not be read; or the request was refused
    /// before any byte of it was sent ([`HttpSendError::is_refused`]),
    /// its head apart, which fails with [`Self::InvalidRequest`].
    Send(HttpSendError),
    /// The request body could not be serialized to JSON.
    SerializeRequest(serde_json::Error),
    /// The response body could not be deserialized from JSON.
    ParseResponse(serde_json::Error),
    /// The request URL could not be built.
    ParseUrl(url::ParseError),
    /// A request parameter was refused before anything was asked.
    InvalidRequest(String),
    /// The API returned a non-2xx status with an error envelope.
    Api(Box<GpeopleApiError>),
    /// The server answered with a redirect, to this URL, which is never
    /// followed.
    UnexpectedRedirect(Url),
}

impl fmt::Display for GpeopleSendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Send(_) => write!(f, "People HTTP request failed"),
            Self::SerializeRequest(_) => write!(f, "People request serialization failed"),
            Self::ParseResponse(_) => write!(f, "People response parsing failed"),
            Self::ParseUrl(_) => write!(f, "People URL parsing failed"),
            Self::InvalidRequest(reason) => write!(f, "Invalid People request: {reason}"),
            Self::Api(err) => fmt::Display::fmt(err, f),
            Self::UnexpectedRedirect(url) => {
                let url = HttpUrlLog(url.as_str());
                write!(f, "People server returned an unexpected redirect to {url}")
            }
        }
    }
}

impl core::error::Error for GpeopleSendError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Send(err) => Some(err),
            Self::SerializeRequest(err) | Self::ParseResponse(err) => Some(err),
            Self::ParseUrl(err) => Some(err),
            Self::Api(err) => err.source(),
            Self::InvalidRequest(_) | Self::UnexpectedRedirect(_) => None,
        }
    }
}

impl From<HttpSendError> for GpeopleSendError {
    fn from(err: HttpSendError) -> Self {
        Self::Send(err)
    }
}

impl From<url::ParseError> for GpeopleSendError {
    fn from(err: url::ParseError) -> Self {
        Self::ParseUrl(err)
    }
}

impl From<HttpQuerySerializeError> for GpeopleSendError {
    fn from(err: HttpQuerySerializeError) -> Self {
        Self::InvalidRequest(err.to_string())
    }
}

impl fmt::Debug for GpeopleSendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Send(err) => f.debug_tuple("Send").field(err).finish(),
            Self::SerializeRequest(err) => f.debug_tuple("SerializeRequest").field(err).finish(),
            Self::ParseResponse(err) => f.debug_tuple("ParseResponse").field(err).finish(),
            Self::ParseUrl(err) => f.debug_tuple("ParseUrl").field(err).finish(),
            Self::InvalidRequest(reason) => f.debug_tuple("InvalidRequest").field(reason).finish(),
            Self::Api(err) => f.debug_tuple("Api").field(err).finish(),
            Self::UnexpectedRedirect(url) => {
                let url = HttpUrlLog(url.as_str());
                f.debug_tuple("UnexpectedRedirect").field(&url).finish()
            }
        }
    }
}

impl GpeopleSendError {
    /// Return the API error when People answered with a non-2xx status.
    pub fn api(&self) -> Option<&GpeopleApiError> {
        match self {
            Self::Api(err) => Some(err.as_ref()),
            _ => None,
        }
    }

    /// Return the HTTP status code if this is an [`GpeopleSendError::Api`]
    /// error, otherwise `None`.
    pub fn status(&self) -> Option<u16> {
        self.api().map(|err| err.status)
    }

    /// Return `true` if the error is an API error worth retrying later
    /// ([`GpeopleApiError::is_retryable`]).
    pub fn is_retryable(&self) -> bool {
        self.api().is_some_and(GpeopleApiError::is_retryable)
    }

    /// Return `true` if the error is a rate limit answer
    /// ([`GpeopleApiError::is_rate_limited`]).
    pub fn is_rate_limited(&self) -> bool {
        self.api().is_some_and(GpeopleApiError::is_rate_limited)
    }

    /// Return `true` if the target of the request does not exist (404).
    pub fn is_not_found(&self) -> bool {
        self.status() == Some(404)
    }

    /// Return `true` if a sync token was refused as expired
    /// ([`GpeopleApiError::is_sync_token_expired`]): the caller must
    /// start over with a full listing, without a sync token.
    pub fn is_sync_token_expired(&self) -> bool {
        self.api()
            .is_some_and(GpeopleApiError::is_sync_token_expired)
    }
}

/// The People error envelope, read from a non-2xx answer.
///
/// Google answers errors as
/// `{"error":{"code":400,"message":"...","errors":[{"reason":"failedPrecondition",...}],"status":"FAILED_PRECONDITION","details":[{"reason":"EXPIRED_SYNC_TOKEN",...}]}}`;
/// the reasons and statuses are kept so callers match on codes rather
/// than on the message text.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct GpeopleApiError {
    /// The effective status code: `error.code` when present, the HTTP
    /// status otherwise.
    pub status: u16,
    /// The error message, from the envelope or the raw body.
    pub message: String,
    /// The reasons of `error.errors[]`, in order, such as
    /// `rateLimitExceeded` or `failedPrecondition`.
    pub reasons: Vec<String>,
    /// The canonical status of `error.status`, such as `NOT_FOUND`,
    /// `FAILED_PRECONDITION` or `RESOURCE_EXHAUSTED`.
    pub google_status: Option<String>,
    /// The reasons of `error.details[]` (`google.rpc.ErrorInfo`), such
    /// as `EXPIRED_SYNC_TOKEN` or `RATE_LIMIT_EXCEEDED`.
    pub detail_reasons: Vec<String>,
    /// The method of the refused request, as sent: [`gpeople_send`]
    /// fills it in, [`Self::parse`] leaves it empty.
    pub method: String,
}

impl fmt::Display for GpeopleApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            status, message, ..
        } = self;

        write!(f, "People API returned HTTP {status}: {message}")
    }
}

impl core::error::Error for GpeopleApiError {}

impl GpeopleApiError {
    /// Read the People error envelope out of a non-2xx answer, falling
    /// back to the raw body as message.
    ///
    /// It does not tell the method of the request: the exchange fills
    /// it in.
    pub fn parse(http_status: u16, body: &[u8]) -> Self {
        let (status, message) = parse_api_error(http_status, body);
        let mut err = Self {
            status,
            message,
            ..Default::default()
        };

        if let Ok(envelope) = serde_json::from_slice::<ErrorEnvelope>(body) {
            let error = envelope.error;
            err.reasons = error.errors.into_iter().filter_map(|e| e.reason).collect();
            err.google_status = error.status;
            err.detail_reasons = error.details.into_iter().filter_map(|d| d.reason).collect();
        }

        err
    }

    /// Return `true` if `reason` is one of [`Self::reasons`] or
    /// [`Self::detail_reasons`].
    pub fn has_reason(&self, reason: &str) -> bool {
        self.reasons
            .iter()
            .chain(&self.detail_reasons)
            .any(|r| r == reason)
    }

    /// Return `true` if Google throttled the request: a 429, a
    /// `RESOURCE_EXHAUSTED` status, or a 403 whose reason is
    /// `rateLimitExceeded`, `userRateLimitExceeded`, `quotaExceeded` or
    /// `RATE_LIMIT_EXCEEDED`.
    ///
    /// The daily quota (`dailyLimitExceeded`) is not a rate limit:
    /// waiting a minute does not lift it.
    pub fn is_rate_limited(&self) -> bool {
        if self.status == 429 || self.google_status.as_deref() == Some("RESOURCE_EXHAUSTED") {
            return true;
        }

        self.status == 403
            && [
                "rateLimitExceeded",
                "userRateLimitExceeded",
                "quotaExceeded",
                "RATE_LIMIT_EXCEEDED",
            ]
            .iter()
            .any(|reason| self.has_reason(reason))
    }

    /// Return `true` if the request is worth sending again later: rate
    /// limited ([`Self::is_rate_limited`]), whatever its method, since
    /// Google took none of it; or a transient 5xx (500, 502, 503, 504) to
    /// a safe method (GET, HEAD, OPTIONS, TRACE).
    ///
    /// A write answered by a 5xx may have landed, so it is not worth
    /// sending again as it is: read the resource again first. An error
    /// whose [`Self::method`] is empty, built by [`Self::parse`], reads
    /// as a write.
    pub fn is_retryable(&self) -> bool {
        let transient = matches!(self.status, 500 | 502 | 503 | 504);
        let safe = matches!(self.method.as_str(), "GET" | "HEAD" | "OPTIONS" | "TRACE");

        self.is_rate_limited() || (transient && safe)
    }

    /// Return `true` if the target of the request does not exist (404).
    pub fn is_not_found(&self) -> bool {
        self.status == 404
    }

    /// Return `true` if a `syncToken` was refused as expired: a 410, or
    /// a 400 carrying the `EXPIRED_SYNC_TOKEN` reason. Sync tokens expire
    /// seven days after the full listing that issued them, and the caller
    /// must then list again without one.
    ///
    /// <https://developers.google.com/people/api/rest/v1/people.connections/list>
    pub fn is_sync_token_expired(&self) -> bool {
        self.status == 410 || (self.status == 400 && self.has_reason("EXPIRED_SYNC_TOKEN"))
    }
}

/// Builds an authorized, bodiless People request: `method` on `url`,
/// accepting JSON.
///
/// An `Authorization` value holding a control character is refused.
pub fn gpeople_request(
    http_auth: &SecretString,
    method: &str,
    url: Url,
) -> Result<HttpRequest, GpeopleSendError> {
    gpeople_request_with(http_auth, method, url, None, Vec::new())
}

/// Builds an authorized People request: `method` on `url` with `body` as
/// JSON.
///
/// The body is serialized first, then the header values checked as
/// [`gpeople_request_with`] does.
pub fn gpeople_request_json<B: Serialize + ?Sized>(
    http_auth: &SecretString,
    method: &str,
    url: Url,
    body: &B,
) -> Result<HttpRequest, GpeopleSendError> {
    let body = serde_json::to_vec(body).map_err(GpeopleSendError::SerializeRequest)?;
    let content_type = Some("application/json");
    gpeople_request_with(http_auth, method, url, content_type, body)
}

/// Builds an authorized People request: `method` on `url`, accepting JSON,
/// carrying `body` under `content_type` when given.
///
/// An `Authorization` value holding a control character is refused: it
/// would end the header line it rides on. The error names the header,
/// never its value. A method or a content type that would split the
/// request is refused by the host's serialiser, which [`gpeople_send`]
/// reads as [`GpeopleSendError::InvalidRequest`].
pub fn gpeople_request_with(
    http_auth: &SecretString,
    method: &str,
    url: Url,
    content_type: Option<&str>,
    body: Vec<u8>,
) -> Result<HttpRequest, GpeopleSendError> {
    let authorization = gpeople_authorization(http_auth)?;

    debug!("prepare request to send");
    trace!("method: {method}");

    let mut request = HttpRequest::get(url)
        .header("Accept", "application/json")
        .header("Authorization", authorization)
        .body(body);

    if let Some(content_type) = content_type {
        request = request.header("Content-Type", content_type);
    }

    request.method = method.into();

    Ok(request)
}

/// Sends `request` with one [`HttpSend`] and parses its 2xx JSON body
/// into `T`.
///
/// An empty 2xx body (a delete) reads as `{}`: [`GpeopleNoResponse`]
/// ignores it and struct responses fall back to their `#[serde(default)]`
/// fields, where `null` would fail every struct response with "invalid
/// type: null".
///
/// A redirect fails with [`GpeopleSendError::UnexpectedRedirect`], any
/// other non-2xx status with [`GpeopleSendError::Api`]. A head the host
/// refuses to serialise fails with [`GpeopleSendError::InvalidRequest`],
/// as one refused before it is asked.
pub async fn gpeople_send<V, T>(io: Io<V>, request: HttpRequest) -> Result<T, GpeopleSendError>
where
    V: Yields<HttpSend>,
    T: DeserializeOwned,
{
    let HttpResponse { body, .. } = gpeople_exchange(io, request).await?;

    let body = if body.is_empty() {
        b"{}".as_slice()
    } else {
        body.as_slice()
    };

    serde_json::from_slice(body).map_err(GpeopleSendError::ParseResponse)
}

/// Sends `request` with one [`HttpSend`] and gives its 2xx response.
async fn gpeople_exchange<V: Yields<HttpSend>>(
    io: Io<V>,
    request: HttpRequest,
) -> Result<HttpResponse, GpeopleSendError> {
    let url = request.url.clone();
    let method = request.method.clone();

    debug!("send people request");
    trace!("url: {}", HttpUrlLog(url.as_str()));

    let response = match http_send(io, HttpSendParams::new(request)).await {
        Ok(response) => response,
        Err(HttpSendError::Send(Http11SendError::InvalidRequest(err))) => {
            return Err(GpeopleSendError::InvalidRequest(err.to_string()));
        }
        Err(err) => return Err(err.into()),
    };

    if let Some(redirect) = HttpRedirect::from_response(&url, &response) {
        return Err(GpeopleSendError::UnexpectedRedirect(redirect.url));
    }

    if !response.status.is_success() {
        let mut err = GpeopleApiError::parse(*response.status, &response.body);
        err.method = method;
        return Err(GpeopleSendError::Api(Box::new(err)));
    }

    Ok(response)
}

#[derive(Debug, Deserialize)]
struct ErrorEnvelope {
    error: ErrorBody,
}

#[derive(Debug, Deserialize)]
struct ErrorBody {
    code: Option<u16>,
    message: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    errors: Vec<ErrorItem>,
    #[serde(default)]
    details: Vec<ErrorItem>,
}

/// One entry of `error.errors[]` or `error.details[]`, of which only the
/// reason is read.
#[derive(Debug, Deserialize)]
struct ErrorItem {
    #[serde(default)]
    reason: Option<String>,
}

/// Extract a `(status, message)` pair from a People API error response body,
/// falling back to the HTTP status and a generic message when parsing fails.
pub fn parse_api_error(http_status: u16, body: &[u8]) -> (u16, String) {
    if let Ok(envelope) = serde_json::from_slice::<ErrorEnvelope>(body) {
        let status = envelope.error.code.unwrap_or(http_status);
        let message = envelope
            .error
            .message
            .filter(|message| !message.trim().is_empty())
            .unwrap_or_else(|| String::from("unknown People API error"));
        return (status, message);
    }

    let message = summarize_body(&String::from_utf8_lossy(body));

    if message.is_empty() {
        (http_status, String::from("unknown People API error"))
    } else {
        (http_status, message)
    }
}

/// Maximum length of a summarised error body, in characters.
const SUMMARY_LEN: usize = 200;

/// Boil a body that is not an error envelope down to one readable line.
///
/// Google answers some errors with an HTML page rather than its JSON
/// envelope, and a whole page makes a poor error message. The page's own
/// `title` says what happened, so it wins; failing that the markup is
/// stripped, the whitespace collapsed and the result capped.
fn summarize_body(body: &str) -> String {
    let text = element_text(body, "title").unwrap_or_else(|| strip_markup(body));
    let text = text.trim();

    match text.char_indices().nth(SUMMARY_LEN) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_string(),
    }
}

/// The trimmed text of the first `<local>` element, when it has any.
fn element_text(body: &str, local: &str) -> Option<String> {
    let open = format!("<{local}>");
    let start = body.find(&open)? + open.len();
    let rest = &body[start..];
    let end = rest.find("</")?;
    let text = rest[..end].trim();

    (!text.is_empty()).then(|| text.to_string())
}

/// Drop every `<...>` tag and collapse the remaining whitespace.
fn strip_markup(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut in_tag = false;

    for ch in body.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if in_tag => continue,
            ch if ch.is_whitespace() => {
                if !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            ch => out.push(ch),
        }
    }

    out
}

/// The `Authorization` header value `http_auth` exposes, refused when it
/// holds a control character.
fn gpeople_authorization(http_auth: &SecretString) -> Result<String, GpeopleSendError> {
    let authorization = http_auth.expose_secret().to_string();

    if authorization.chars().any(char::is_control) {
        let message = "Authorization header value holds a control character";
        return Err(GpeopleSendError::InvalidRequest(message.to_string()));
    }

    Ok(authorization)
}

#[cfg(test)]
mod tests {
    use alloc::{format, string::ToString, vec, vec::Vec};

    use io_free::{io::Io, net::NetProfile};
    use io_http::{
        coroutine::{Http, HttpSendError, HttpYield},
        rfc9110::request::HttpRequest,
        rfc9112::send::Http11SendError,
    };
    use secrecy::SecretString;
    use serde_json::Value;

    use crate::{
        script::*,
        v1::send::{
            GpeopleNoResponse, GpeopleSendError, gpeople_api_url, gpeople_request,
            gpeople_request_with, gpeople_send,
        },
    };

    const IO: Io<Http> = Io::new();

    fn get(path: &[&str]) -> HttpRequest {
        let auth = SecretString::from("Bearer fake-token");
        let url = gpeople_api_url(path).unwrap();
        gpeople_request(&auth, "GET", url).unwrap()
    }

    /// The request asked is the one built, with the default profile, the
    /// host of its URL written by the host's serialiser.
    #[test]
    fn request_is_asked_as_built() {
        let request = get(&["people", "me"]);
        let run = script(gpeople_send::<_, Value>(IO, request), vec![ok(b"{}")]);
        let wire = run.wire();

        assert!(wire.starts_with("GET /v1/people/me HTTP/1.1\r\n"), "{wire}");
        assert!(wire.contains("host: people.googleapis.com\r\n"), "{wire}");
        assert!(
            wire.contains("Authorization: Bearer fake-token\r\n"),
            "{wire}"
        );
        assert!(wire.contains("Accept: application/json\r\n"), "{wire}");

        let HttpYield::Send(params) = &run.asked[0] else {
            panic!("expected one HttpSend");
        };
        assert_eq!(params.profile, NetProfile::default());
    }

    /// A method rides on the last segment, its colon kept.
    #[test]
    fn a_method_rides_on_the_last_segment() {
        let url = gpeople_api_url(&["people:batchGet"]).unwrap();
        assert_eq!(url.path(), "/v1/people:batchGet");

        let url = gpeople_api_url(&["contactGroups", "a/b?c#d"]).unwrap();
        assert_eq!(url.path(), "/v1/contactGroups/a%2Fb%3Fc%23d");

        let err = gpeople_api_url(&["people", ".."]).unwrap_err();
        assert!(
            matches!(err, GpeopleSendError::InvalidRequest(_)),
            "{err:?}"
        );
    }

    #[test]
    fn empty_success_body_reads_as_an_empty_object() {
        let request = get(&["people", "c1:deleteContact"]);
        let run = script(
            gpeople_send::<_, GpeopleNoResponse>(IO, request),
            vec![send(204, b"")],
        );
        assert_eq!(run.output.unwrap(), GpeopleNoResponse);

        let request = get(&["people", "c1"]);
        let run = script(gpeople_send::<_, Value>(IO, request), vec![send(200, b"")]);
        assert_eq!(run.output.unwrap(), serde_json::json!({}));
    }

    /// A redirect is a value, never followed nor handed to the host to
    /// decide; neither its message nor its `Debug` holds the userinfo or
    /// the query values of the URL it names.
    #[test]
    fn redirect_returns_unexpected_redirect() {
        let location = "https://alice:hunter2@other.example.com/v1/?token=s3cr3t";
        let request = get(&["people", "me"]);
        let reply = send_with(302, &[("Location", location)]);
        let run = script(gpeople_send::<_, Value>(IO, request), vec![reply]);

        assert!(run.decides().is_empty());

        let err = run.output.unwrap_err();
        let message = err.to_string();

        assert!(
            matches!(&err, GpeopleSendError::UnexpectedRedirect(url) if url.as_str() == location),
            "{err:?}"
        );
        assert!(!message.contains("hunter2"), "{message}");
        assert!(!message.contains("s3cr3t"), "{message}");
        let shown = "https://[REDACTED]@other.example.com/v1/?token=[REDACTED]";
        assert!(message.ends_with(shown), "{message}");

        let debug = format!("{err:?}");
        assert!(!debug.contains("hunter2"), "{debug}");
        assert!(!debug.contains("s3cr3t"), "{debug}");
        assert!(debug.contains(shown), "{debug}");
    }

    /// A 3xx carrying no location reads as its status.
    #[test]
    fn redirect_without_location_returns_api_error() {
        let request = get(&["people", "me"]);
        let run = script(gpeople_send::<_, Value>(IO, request), vec![send(302, b"")]);

        assert_eq!(run.output.unwrap_err().status(), Some(302));
    }

    #[test]
    fn host_failure_returns_send_error() {
        let request = get(&["people", "me"]);
        let reply = fail(HttpSendError::Send(Http11SendError::Eof));
        let run = script(gpeople_send::<_, Value>(IO, request), vec![reply]);

        assert!(matches!(
            run.output.unwrap_err(),
            GpeopleSendError::Send(HttpSendError::Send(Http11SendError::Eof))
        ));
    }

    /// The token is checked where the request is built, before anything
    /// is asked, and the error never quotes it.
    #[test]
    fn token_holding_a_control_character_is_refused() {
        for token in [
            "Bearer fake\r\nX-Injected: 1",
            "Bearer fake\n",
            "Bearer \0",
            "Bearer fake\t",
            "Bearer fake\u{7f}",
        ] {
            let auth = SecretString::from(token);
            let url = gpeople_api_url(&["people", "me"]).unwrap();
            let err = gpeople_request(&auth, "GET", url).unwrap_err();

            assert!(
                matches!(&err, GpeopleSendError::InvalidRequest(_)),
                "{err:?}"
            );
            assert!(!err.to_string().contains("fake"), "{err}");
        }
    }

    /// A method that is not a token is refused by the host's serialiser
    /// and read as an invalid request, as one refused before it is asked.
    #[test]
    fn head_refused_by_the_host_is_an_invalid_request() {
        use io_http::rfc9110::request::HttpRequestError;

        let auth = SecretString::from("Bearer fake-token");
        let url = gpeople_api_url(&["people", "me"]).unwrap();
        let request = gpeople_request_with(&auth, "GE T", url, None, Vec::new()).unwrap();
        let refusal = HttpRequestError::InvalidMethod("GE T".into());
        let reply = fail(HttpSendError::Send(Http11SendError::InvalidRequest(
            refusal,
        )));
        let run = script(gpeople_send::<_, Value>(IO, request), vec![reply]);

        assert!(
            matches!(run.output, Err(GpeopleSendError::InvalidRequest(_))),
            "{:?}",
            run.output
        );
    }
}
