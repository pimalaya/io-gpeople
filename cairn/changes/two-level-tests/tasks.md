---
cairn: tasks
change: two-level-tests
---

# Tasks

Carried out on 2026-12-14 (log cairn/log/2026-12-14-two-level-tests.md). Ruling 10 settled Q6: the H rows and the by-hand F rows stay in tests/ on the one hand driver.

- [x] T0: inventory of the tests (proposal.md), revised 2026-12-14 under the family correction: 92 tests in tests/ (11 D, 50 U, 12 H, 17 F, 2 I), 4 pure unit tests in src/, no test code in production files.
- [ ] T1: owner rulings still open: Q3 (io-free's generic test as the only cover of `GpeopleRunAsync`), Q5 (directory scope), Q6 local (the two `resource_url` refusals kept H). Q2 answered by the family addendum (D rows whose cover is in another repository deleted, listed below); Q4 needed no ruling: the check compiles over any runner implementing `GpeopleRunAsync`, no module named. delta.md written.
- [x] T2: baseline: client 11, coroutines 40, send 8, vcard 31, people 2 ignored, lib 4 under `vcard` (0 with the defaults).
- [x] T3: tests/scripted/mod.rs reduced to the hand driver; `exchange` now drives the coroutine by hand and gives its request as io-http's serialiser writes it, the response builders build `HttpResponse` values.
- [x] T4: src/v1/send.rs tests: 11 pure U rows (`gpeople_api_url`, `gpeople_request`, `parse_api_error`, `GpeopleApiError`, `to_field_mask`, the query conversion, `Display` and `source`), `an_expired_sync_token_is_told_by_its_code` reading the parsed envelope; `surfaces_api_errors` by hand.
- [x] T5: src/v1/rest/mod.rs (`deserialize_total` through both listings) and src/v1/rest/people.rs (the unknown enum values read) tests. Kept on the hand driver in tests/coroutines.rs instead, since they read a request a coroutine builds: `a_resource_name_adds_no_query`, `a_resource_id_is_one_path_segment`, `an_unknown_group_type_does_not_fail_the_listing`, `an_unknown_enum_value_is_never_written_back`, `a_5xx_is_worth_sending_again_only_to_a_safe_method` (the method stamp is `gpeople_send`'s).
- [x] T6: the 15 by-hand F rows of tests/coroutines.rs on the hand driver's `exchange`, unchanged otherwise.
- [x] T7: src/v1/client.rs: the session's `Debug`; tests/client.rs: `GpeopleSession::run` driven by hand over io-net's `Net`, `async_commands_are_send` as a generic check over any `GpeopleRunAsync` runner.
- [x] T8: tests/vcard.rs moved into src/v1/rest/people/vcard/tests.rs beside the 4 existing tests (the duplicate `stashed` helper merged).
- [x] T9: live suite (I): gap 1 (the baseline asks a sync token, the contacts listed again on it after the contact delete), gap 4 (a get of the deleted contact reads as not found). Written, not run locally. Left: gap 2 (Q5), gap 3 (an other contact to copy may not exist on the account; left for a ruling), gap 5 (no async net host), gap 6 (paging).
- [x] T10: D rows deleted, tests/scripted/net.rs and the fake part of tests/scripted/mod.rs gone, tests/vcard.rs and its `[[test]]` entry gone.
- [x] T11: AGENTS.md, CONTRIBUTING.md; `run_traits!` and `app!` named through a `use` (src, docs, the live suite, the example).
- [x] T12: gate: fmt, clippy (all features, defaults, none), tests (all features, defaults), deny, cairn/verify.sh.
- [ ] T13: folded into spec/testing.md and spec/client.md, logged; archive once T1 is ruled.

## D covers

| Row | Covering repository and test |
|---|---|
| tests/client.rs `a_command_writes_the_session_credential` | io-gpeople tests/send.rs `request_is_asked_as_built`, tests/people.rs `people` |
| tests/client.rs `commands_lent_one_session_share_its_connection` | io-http tests/layer.rs `reuse_probe_asks_a_zero_timeout` |
| tests/client.rs `a_refused_argument_opens_nothing` | io-gpeople tests/coroutines.rs `rejects_a_resource_name_outside_its_collection`; io-http tests/layer.rs `invalid_request_opens_no_connection` |
| tests/client.rs `surfaces_a_stream_failure` | io-gpeople tests/client.rs `http_send_error_tells_the_network_from_a_refusal` |
| tests/client.rs `a_raw_request_runs_through_the_session` | io-gpeople tests/send.rs `request_is_asked_as_built`, tests/people.rs `people` |
| tests/client.rs `a_command_runs_on_an_async_catalogue` | io-random-std tests/random.rs `a_library_command_runs_on_an_async_catalogue`, io-free tests/app_async.rs `an_async_catalogue_runs_a_fronted_connect` |
| tests/coroutines.rs `a_token_holding_a_line_break_never_reaches_the_wire` | io-gpeople src/v1/send.rs `token_holding_a_control_character_is_refused` |
| tests/coroutines.rs `an_empty_success_body_reads_as_an_empty_object` | io-gpeople tests/send.rs `empty_success_body_reads_as_an_empty_object` |
| tests/coroutines.rs `authorizes_every_request` | io-gpeople tests/send.rs `request_is_asked_as_built` |
| tests/coroutines.rs `refuses_to_follow_a_redirect` | io-gpeople tests/send.rs `redirect_returns_unexpected_redirect`; io-http tests/layer.rs `redirect_comes_back_as_its_response` |
| tests/coroutines.rs `refuses_a_method_that_is_not_a_token` | io-gpeople tests/send.rs `head_refused_by_the_host_is_an_invalid_request`; io-http src/rfc9110/request.rs `validate_refuses_a_method_not_token` |
