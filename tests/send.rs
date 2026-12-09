//! # The exchange
//!
//! The transport every coroutine delegates to, on the scripted host: the
//! request as asked, the empty success body, the redirect refusal, a host
//! failure and the refusal of a request that would split.

mod scripted;

use io_free::net::connect::NetProfile;
use io_gpeople::v1::send::{
    GpeopleNoResponse, GpeopleSendError, gpeople_api_url, gpeople_request, gpeople_request_with,
    gpeople_send,
};
use io_http::{
    coroutine::{HttpSendError, HttpYield},
    rfc9110::request::HttpRequest,
    rfc9112::send::Http11SendError,
};
use secrecy::SecretString;
use serde_json::Value;

use crate::scripted::*;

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
