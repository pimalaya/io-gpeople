---
cairn: change
id: two-level-tests
status: active
created: 2026-12-14
---

# Two-level tests

## Why

GUIDELINES tests-002 and the owner's rulings of 2026-12-14 (io-free cairn/changes/family-two-level-tests, rulings 1 to 9 and its correction): a crate tests on two levels. Unit tests live in src/ (the `#[cfg(test)] mod tests` closing a file, or its sibling tests.rs), touch no network and drive a coroutine by hand. Integration tests live in tests/ and run production code through the public API against real implementations: here the Google test account (pimalaya.org Workspace). A module standing in for the network inside an `app!` catalogue is a fake and goes. spec/testing.md says the opposite ("Public-API tests live in tests/", "The scripted hosts") and moves with this change.

This revision replaces the draft written earlier on 2026-12-14, before rulings 2, 5, 6, 8 and 9 and before the correction. tests/scripted/ holds two different things, read from the code rather than its name:

- a hand driver: tests/scripted/mod.rs `script`, `refused`, `Run`, the `HttpOutput` and `HttpResponse` builders (`send`, `ok`, `send_with`, `fail`, `response`), `wire`, `name`, `kind` and `IO` (lines 33-34, 50-87, 187-197, 227-336; 161 lines): a `Pump` over `Http` resumed by the test, each yield answered in process with a canned reply, no socket and no host module. A test using only it is H.
- a fake: tests/scripted/mod.rs `blocking` (`app!`) and `futures` (`app_async!`) catalogues over `NetCanned` (lines 36-48), the wire byte builders `http_response`, `json_response`, `empty_response` and `exchange`, `layered`, `split_requests` running io-http's real layer on them (lines 95-185); tests/scripted/net.rs `NetCanned` (98 lines, identical to io-gmail's). A test going through it is F, or U or D when what it pins is pure or covered elsewhere.
- shared by both: `auth` (89-93) and the wire string helpers `request_line`, `request_body`, `assert_query`, `assert_no_query` (199-225).

The draft's 26 C rows split by the helper they actually use: 16 went through `exchange` or the fake catalogue (now F, rewritten by hand), 10 through `script` or `refused` (now H). Its two U rows driven through `refused` are H; its U row naming the fake async catalogue (`async_commands_are_send`) is F. Its L rows are I.

This change is the inventory and the plan; it changes no code.

## What

### Counts

| Category | client.rs | send.rs | coroutines.rs | vcard.rs | people.rs | Total |
|---|---|---|---|---|---|---|
| D, duplicate | 6 | 0 | 5 | 0 | 0 | 11 |
| U, unit | 2 | 2 | 15 | 31 | 0 | 50 |
| H, hand driver in tests/ | 1 | 6 | 5 | 0 | 0 | 12 |
| F, fake module | 2 | 0 | 15 | 0 | 0 | 17 |
| C, O, P, G, K | 0 | 0 | 0 | 0 | 0 | 0 |
| I, integration | 0 | 0 | 0 | 0 | 2 | 2 |
| Total | 11 | 8 | 40 | 31 | 2 | 92 |

- D (11): delete, the covering test named on each line.
- U (50): pure tests of a type, a parser or the vCard bridge; 8 read their value through the fake `exchange` only to get it parsed. They move to the test module of the file holding the item.
- H (12): already driven by hand through `script` or `refused` (161 lines of helper); their place is the family question Q6 (question 1).
- F (17): through the fake. 16 rewritten by hand on the coroutine named in the row (assert the `HttpRequest` asked: method, URL, headers, body; answer an `HttpResponse` or an `HttpSendError`), `GpeopleSession::run` by hand on io-net's `Net` vocabulary for the profile row; `async_commands_are_send` becomes a compile-time check without a catalogue or goes (question 4).
- C, O, P, G, K (0): no test goes through anything but the fake or the hand driver; no orchestration (library); the retry and rate-limit advice (`GpeopleApiError::is_retryable`, `is_rate_limited`) is already pure, its tests U; connection reuse and the safe resend are io-http's layer; no test installs a global logger or allocator.
- I (2): the live suite stays, extended per the gaps.

Pure unit tests already in src/: 4, in the test module closing src/v1/rest/people/vcard.rs (lines 1325-1500), which reads the private `stash_lines`. They stay as they are.

