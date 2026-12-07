---
cairn: spec
capability: client
status: current
---

# Client

Behind the `client` feature, the `GpeopleClient` and `GpeopleClientAsync` trait pair runs the coroutines of the requests capability over a host the application implements; behind `std`, `GpeopleClientStd` is a ready host over pimalaya-stream, built from the runtime-free `GpeopleClientOptions` (`connect`). This file states the contract both keep.

### Requirement: The client trait pair runs coroutines over Http

`GpeopleClient` and `GpeopleClientAsync`, `GpeopleClientError` and `IO` SHALL build under the `client` feature with no std, pulling neither pimalaya-stream nor `rand`. Each trait SHALL require `run`, running a coroutine over io-http's `Http` vocabulary, and `http_auth` (the whole `Authorization` header value, a `SecretString`), and SHALL give every one of the 24 methods as a default over them, from one list expanded twice, named Target_Verb after its coroutine (`person_get`, `connection_list`, `contact_batch_create`, `contact_group_member_modify`), plus `raw`, which sends a request the caller built through `gpeople_send`; the async twin's futures SHALL be `Send`. `GpeopleClientError::http_send_error` SHALL give the `HttpSendError` an exchange failed with, walking the source chain with io-http's `http_send_error`, `None` for a failure of the People API's own and for a request refused before any byte of it was sent.

#### Scenario: A connection lost under a method

- GIVEN a client whose host fails the request with `Net(Eof)`
- WHEN `contact_delete` runs
- THEN it fails with `Send(Send(Net(Eof)))` and `http_send_error` gives `Net(Eof)`

### Requirement: A host never follows a redirect

A host answering the requests of `Http` SHALL hand a 3xx response back unchanged and SHALL NOT follow it itself: every request carries the `Authorization` of `http_auth`, which following would send to an origin the coroutine never chose. A coroutine for which a redirect belongs to the protocol asks io-http's `HttpRedirectDecide` first; no People coroutine does. The docs of `GpeopleClient` and `GpeopleClientAsync` SHALL say so, with the profile the host stamps (`HttpYield::set_profile`) and the read deadline `run` owes the coroutines, which read with none of their own.

### Requirement: The std client keeps one connection per origin

`GpeopleClientStd` (`std` feature) SHALL answer the requests of `Http` with io-http's `HttpClientStd`, its `HttpLayer` keeping one connection per origin over pimalaya-stream's `NetHost`, a read waiting `read_timeout`, 60 s by default (`GPEOPLE_READ_TIMEOUT`, io-http's own), which bounds the connect, the TLS handshake and each write too. It SHALL offer `http/1.1` through ALPN unless `tls.rustls.alpn` names protocols, which then replace it. `GpeopleClientStd::new` SHALL take the header value as a `SecretString` and `GpeopleClientOptions`, and SHALL send nothing. Its `Debug` SHALL NOT show the credential. The crate SHALL pick no TLS provider. The layer resends a request of a safe method (GET) once on a new connection when a reused one fails before any byte of the response, io-http's family policy. A write lost that way (PUT, PATCH, POST, DELETE) SHALL fail with the network error that lost it, written once, which `GpeopleClientError::http_send_error` finds: its first attempt may have landed, so the caller reads the resource again before sending it again. Sent again after a landed first attempt, a `people.deleteContact` would fail with 404, and a `contactGroups.update` carrying the etag its first attempt moved as an etag mismatch. The docs of `GpeopleClientStd`, `GpeopleClient`, `GpeopleClientAsync`, `gpeople_contact_delete` and `gpeople_contact_group_update` SHALL say so.

### Requirement: The client modules split by concern
`v1::client` SHALL hold the trait pair, the macro expanding them and `IO`; `v1::client::error` SHALL hold `GpeopleClientError`; `v1::client::std` (`std` feature) SHALL hold `GpeopleClientStd`; `v1::client::connect` (`connect` feature) SHALL hold `GpeopleClientOptions` and `GPEOPLE_READ_TIMEOUT`, which need no runtime, so a future async client (client/tokio.rs beside client/std.rs) takes the same options. `connect` SHALL pull pimalaya-stream with `std` and without `net`, and `std` SHALL imply `connect`. No module SHALL re-export another's items.

#### Scenario: The options without a runtime
- GIVEN io-gpeople built with `--no-default-features --features connect`
- WHEN a caller builds `GpeopleClientOptions::default()`
- THEN it compiles, pimalaya-stream's `net` off, and `read_timeout` is 60 s
