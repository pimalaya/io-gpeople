//! # Google People std client
//!
//! [`GpeopleClientStd`], the blocking implementation of [`GpeopleClient`]:
//! io-http's [`HttpClientStd`], an [`HttpLayer`] keeping one connection
//! per origin over pimalaya-stream's [`NetHost`].
//!
//! [`HttpLayer`]: io_http::layer::HttpLayer

use core::{fmt, future::Future};

use alloc::{boxed::Box, string::String, vec::Vec};

use io_http::client::{HttpClient, HttpClientError, HttpClientStd};
use pimalaya_stream::net::NetHost;
use secrecy::SecretString;

use crate::v1::client::{GpeopleClient, connect::GpeopleClientOptions, error::GpeopleClientError};

/// Std-blocking Google People client: io-http's [`HttpClientStd`],
/// keeping one connection per origin, plus the credential.
///
/// Nothing is sent until the first method runs: the connection opens as
/// the requests need it.
///
/// The layer resends a request of a safe method (GET) once on a new
/// connection when a reused one fails before any byte of the response. A
/// write lost that way is written once and fails with the network error
/// that lost it ([`GpeopleClientError::http_send_error`]): its first
/// attempt may have landed, so read the resource again before sending it
/// again, since a landed delete or group update would then fail with a
/// 404 or an etag mismatch.
pub struct GpeopleClientStd {
    http: HttpClientStd,
    /// The `Authorization` header value added to every request
    /// (`Bearer <token>`), to replace before the token expires.
    pub http_auth: SecretString,
}

impl GpeopleClientStd {
    /// Builds a client sending `http_auth`, the whole `Authorization`
    /// header value (`Bearer <token>`), with every request, its
    /// connections opened with the TLS and the proxy of `opts` as the
    /// requests need them.
    pub fn new(http_auth: SecretString, opts: GpeopleClientOptions) -> Self {
        let GpeopleClientOptions {
            tls,
            proxy,
            read_timeout,
        } = opts;

        let alpn = tls.rustls.alpn.clone();
        let mut http = HttpClientStd::new(NetHost::new(tls, proxy));
        http.read_timeout = read_timeout;

        if !alpn.is_empty() {
            http.layer().alpn = alpn;
        }

        Self { http, http_auth }
    }

    /// Default ALPN list for People TLS handshakes: `["http/1.1"]`.
    pub fn default_alpn() -> Vec<String> {
        HttpClientStd::default_alpn()
    }

    /// The HTTP client answering the requests: its layer (ALPN, head
    /// limit, probe) and its read timeout are the People client's.
    pub fn http(&mut self) -> &mut HttpClientStd {
        &mut self.http
    }
}

impl GpeopleClient for GpeopleClientStd {
    fn run<F, T, E>(&mut self, coroutine: F) -> Result<T, GpeopleClientError>
    where
        F: Future<Output = Result<T, E>>,
        GpeopleClientError: From<E>,
    {
        let coroutine = async { Ok::<_, HttpClientError>(coroutine.await) };

        match self.http.run(coroutine) {
            Ok(output) => Ok(output?),
            Err(err) => Err(GpeopleClientError::Transport(Box::new(err))),
        }
    }

    fn http_auth(&self) -> &SecretString {
        &self.http_auth
    }
}

impl fmt::Debug for GpeopleClientStd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GpeopleClientStd")
            .field("http_auth", &self.http_auth)
            .finish_non_exhaustive()
    }
}