### Test-only code

In production files: none. No seam, no fake, no test-only constructor or constant, and the one `#[cfg(test)]` (src/v1/rest/people/vcard.rs:1325) opens a real test module closing the file. `GpeopleSession::layer` is public for callers (ALPN, head limit, probe), not for the tests that turn its probe off.

In tests/, fakes:

| Where | Lines | What |
|---|---|---|
| tests/scripted/net.rs | 1-98 (98) | `NetCanned`, the canned net module served inside an `app!` catalogue |
| tests/scripted/mod.rs | 36-48 (13) | `blocking` and `futures` catalogues over `NetCanned` |
| tests/scripted/mod.rs | 95-185 (91) | wire byte builders, `exchange`, `layered`, `split_requests`: io-http's layer over the canned bytes |
| Cargo.toml | `[[test]]` client, coroutines, send, vcard (20) | the offline test binaries, to drop with the files they name once emptied |

In tests/, hand driver (not a fake, place per Q6): tests/scripted/mod.rs 33-34, 50-87, 187-197, 227-336 (161 lines), with `auth` and the string helpers (89-93, 199-225, 32 lines) shared today with the fake.


### The live tests

tests/people.rs, both `#[ignore]`, run by the google-tests job of .github/workflows/tests.yml (`cargo test --features vcard --test people -- --ignored`, service account of the pimalaya.org Workspace, subject google@pimalaya.org):

- `people`: connections list; contact groups list (myContacts present); contact group create, get (polled), update, batch get; contact create, get, update; group members add, read, remove; contact photo update and delete (polled); contacts search (warmed up, polled); batch create, batch get, batch update, batch delete; other contacts list and search; contact delete; group delete in the cleanup. Every command runs on one `GpeopleSession` over io-net-std, so the credential, the session and the default profile are exercised on every call.
- `vcard`: a vCard 4.0 projected, created, read back with its stashed UID and unmanaged lines, compared through `changed_fields`, edited, merged with `merge_unprojected` and updated through the computed mask.

Left out on purpose by the suite itself: `gpeople_other_contact_copy` and the directory methods (`directory.readonly` scope). No live test lists with a sync token.

## Classification

The Helper column says what the test runs through today: fake `exchange` (or `layered`), the fake catalogue (tests/client.rs), the hand driver (`script`, `refused`), or none. For F rows rewritten by hand the target names the coroutine and the scenario.

### tests/client.rs

| Test | Cat | Helper | Reason | Target |
|---|---|---|---|---|
| `a_command_writes_the_session_credential` | D | fake catalogue | every command of the live suite authenticates with the session credential, and the request line is pinned by the by-hand rewrite of the F row `gets_person` | delete; covered by tests/people.rs `people` |
| `commands_lent_one_session_share_its_connection` | D | fake catalogue | connection reuse is io-http's layer, not this crate's | delete; covered by io-http tests/layer.rs `send_reuses_the_connection_of_its_origin` and tests/client.rs `send_keeps_the_connection_from_command_to_command` |
| `a_command_connects_with_the_session_profile` | F | fake catalogue | `GpeopleSession::run` stamps every request with the session's profile, this crate's own line | by hand: `GpeopleSession::run` in src/v1/client.rs, driven over io-net's `Net`: the first `NetYield::Connect` carries `NetProfile(3)` |
| `a_refused_argument_opens_nothing` | D | fake catalogue | a coroutine refusing before it asks never reaches the layer | delete; covered by the H row tests/coroutines.rs `rejects_a_resource_name_outside_its_collection` and io-http tests/layer.rs `invalid_request_opens_no_connection` |
| `surfaces_a_stream_failure` | D | fake catalogue | the network failure mapping is pinned by the H row `http_send_error_tells_the_network_from_a_refusal` | delete; covered by that test |
| `a_raw_request_runs_through_the_session` | D | fake catalogue | every live command runs through `GpeopleSession::run`, and the raw request is pinned by tests/send.rs `request_is_asked_as_built` | delete; covered by tests/people.rs `people` |
| `a_command_runs_on_an_async_catalogue` | D | fake catalogue | the async runner is generated by io-free's `run_traits!` over the same coroutines | delete; covered by io-free tests/run_traits.rs `a_library_command_runs_on_an_async_catalogue` |
| `async_commands_are_send` | F | fake catalogue | a compile-time property of the coroutines' futures, no catalogue needed | src/v1/client.rs tests: assert `Send` on the coroutine futures over `Io<Http>`, no catalogue; or delete (question 4) |
| `session_debug_hides_its_credential` | U | none | the derived `Debug` of a session, no network | `GpeopleSession` `Debug` in src/v1/client.rs tests |
| `http_send_error_tells_the_network_from_a_refusal` | H | hand driver | the exchange's mapping of a failed `HttpSend` and of a non-2xx answer | `gpeople_send` in src/v1/send.rs: replies `Connect`, `Net`, `Send`, `UrlMissingHost` errors and a 403 |
| `no_error_message_repeats_its_source` | U | none | `Display` and `source` of `GpeopleSendError`, no network | `GpeopleSendError` in src/v1/send.rs tests |

