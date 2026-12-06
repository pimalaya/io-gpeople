---
cairn: tasks
change: coroutine-v2
---

# Tasks

## A. Read and snapshot

- [x] Read the briefs, io-free's core, io-http's exchange, layer, client and `HttpUrlLog`, io-gtasks' port (send.rs, client.rs, script.rs, tests/common, its coroutine-v2 change), the family-migration and family-alignment rulings, io-gpeople's cairn/spec and src/
- [x] Snapshot master: 72 tests listed with `--all-features` (35 unit tests of the vCard projection, 35 in tests/coroutines.rs, the 2 live tests of tests/people.rs, ignored; no doc test), clippy clean, `--no-default-features` and `--no-default-features --features client` building; CI runs pimalaya/nix's tests workflow and the live Google job

## B. Core

- [x] `gpeople_send`, the one exchange (status, redirect as a value, a head refused by the host read as `InvalidRequest`), the request builders `gpeople_request`, `gpeople_request_json`, `gpeople_request_with` (the `Authorization` value checked for control characters), `gpeople_api_url` for the passthrough
- [x] The 24 method coroutines as `async fn`s, same arguments after `io` and `http_auth`, same checks in the same order, same logs but the request bodies
- [x] `GpeopleSendError::UnexpectedRedirect(Url)` with a hand-written `Debug`, both printing through io-http's `HttpUrlLog`; `GpeopleSendOutput` gone

## C. Client, tests, docs

- [x] `GpeopleClient`/`GpeopleClientAsync` written once by `gpeople_client_methods!` under `client`, the 24 methods plus `raw`; `GpeopleClientError` with `Send`, `Transport` and `http_send_error`; `GpeopleClientStd` and `GpeopleClientStdOptions` under `std` over io-http's `HttpClientStd`, 60 s reads, `http/1.1` by default, redacting `Debug`
- [x] TLS features, `vendored` and `anyhow` removed; io-free, io-http, io-oauth (dev) and pimalaya-stream by git pins on `coroutine-v2`; the live CI job runs with `--features vcard` alone, its TLS provider from the pimalaya-stream dev dependency
- [x] Scripted hosts: src/script.rs (unit tests, the family shape: `script`, `Run` with `requests()`, `wire()`, `decides()`, `send`, `ok`, `send_with`, `fail`, `decide`) and tests/common/mod.rs (`exchange` and `layered` through io-http's real layer over canned bytes, `refused`), io-gtasks' own
- [x] `[[test]]` entries declaring the feature each suite needs, so `--no-default-features --all-targets` builds
- [x] lib.rs header and example (a host answering `HttpSend` itself, now run), README, AGENTS.md, CHANGELOG, the std example

## Notes on master's tests

- Kept under their names: all 72. The 35 vCard unit tests are untouched. In tests/coroutines.rs every assertion on written bytes is kept through io-http's real layer (`exchange`); a constructor's `Err` reads as the coroutine failing with no request asked (`refused`); `.response` goes from every output; the `HTTP/1.1` prefix leaves the canned status lines (`json_response("200 OK", ..)`).
- `a_token_holding_a_line_break_never_reaches_the_wire` matches `InvalidRequest` naming the header and not quoting the token, with nothing asked of the host, where master matched `Send(InvalidRequest(InvalidHeaderValue("Authorization")))` with no byte written (delta "A request that would split is refused").
- The live tests of tests/people.rs (ignored, never run here) compile against the trait pair and io-oauth's `coroutine-v2` client; the calls master made through the generic `run` go through the new methods. Their `// NOTE:` comments moved into the doc comments of `contact_group`, `photo` and `mint_token`, and the `// --- utils ---` separator went.
- The `// NOTE:` comments of tests/coroutines.rs moved into the doc comments of their tests.
- Added: `request_is_asked_as_built`, `a_method_rides_on_the_last_segment`, `empty_success_body_reads_as_an_empty_object`, `redirect_returns_unexpected_redirect`, `redirect_without_location_returns_api_error`, `host_failure_returns_send_error`, `token_holding_a_control_character_is_refused`, `head_refused_by_the_host_is_an_invalid_request` (src/v1/send.rs); `a_method_runs_over_the_implementor`, `a_refused_argument_asks_nothing`, `async_methods_are_send`, `http_send_error_tells_the_network_from_a_refusal`, `raw_sends_the_request_as_it_is`, `std_client_offers_http11_unless_the_options_name_protocols`, `std_client_keeps_the_token_out_of_its_debug_output` (src/v1/client.rs); `authorizes_every_request`, `refuses_to_follow_a_redirect`, `refuses_a_method_that_is_not_a_token` (tests/coroutines.rs, through the real layer); `std_client_runs_raw_over_loopback` and `std_client_connect_failure_is_a_send_error` (tests/client.rs, `std`: `GpeopleClientStd::run` over a loopback server, through `raw`); the lib.rs example (run) and the send.rs and client.rs examples (`no_run`).

## Left for the controller and the owner

- [x] Fresh review of the port (the controller's, before landing; its findings are not itemised here)
- [ ] The names: `gpeople_contact_batch_create` and its siblings (singular target, then the REST batch verb), `gpeople_contact_group_member_modify` (singular `member`, for `contactGroups.members.modify`), `gpeople_directory_list` and `gpeople_directory_search` (target kept as master's), and the `Response` companions renamed after the functions
- [x] `GpeopleClientStd::run` against a loopback server: `raw` takes any URL, so `std_client_runs_raw_over_loopback` and `std_client_connect_failure_is_a_send_error` (tests/client.rs) reach a plain `http` server on 127.0.0.1 with no base URL option; the fixed `GPEOPLE_API_BASE` binds the methods only
- [x] Whether io-http's layer should resend a PUT or a DELETE once on a new connection (owner question): a `contact_delete` whose first attempt landed then reads 404, a `contact_group_update` may read as an etag mismatch; documented, no code change. Answered 2026-12-06 by io-http's safe-resend: no write is sent again, a lost PUT or DELETE failing with its network error, written once (cairn/log/2026-12-06-safe-resend.md)
- [ ] `GpeopleSendError::ParseResponse` carries serde_json's message, which may quote a field of the contact the server returned (inherited from master)
- [ ] The no_std check of `--no-default-features --features client` built for the host target only; no bare-metal target was built
- [ ] Master's `//` comments left in the file the port did not rewrite: src/v1/rest/people/vcard.rs (27)
- [ ] The consumers (neverest, cardamum, carillon, the Android app) move in wave 4 (see the report of this change)
- [x] Fold the delta into the spec (requests.md, responses.md, etags.md, a new client.md), log, archive
