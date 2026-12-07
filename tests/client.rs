//! # Client surfaces
//!
//! The client trait pair over a scripted implementor answering each
//! request with the next canned reply, the error paths a real network can
//! take, and the std client over a real connection: a loopback server
//! answers its `raw` passthrough, and a port nobody listens on fails its
//! connect.

mod scripted;

use core::{future::Future, mem};

#[cfg(feature = "std")]
use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
};

use io_free::net::NetError;
#[cfg(feature = "std")]
use io_gpeople::v1::client::{connect::GpeopleClientOptions, std::GpeopleClientStd};
use io_gpeople::v1::{
    client::{GpeopleClient, GpeopleClientAsync, error::GpeopleClientError},
    rest::people::GpeoplePersonField,
    send::{GpeopleSendError, gpeople_api_url, gpeople_request},
};
use io_http::{
    client::HttpClientError,
    coroutine::{HttpOutput, HttpSendError},
    rfc9112::send::Http11SendError,
};
#[cfg(feature = "std")]
use pimalaya_stream::proxy::Proxy;
use secrecy::SecretString;
#[cfg(feature = "std")]
use url::Url;

use crate::scripted::*;

const NAMES: &[GpeoplePersonField] = &[GpeoplePersonField::Names];

/// A client answering each request with the next canned reply, and
/// keeping the request lines it was asked.
struct Scripted {
    replies: Vec<HttpOutput<'static>>,
    lines: Vec<String>,
    http_auth: SecretString,
}

impl Scripted {
    fn new(replies: Vec<HttpOutput<'static>>) -> Self {
        Self {
            replies,
            lines: Vec::new(),
            http_auth: SecretString::from("Bearer fake-token"),
        }
    }
}

impl GpeopleClient for Scripted {
    fn run<F, T, E>(&mut self, coroutine: F) -> Result<T, GpeopleClientError>
    where
        F: Future<Output = Result<T, E>>,
        GpeopleClientError: From<E>,
    {
        let run = script(coroutine, mem::take(&mut self.replies));

        for request in run.requests() {
            let wire = request.to_http_11_vec().unwrap();
            let wire = String::from_utf8(wire).unwrap();
            self.lines.extend(wire.lines().next().map(str::to_owned));
        }

        Ok(run.output?)
    }

    fn http_auth(&self) -> &SecretString {
        &self.http_auth
    }
}