### tests/send.rs

| Test | Cat | Helper | Reason | Target |
|---|---|---|---|---|
| `request_is_asked_as_built` | H | hand driver | the request `gpeople_send` asks, with the default profile; the host header is io-http's serialiser | `gpeople_send`: `HttpSendParams` asked holds the built request (URL, Authorization, Accept) and `NetProfile::default()` |
| `a_method_rides_on_the_last_segment` | U | none | URL building, no network | `gpeople_api_url` in src/v1/send.rs |
| `empty_success_body_reads_as_an_empty_object` | H | hand driver | the exchange reads an empty 2xx body as `{}` | `gpeople_send` replied a 204 and an empty 200 |
| `redirect_returns_unexpected_redirect` | H | hand driver | a 3xx is a value, never a `RedirectDecide`, and its URL is redacted in `Display` and `Debug` | `gpeople_send` replied a 302 with a Location carrying userinfo and query |
| `redirect_without_location_returns_api_error` | H | hand driver | a 3xx without Location reads as its status | `gpeople_send` replied a bare 302 |
| `host_failure_returns_send_error` | H | hand driver | a host failure surfaces as `Send` | `gpeople_send` replied `HttpSendError::Send(Eof)` |
| `token_holding_a_control_character_is_refused` | U | none | the credential check where the request is built | `gpeople_request` (`gpeople_authorization`) in src/v1/send.rs |
| `head_refused_by_the_host_is_an_invalid_request` | H | hand driver | the exchange reads the host serialiser's refusal as `InvalidRequest` | `gpeople_send` replied `Send(InvalidRequest(InvalidMethod))` |

### tests/coroutines.rs

