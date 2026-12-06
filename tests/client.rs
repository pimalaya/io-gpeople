//! Offline coverage of the std client over a real connection: a loopback
//! server answers its `raw` passthrough, and a port nobody listens on
//! fails its connect.

mod common;

use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
};

use common::*;
use io_gpeople::v1::{
    client::{GpeopleClient, GpeopleClientStd, GpeopleClientStdOptions},
    send::gpeople_request,
};
use io_http::coroutine::HttpSendError;
use pimalaya_stream::proxy::Proxy;
use url::Url;

/// Client of the std tests: no proxy, so the environment cannot divert
/// a loopback connection.
fn std_client() -> GpeopleClientStd {
    let opts = GpeopleClientStdOptions {
        proxy: Proxy::None,
        ..Default::default()
    };

    GpeopleClientStd::new(auth(), opts)
}

/// The std client runs a coroutine over a real connection: `raw` takes
/// any URL, so a loopback server sees the request line and the
/// credential, and its answer comes back parsed.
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