/// A method runs its coroutine over the implementor, with the
/// credential of the client.
#[test]
fn a_method_runs_over_the_implementor() {
    let mut client = Scripted::new(vec![ok(br#"{"resourceName":"people/c1"}"#)]);
    let person = client.person_get("people/c1", NAMES, &[]).unwrap();

    assert_eq!(person.resource_name, "people/c1");
    assert_eq!(
        client.lines,
        ["GET /v1/people/c1?personFields=names HTTP/1.1"]
    );
}

/// An argument refused before the request fails the method without
/// asking the transport anything.
#[test]
fn a_refused_argument_asks_nothing() {
    let mut client = Scripted::new(Vec::new());
    let err = client.contact_delete("c1").unwrap_err();

    assert!(
        matches!(
            err,
            GpeopleClientError::Send(GpeopleSendError::InvalidRequest(_))
        ),
        "{err:?}"
    );
    assert!(client.lines.is_empty());
}

/// An async client whose transport is never reached.
struct Detached {
    http_auth: SecretString,
}

impl GpeopleClientAsync for Detached {
    async fn run<F, T, E>(&mut self, coroutine: F) -> Result<T, GpeopleClientError>
    where
        F: Future<Output = Result<T, E>> + Send,
        T: Send,
        E: Send,
        GpeopleClientError: From<E>,
    {
        drop(coroutine);
        let err = GpeopleSendError::InvalidRequest("detached".into());
        Err(GpeopleClientError::Send(err))
    }

    fn http_auth(&self) -> &SecretString {
        &self.http_auth
    }
}

fn assert_send<T: Send>(_: T) {}

/// The futures of the async twin move onto a spawned task.
#[test]
fn async_methods_are_send() {
    let mut client = Detached {
        http_auth: SecretString::from("Bearer fake-token"),
    };
    let person = Default::default();
    let names = vec![String::from("people/c1")];

    assert_send(client.connection_list(NAMES, &Default::default()));
    assert_send(client.contact_update(&person, NAMES, NAMES, &[]));
    assert_send(client.contact_photo_update("people/c1", &[1], NAMES, &[]));
    assert_send(client.contact_group_member_modify("contactGroups/a", &names, &[]));
    assert_send(client.directory_search("a", NAMES, &[], &Default::default()));
    assert_send(
        client.raw::<serde_json::Value>(
            gpeople_request(
                &SecretString::from("Bearer t"),
                "GET",
                gpeople_api_url(&["people", "me"]).unwrap(),
            )
            .unwrap(),
        ),
    );
}

/// The same network failure reads the same whatever the method, and a
/// failure of the People API's own reads as none.
#[test]
fn http_send_error_tells_the_network_from_a_refusal() {
    let connect = fail(HttpSendError::Connect(NetError::TimedOut));
    let mut client = Scripted::new(vec![connect]);
    let err = client
        .contact_group_list(&[], &Default::default())
        .unwrap_err();
    assert!(
        matches!(err.http_send_error(), Some(HttpSendError::Connect(_))),
        "{err:?}"
    );

    let lost = fail(HttpSendError::Net(NetError::Eof));
    let mut client = Scripted::new(vec![lost]);
    let err = client.contact_delete("people/c1").unwrap_err();
    assert!(
        matches!(err.http_send_error(), Some(HttpSendError::Net(_))),
        "{err:?}"
    );

    let cut = fail(HttpSendError::Send(Http11SendError::Eof));
    let mut client = Scripted::new(vec![cut]);
    let err = client
        .other_contact_search("jane", NAMES, None)
        .unwrap_err();
    assert!(
        matches!(err.http_send_error(), Some(HttpSendError::Send(_))),
        "{err:?}"
    );

    let refused = fail(HttpSendError::UrlMissingHost);
    let mut client = Scripted::new(vec![refused]);
    let err = client.person_get("people/me", NAMES, &[]).unwrap_err();
    assert!(err.http_send_error().is_none(), "{err:?}");

    let mut client = Scripted::new(vec![send(403, b"")]);
    let err = client
        .contact_group_get("contactGroups/a", None, &[])
        .unwrap_err();
    assert!(err.http_send_error().is_none(), "{err:?}");
    assert!(
        matches!(&err, GpeopleClientError::Send(err) if err.status() == Some(403)),
        "{err:?}"
    );

    let transport = HttpClientError::Send(HttpSendError::Net(NetError::Interrupted));
    let err = GpeopleClientError::Transport(Box::new(transport));
    assert!(matches!(
        err.http_send_error(),
        Some(HttpSendError::Net(NetError::Interrupted))
    ));
}

/// The passthrough sends the request as it is, its credential the one
/// the caller put in it.
#[test]
fn raw_sends_the_request_as_it_is() {
    let mut client = Scripted::new(vec![ok(br#"{"resourceName":"people/me"}"#)]);
    let url = gpeople_api_url(&["people", "me"]).unwrap();
    let request = gpeople_request(client.http_auth(), "GET", url).unwrap();
    let me: serde_json::Value = client.raw(request).unwrap();

    assert_eq!(me, serde_json::json!({ "resourceName": "people/me" }));
    assert_eq!(client.lines, ["GET /v1/people/me HTTP/1.1"]);
}

/// The std client offers `http/1.1` through ALPN unless the options
/// name protocols of their own, which replace it, and reads at 60 s
/// by default.
#[cfg(feature = "std")]
#[test]
fn std_client_offers_http11_unless_the_options_name_protocols() {
    use core::time::Duration;

    let auth = SecretString::from("Bearer t");
    let mut client = GpeopleClientStd::new(auth.clone(), Default::default());
    assert_eq!(client.http().layer().alpn, ["http/1.1"]);
    assert_eq!(client.http().read_timeout, Some(Duration::from_secs(60)));

    let mut opts = GpeopleClientOptions::default();
    opts.tls.rustls.alpn = vec!["h2".to_string()];
    opts.read_timeout = None;
    let mut client = GpeopleClientStd::new(auth, opts);
    assert_eq!(client.http().layer().alpn, ["h2"]);
    assert_eq!(client.http().read_timeout, None);
}

/// The std client's `Debug` never shows the credential.
#[cfg(feature = "std")]
#[test]
fn std_client_keeps_the_token_out_of_its_debug_output() {
    let auth = SecretString::from("Bearer s3cr3t");
    let client = GpeopleClientStd::new(auth, Default::default());
    let debug = format!("{client:?}");

    assert!(!debug.contains("s3cr3t"), "{debug}");
}

/// Each message of an error's chain says its own level only: none
/// repeats the message of a source below it, which a caller prints
/// by walking `source()`.
#[test]
fn no_error_message_repeats_its_source() {
    use core::error::Error;

    let json = || serde_json::from_str::<u8>("x").unwrap_err();
    let lost = || HttpSendError::Connect(NetError::Eof);
    let url = || url::Url::parse("no scheme").unwrap_err();

    let errors: Vec<Box<dyn Error>> = vec![
        Box::new(GpeopleSendError::Send(lost())),
        Box::new(GpeopleSendError::SerializeRequest(json())),
        Box::new(GpeopleSendError::ParseResponse(json())),
        Box::new(GpeopleSendError::ParseUrl(url())),
        Box::new(GpeopleClientError::from(GpeopleSendError::Send(lost()))),
        Box::new(GpeopleClientError::Transport(Box::new(
            HttpClientError::Send(lost()),
        ))),
    ];

    for err in errors {
        let top = err.to_string();
        let mut cur = err.source();

        while let Some(source) = cur {
            assert!(
                !top.contains(&source.to_string()),
                "{top:?} repeats {source}"
            );
            cur = source.source();
        }
    }
}

/// Client of the std tests: no proxy, so the environment cannot divert
/// a loopback connection.
#[cfg(feature = "std")]
fn std_client() -> GpeopleClientStd {
    let opts = GpeopleClientOptions {
        proxy: Proxy::None,
        ..Default::default()
    };

    GpeopleClientStd::new(auth(), opts)
}

/// The std client runs a coroutine over a real connection: `raw` takes
/// any URL, so a loopback server sees the request line and the
/// credential, and its answer comes back parsed.
#[cfg(feature = "std")]
#[test]
fn std_client_runs_raw_over_loopback() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();

    let server = thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        let mut req = Vec::new();
        let mut buf = [0u8; 4096];

        while !req.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = sock.read(&mut buf).unwrap();
            assert!(n > 0, "connection closed mid-request");
            req.extend_from_slice(&buf[..n]);
        }

        let body = r#"{"resourceName":"people/me"}"#;
        let reply = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        sock.write_all(reply.as_bytes()).unwrap();
        String::from_utf8_lossy(&req).into_owned()
    });

    let mut client = std_client();
    let url = format!("http://127.0.0.1:{port}/v1/people/me");
    let url = Url::parse(&url).unwrap();
    let request = gpeople_request(client.http_auth(), "GET", url).unwrap();
    let out: serde_json::Value = client.raw(request).unwrap();

    assert_eq!(out, serde_json::json!({"resourceName": "people/me"}));

    let req = server.join().unwrap();

    assert!(
        req.starts_with("GET /v1/people/me HTTP/1.1\r\n"),
        "got: {req}"
    );
    assert!(
        req.contains("Authorization: Bearer fake-token\r\n"),
        "got: {req}"
    );
}

/// A port nobody listens on fails the std client before any byte of the
/// request is written: a connect error, never a network one.
#[cfg(feature = "std")]
#[test]
fn std_client_connect_failure_is_a_send_error() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);

    let mut client = std_client();
    let url = Url::parse(&format!("http://127.0.0.1:{port}/x")).unwrap();
    let request = gpeople_request(client.http_auth(), "GET", url).unwrap();
    let err = client.raw::<serde_json::Value>(request).unwrap_err();

    assert!(
        matches!(err.http_send_error(), Some(HttpSendError::Connect(_))),
        "got: {err:?}"
    );
}