| Test | Cat | Helper | Reason | Target |
|---|---|---|---|---|
| `lists_connections` | F | fake `exchange` | the request a listing asks and the page it parses | by hand: `gpeople_connection_list` in src/v1/rest/people/connections/list.rs |
| `gets_person` | F | fake `exchange` | path, `personFields` and parsing | by hand: `gpeople_person_get` in src/v1/rest/people/get.rs |
| `rejects_empty_person_fields` | H | hand driver | refused before asking | `gpeople_person_get`, completes at the first resume |
| `creates_contact` | F | fake `exchange` | POST body without an empty `resourceName` | by hand: `gpeople_contact_create` in src/v1/rest/people/create_contact.rs |
| `updates_contact` | F | fake `exchange` | PATCH path, mask and etag in the body | by hand: `gpeople_contact_update` in src/v1/rest/people/update_contact.rs |
| `rejects_update_without_resource_name` | H | hand driver | refused before asking | `gpeople_contact_update` |
| `deletes_contact` | F | fake `exchange` | DELETE path | by hand: `gpeople_contact_delete` in src/v1/rest/people/delete_contact.rs |
| `updates_contact_photo` | F | fake `exchange` | the photo in standard padded base64 | by hand: `gpeople_contact_photo_update` in src/v1/rest/people/update_contact_photo.rs |
| `searches_contacts` | F | fake `exchange` | query, mask and sources | by hand: `gpeople_contact_search` in src/v1/rest/people/search_contacts.rs |
| `lists_contact_groups` | F | fake `exchange` | the group type parsed | by hand: `gpeople_contact_group_list` in src/v1/rest/contact_groups/list.rs |
| `creates_contact_group` | F | fake `exchange` | the body wrapping and `readGroupFields` | by hand: `gpeople_contact_group_create` in src/v1/rest/contact_groups/create.rs |
| `rejects_empty_group_name` | H | hand driver | refused before asking | `gpeople_contact_group_create` |
| `deletes_contact_group_with_contacts` | F | fake `exchange` | `deleteContacts=true` | by hand: `gpeople_contact_group_delete` in src/v1/rest/contact_groups/delete.rs |
| `modifies_contact_group_members` | F | fake `exchange` | path and body without an empty removal list | by hand: `gpeople_contact_group_member_modify` in src/v1/rest/contact_groups/members/modify.rs |
| `lists_other_contacts` | F | fake `exchange` | `readMask` and parsing | by hand: `gpeople_other_contact_list` in src/v1/rest/other_contacts/list.rs |
| `copies_other_contact` | F | fake `exchange` | path and `copyMask`; the only test of this method, the live suite leaves it out | by hand: `gpeople_other_contact_copy` in src/v1/rest/other_contacts/copy_other_contact_to_my_contacts_group.rs |
| `a_resource_name_adds_no_query` | U | fake `exchange` | a resource name stays one path segment, never a query | `resource_url` in src/v1/send.rs |
| `a_resource_id_is_one_path_segment` | U | fake `exchange` (`request_path`) | the same rule across ten methods, all built by one helper | `resource_url` (one segment, percent-encoded, method suffix kept) |
| `rejects_a_resource_name_outside_its_collection` | H | hand driver | the collection check | the coroutines' refusal at their first resume; a U test of `resource_url` would do (question 6) |
| `rejects_a_resource_id_holding_a_tab_or_a_line_break` | H | hand driver | the control-character check | the coroutines' refusal at their first resume; a U test of `resource_url` would do (question 6) |
| `a_token_holding_a_line_break_never_reaches_the_wire` | D | hand driver | the refusal is `gpeople_request`'s, which every coroutine calls first | delete; covered by tests/send.rs `token_holding_a_control_character_is_refused`, whose U rewrite takes the "names `Authorization`, never the value" assertion |
| `an_unknown_enum_value_does_not_fail_the_page` | U | fake `exchange` | serde of the person's enums, no exchange needed | `GpeoplePerson` deserialization in src/v1/rest/people.rs |
| `an_unknown_group_type_does_not_fail_the_listing` | U | fake `exchange` | serde of `GpeopleContactGroupType::Unknown`, read and never written | `GpeopleContactGroup` serde in src/v1/rest/contact_groups.rs |
| `a_negative_total_reads_as_unknown` | U | fake `exchange` | the-live-night-findings G1 fixture: `totalItems: -1` reads as `None` | `deserialize_total` in src/v1/rest/mod.rs, through both list responses |
| `an_unknown_enum_value_is_never_written_back` | U | fake `exchange` | serde of the person, no exchange needed | `GpeoplePerson` serialization in src/v1/rest/people.rs |
| `an_empty_success_body_reads_as_an_empty_object` | D | fake `exchange` | the empty body is `gpeople_send`'s, every coroutine delegates to it | delete; covered by tests/send.rs `empty_success_body_reads_as_an_empty_object` |
| `surfaces_api_errors` | F | fake `exchange` | a non-2xx answer becomes `Api` with status, message and method | by hand: `gpeople_send` replied a 403 envelope; also asserts `method` |
| `an_expired_sync_token_is_told_by_its_code` | U | fake `exchange` | the decision reads the parsed envelope only | `GpeopleApiError::parse` and `is_sync_token_expired` in src/v1/send.rs |
| `a_5xx_is_worth_sending_again_only_to_a_safe_method` | U | fake `exchange` | already a pure decision; the method fill is the by-hand rewrite of the F row `surfaces_api_errors` | `GpeopleApiError::is_retryable` over built errors (status, method) |
| `rate_limits_are_told_by_their_codes` | U | none | pure already, no exchange | `GpeopleApiError::is_rate_limited`, `is_not_found` |
| `parses_error_envelope` | U | none | pure already | `parse_api_error` |
| `falls_back_when_message_missing` | U | none | pure already | `parse_api_error` |
| `handles_non_json_error_body` | U | none | pure already | `parse_api_error` |
| `summarizes_an_html_error_body` | U | none | pure already | `parse_api_error` (`summarize_body`) |
| `joins_field_masks` | U | none | pure already | `to_field_mask` |
| `writes_the_whole_query_of_a_listing` | F | fake `exchange` | the whole URL a listing asks, built inside the coroutine | by hand: `gpeople_connection_list` and `gpeople_contact_group_list`: the asked URL |
| `authorizes_every_request` | D | fake `exchange` | the same headers as tests/send.rs `request_is_asked_as_built`, the host header being io-http's | delete; covered by that test and by tests/people.rs `people` |
| `refuses_to_follow_a_redirect` | D | fake `exchange` | the value is pinned by tests/send.rs `redirect_returns_unexpected_redirect`, the single write by io-http's layer | delete; covered by that test and io-http tests/layer.rs `redirect_comes_back_as_its_response` |
| `refuses_a_method_that_is_not_a_token` | D | fake `exchange` | the mapping is pinned by tests/send.rs `head_refused_by_the_host_is_an_invalid_request`, the empty write by io-http | delete; covered by that test and io-http tests/rfc9112.rs `err_on_method_not_token` |
| `refuses_a_parameter_the_query_cannot_carry` | U | none | pure already: the conversion and the mask | `From<HttpQuerySerializeError> for GpeopleSendError` and `to_field_mask` in src/v1/send.rs |

### tests/vcard.rs

Every test is a pure mapping test through the public API, no network: all 31 are U. Target: the vCard bridge of src/v1/rest/people/vcard.rs (`to_vcard`, `from_vcard`, `changed_fields`, `merge_unprojected`, `stashed_uid`), in a sibling src/v1/rest/people/vcard/tests.rs beside the 4 tests already there (the file holds 1500 lines; crate-007 allows the sibling).

| Test | Cat | Helper | Reason | Target |
|---|---|---|---|---|
| `to_vcard_projects_every_mapped_field` | U | none | projection | `to_vcard` |
| `from_vcard_reads_managed_props` | U | none | projection | `from_vcard` |
| `changed_fields_shrinks_to_the_edit` | U | none | mask | `changed_fields` |
| `changed_fields_of_identical_cards_is_empty` | U | none | mask | `changed_fields` |
| `round_trip` | U | none | projection both ways | `to_vcard`, `from_vcard` |
| `stash_preserves_unprojected_props` | U | none | stash | `from_vcard`, `to_vcard` |
| `a_year_less_birthday_round_trips_through_a_people_date` | U | none | date mapping | `from_vcard`, `to_vcard` |
| `a_people_birthday_with_year_zero_projects_year_less` | U | none | date mapping | `to_vcard` |
| `an_invalid_year_less_birthday_is_stashed` | U | none | stash | `from_vcard` |
| `minted_props_project_and_consume` | U | none | minted lines | `to_vcard`, `from_vcard` |
| `changed_fields_tracks_the_stash` | U | none | mask | `changed_fields` |
| `a_new_stash_keeps_none_of_the_lines_it_drops` | U | none | stash | `from_vcard` |
| `stash_skips_oversized_lines` | U | none | stash bound | `from_vcard` |
| `a_vcard_uid_rides_the_stash_and_wins_over_the_person_id` | U | none | UID | `stashed_uid`, `to_vcard` |
| `a_person_google_created_mints_its_uid_from_the_person_id` | U | none | UID | `to_vcard` |
| `stash_keeps_a_folded_property_whole` | U | none | stash folding | `from_vcard` |
| `a_folded_uid_rides_the_stash_whole` | U | none | UID folding | `from_vcard`, `stashed_uid` |
| `a_line_break_in_a_url_adds_no_vcard_line` | U | none | escaping | `to_vcard` |
| `a_line_break_in_an_im_client_adds_no_vcard_line` | U | none | escaping | `to_vcard` |
| `a_nameless_person_stashes_no_empty_fn` | U | none | FN | `to_vcard`, `from_vcard` |
| `an_update_keeps_the_entries_the_vcard_cannot_show` | U | none | merge | `merge_unprojected` |
| `an_update_keeps_the_sub_fields_the_vcard_cannot_show` | U | none | merge | `merge_unprojected` |
| `an_update_keeps_a_type_the_vcard_cannot_show` | U | none | merge | `merge_unprojected` |
| `an_update_takes_the_type_the_vcard_changed` | U | none | merge | `merge_unprojected` |
| `an_update_removes_what_the_vcard_removed` | U | none | merge | `merge_unprojected` |
| `the_one_entry_edited_keeps_its_sub_fields` | U | none | merge | `merge_unprojected` |
| `two_entries_edited_at_once_are_new_entries` | U | none | merge | `merge_unprojected` |
| `an_update_keeps_the_client_data_of_others` | U | none | merge | `merge_unprojected` |
| `an_unedited_vcard_erases_nothing_under_the_widest_mask` | U | none | merge and mask | `merge_unprojected`, `changed_fields` |
| `a_field_outside_the_mask_is_left_alone` | U | none | merge | `merge_unprojected` |
| `an_unknown_enum_value_stays_on_its_entry_and_out_of_the_vcard` | U | none | merge and projection | `merge_unprojected`, `to_vcard` |

### tests/people.rs

| Test | Cat | Helper | Reason | Target |
|---|---|---|---|---|
| `people` | I | Google account | the CRUD surface against the pimalaya.org Workspace, run by CI | keep |
| `vcard` | I | Google account | the vCard bridge against the same account, run by CI | keep |


## Integration gaps (ruling 8)

All on the Google pimalaya.org Workspace account the live suite already uses (service account, subject google@pimalaya.org).

1. Sync tokens: no live test lists with `requestSyncToken` then the token, though `totalItems: -1` (the-live-night-findings G1) was found live on such a listing. A step listing connections and contact groups with a sync token, then again with the token after a contact create.
2. The directory methods (`gpeople_directory_list`, `gpeople_directory_search`) have no test at all; the live suite skips them for want of the `directory.readonly` scope. Grant the scope to the service account and add a read-only step (question 5).
3. `gpeople_other_contact_copy` runs nowhere live: the live suite lists other contacts but never copies one. A step copying the first other contact it lists (skipped when there is none), then deleting the copy.
4. Error answers from Google: a person get on a deleted contact (404, `is_not_found`), an update with a stale etag (refused). Only success is met live today.
5. `GpeopleRunAsync` at run time: blocked, io-net-std serves no `ServeAsync`; io-free tests/run_traits.rs stays the only cover (question 3).
6. Paging: no live listing follows a `nextPageToken`; a connections list with `pageSize=1` over the contacts the suite creates would walk one.

Covered live only, and staying so: batch methods, contact group get, update and batch get, other contacts search, contact photo delete.

## Questions for the owner

1. Q6 (family): the 12 H rows already drive their coroutine by hand through tests/scripted/mod.rs `script` and `refused`. Move them to src/ (the driver copied per test module, or one `pub(crate)` helper in the test module of src/v1/send.rs), or leave them in tests/ with the hand driver as their only helper? The 16 F rows rewritten by hand need the same driver, so this ruling also says where they land.
2. The D rows covered by io-http and io-free tests (`commands_lent_one_session_share_its_connection`, `a_command_runs_on_an_async_catalogue`, `refuses_to_follow_a_redirect`, `refuses_a_method_that_is_not_a_token`): their covers sit on scripted hosts in their own crates and move under the same ruling; delete here only once their replacements land there.
3. Accept io-free's generic test as the only cover of `GpeopleRunAsync` until io-net-std serves `ServeAsync` (gap 5)?
4. `async_commands_are_send`: a `Send` check on the coroutine futures over `Io<Http>`, with no catalogue, is enough, or must it name `GpeopleRunAsync` (which needs a catalogue, hence a fake net module)? Or delete it.
5. Directory methods: grant `directory.readonly` to the service account for a live step (gap 2), add by-hand tests, or leave the gap?
6. `rejects_a_resource_name_outside_its_collection` and `rejects_a_resource_id_holding_a_tab_or_a_line_break` (H) drive coroutines through `refused` to pin a check of `resource_url`; a U test of `resource_url` would pin the same. Keep H, or rewrite as U?
