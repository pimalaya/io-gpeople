# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- **BREAKING**: Ported the crate onto [io-free](https://github.com/pimalaya/io-free) and io-http's exchange request. Every coroutine is now an `async fn(io, http_auth, ..)` asking io-http's `HttpSend` of its host, bound by `Yields<HttpSend>` only, in place of `GpeopleCoroutine::resume` with the `WantsRead` and `WantsWrite` yields; its other arguments are those of the 0.9.1 `new`. The `coroutine` module, `GpeopleCoroutine`, `GpeopleCoroutineState`, `GpeopleYield` and `gpeople_try!` are gone. A host answers the requests with io-http's layer, or with an HTTP stack of its own; every request carries the default `NetProfile`, which a host serving several backends stamps (`HttpYield::set_profile`).
- **BREAKING**: Renamed the coroutines Domain-Target-Verb with a singular target: `GpeoplePersonGet` is `gpeople_person_get`, `GpeoplePersonsBatchGet` `gpeople_person_batch_get`, `GpeopleConnectionsList` `gpeople_connection_list`, `GpeopleContactCreate` `gpeople_contact_create`, `GpeopleContactUpdate` `gpeople_contact_update`, `GpeopleContactDelete` `gpeople_contact_delete`, `GpeopleContactsBatchCreate` `gpeople_contact_batch_create`, `GpeopleContactsBatchUpdate` `gpeople_contact_batch_update`, `GpeopleContactsBatchDelete` `gpeople_contact_batch_delete`, `GpeopleContactsSearch` `gpeople_contact_search`, `GpeopleContactPhotoUpdate` `gpeople_contact_photo_update`, `GpeopleContactPhotoDelete` `gpeople_contact_photo_delete`, `GpeopleDirectoryList` `gpeople_directory_list`, `GpeopleDirectorySearch` `gpeople_directory_search`, `GpeopleContactGroupsList` `gpeople_contact_group_list`, `GpeopleContactGroupGet` `gpeople_contact_group_get`, `GpeopleContactGroupsBatchGet` `gpeople_contact_group_batch_get`, `GpeopleContactGroupCreate` `gpeople_contact_group_create`, `GpeopleContactGroupUpdate` `gpeople_contact_group_update`, `GpeopleContactGroupDelete` `gpeople_contact_group_delete`, `GpeopleContactGroupMembersModify` `gpeople_contact_group_member_modify`, `GpeopleOtherContactsList` `gpeople_other_contact_list`, `GpeopleOtherContactsSearch` `gpeople_other_contact_search` and `GpeopleOtherContactCopy` `gpeople_other_contact_copy`. Their companions follow: `GpeopleConnectionsListParams` and `GpeopleConnectionsListResponse` are `GpeopleConnectionListParams` and `GpeopleConnectionListResponse`, `GpeopleContactGroupsListParams` and `GpeopleContactGroupsListResponse` are `GpeopleContactGroupListParams` and `GpeopleContactGroupListResponse`, `GpeopleOtherContactsListParams` and `GpeopleOtherContactsListResponse` are `GpeopleOtherContactListParams` and `GpeopleOtherContactListResponse`, `GpeoplePersonsBatchGetResponse` is `GpeoplePersonBatchGetResponse`, `GpeopleContactGroupsBatchGetResponse` `GpeopleContactGroupBatchGetResponse`, `GpeopleContactsBatchCreateResponse` `GpeopleContactBatchCreateResponse`, `GpeopleContactsBatchUpdateResponse` `GpeopleContactBatchUpdateResponse` and `GpeopleContactGroupMembersModifyResponse` `GpeopleContactGroupMemberModifyResponse`; the resource types keep their names.
- **BREAKING**: Dropped `keep_alive` from the outputs: connections are the host's. Every coroutine returns its parsed response, and `GpeopleSendOutput` is gone.
- **BREAKING**: Changed the credential to the whole `Authorization` header value, held as a `SecretString`, as across the family: every coroutine takes `http_auth: &SecretString` in place of `auth: &HttpAuthBearer`. Write `&SecretString::from(format!("Bearer {token}"))`. A value holding a control character (CR, LF, NUL, tab, DEL) is refused with `InvalidRequest` before anything is asked, where 0.9.1 failed the first resume with `Send(InvalidRequest(InvalidHeaderValue("Authorization")))` on CR, LF and NUL only.
- **BREAKING**: Replaced `GpeopleSend` with one exchange, `gpeople_send(io, request)`, and the request builders `gpeople_request(http_auth, method, url)`, `gpeople_request_json(http_auth, method, url, body)` and `gpeople_request_with(http_auth, method, url, content_type, body)`, in place of `GpeopleSend::get`, `delete`, `post_json`, `put_json`, `patch_json` and `with_method`. No request sets `Host` by hand any more: the host's serialiser writes it from the URL.
- **BREAKING**: Changed `GpeopleSendError::Send` to embed io-http's `HttpSendError` (`Connect` before any byte was written, `Net` once the exchange started, `Send` for what the exchange read, or a request refused before it was sent, which `HttpSendError::is_refused` tells) in place of `Http11SendError`; a method or a header the host's serialiser refuses fails with `InvalidRequest`. `UnexpectedRedirect` carries the URL the redirect names.
- **BREAKING**: Stopped reading a 300, 304, 305 or 306 carrying a location as a redirect: it fails as its status, `Api(status)`, in place of `UnexpectedRedirect`. Only a 301, 302, 303, 307 or 308 carrying a location redirects (io-http's `HttpRedirect::from_response`); a 3xx without a usable location fails as `Api(status)`, as before.
- **BREAKING**: Replaced the blocking client by commands extending io-free's runners: `GpeopleRun` and `GpeopleRunAsync` in `v1::client`, generated by io-free's `run_traits!` for any catalogue answering the network requests (`NetIo`), one `gpeople_*` command per People method, named after the coroutine it runs (`client.person_get(..)` is `app.gpeople_person_get(&mut session, ..)`; `connections_list` is `gpeople_connection_list`, `contacts_search` `gpeople_contact_search`, `contact_groups_list` `gpeople_contact_group_list`, `contact_group_members_modify` `gpeople_contact_group_member_modify`, `other_contacts_list` `gpeople_other_contact_list`, `other_contacts_search` `gpeople_other_contact_search`; the batch, photo and directory methods, which 0.9.1 ran through its generic `run`, gain `gpeople_person_batch_get`, `gpeople_contact_batch_create`, `gpeople_contact_batch_update`, `gpeople_contact_batch_delete`, `gpeople_contact_photo_update`, `gpeople_contact_photo_delete`, `gpeople_directory_list`, `gpeople_directory_search` and `gpeople_contact_group_batch_get`), each returning the coroutine's own `Result<T, GpeopleSendError>` and each async future `Send`. A command is lent a `GpeopleSession`, built with `GpeopleSession::new(http_auth)` (the whole `Authorization` header value as a `SecretString`, the default profile): its pub fields `layer` (io-http's `HttpLayer`, one connection per origin kept from command to command, `http/1.1` offered through ALPN), `http_auth` and `profile`, the `NetProfile` stamped on every request. `GpeopleSession::run(io, async |http, auth| ..)` runs any coroutine over `Http` the same way, for `gpeople_send`, generic over its response, which has no command (the former `raw`). The crate ships no client: `GpeopleClientStd`, `GpeopleClientOptions` and `GPEOPLE_READ_TIMEOUT` (its TLS, proxy and read timeout, now the application's net module's), `GpeopleClientError` (a command fails with `GpeopleSendError`), the `GpeopleClient` and `GpeopleClientAsync` trait pair and `IO` are gone, and so is the pimalaya-stream dependency.
- Changed the connections to resend a request of a safe method (GET) once on a new connection when a reused one fails before any byte of the response, io-http's layer policy, which a session holds; before, nothing was resent. A write (PUT, PATCH, POST, DELETE) lost that way is written once and fails with the network error that lost it, which `GpeopleSendError::http_send_error` finds. Its first attempt may have landed: read the resource again before sending it again, since a landed `gpeople_contact_delete` would then fail with 404, and a `gpeople_contact_group_update` carrying the etag its first attempt moved as an etag mismatch.
- **BREAKING**: Removed the `rustls-ring`, `rustls-aws`, `native-tls`, `vendored`, `connect` and `std` features, and the `anyhow` dependency: the crate picks no TLS provider, the application's net module connects. `default` is now `["client"]`; `client` pulls io-free, io-http, base64-codec, log, secrecy and url, with no std.
- Redacted the URLs the crate logs, and the target of `GpeopleSendError::UnexpectedRedirect` in its message and its `Debug`: they show through io-http's `HttpUrlLog`: the userinfo marked `[REDACTED]@`, the query values redacted behind their keys, no fragment.
- Stopped logging the person, the persons or the contact group the coroutines send: an update logs the resource name, a batch creation the number of persons, a batch update their resource names. The person, the persons or the contact group the server returns are still traced with the parsed response.
- **BREAKING**: Wrote every error by hand: the crate no longer depends on thiserror, and no error message repeats the message of the error it wraps, which `source()` alone returns, so a caller prints the whole cause by walking the source chain. `GpeopleSendError::Send`, `SerializeRequest`, `ParseResponse` and `ParseUrl` no longer print their cause; `GpeopleSendError::Api` stays transparent.
- **BREAKING**: Changed `GpeopleApiError::is_retryable`, and `GpeopleSendError::is_retryable` with it, to key a 5xx on the request's method, which the new `GpeopleApiError::method` holds: a 5xx (500, 502, 503, 504) is worth sending again only to a safe method (GET, HEAD, OPTIONS, TRACE), since a write answered by one may have landed, while a rate limit stays worth it whatever the method. An error built by `GpeopleApiError::parse` carries no method and reads as a write. `GpeopleSendError::Api` now holds a `Box<GpeopleApiError>`, as io-msgraph's does, to keep the error small.
- Raised the minimum supported Rust version from 1.89 to 1.92, the family's single MSRV, the threshold io-imap's and io-smtp's async clients need.
- **BREAKING**: Removed the `v1::query` module (`to_query_pairs`, `to_field_pairs`, `is_false`, `QueryError`): the parameters serialize through io-http's `rfc3986::query` (`http_query_serialize`, `http_query_field_serialize`, `http_query_is_false`, `HttpQuerySerializeError`), which `client` turns on with io-http's `serde` feature. No URL changed.
- **BREAKING**: Moved `to_field_mask` from `v1::query` to `v1::send` and changed it to return `Result<String, GpeopleSendError>`, failing with `InvalidRequest` on a value the query serializer refuses, where it returned an empty mask.
- Changed the coroutines taking a field mask, `sources` or a parameter struct to fail with `GpeopleSendError::InvalidRequest` on a value the query serializer refuses, where the request went out with no query or an empty mask. No parameter of the crate holds such a value today.
- **BREAKING**: Moved onto io-net, io-free holding no request since its split of 2026-12-13: `GpeopleRun` and `GpeopleRunAsync` are implemented for every runner whose vocabulary is `io_net::NetIo` in place of `io_free::net::NetIo`, `GpeopleSession::profile` is an `io_net::connect::NetProfile` in place of `io_free::net::connect::NetProfile`, and the network errors `GpeopleSendError::Send` carries through io-http's `HttpSendError` are `io_net::NetError`. A catalogue names io-net-std's net module (`net: io_net_std;`) in place of io-free-hosts' `net::std`. The `client` feature pulls io-net beside io-free.
- **BREAKING**: Changed `GpeoplePersonVcardError::Parse` to hold `Box<dyn Error + Send + Sync>`, so a release of vcard-rs is not one of this crate.

### Added

- Added the `pim` feature (io-pim, implying `client` and `vcard`, not on by default), Google People as a backend of io-pim: `pim::GpeoplePimConfig` lists, creates, renames and deletes contact groups as address books, and lists, reads, adds, updates and deletes contacts as cards, on the `GpeopleSession` its caller lends. The properties too long for the stash, or that People refuses to drop from it, come back as notes. `GpeoplePimConfig::error` words and codes the failure of a command the caller ran itself, `error_code` gives its code alone.
- Added `gpeople_api_url`, building a People API URL from path segments, each percent-encoded on its own.
- Added `GpeopleSendError::http_send_error`, the `HttpSendError` an exchange failed with, found through the source chain, `None` for a request refused before any byte of it was sent.
- Added `From<HttpQuerySerializeError> for GpeopleSendError`, giving `InvalidRequest`.

## [0.9.1] - 2026-11-24

### Fixed

- A contact-groups or connections listing whose `totalItems` is negative (`-1` on a sync-token listing) no longer fails to parse: `total_items` reads it as `None`.

## [0.9.0] - 2026-11-21

### Changed

- Moved to io-http 0.9; `client` enables `io-http/client`.
- **BREAKING**: Renamed the `client` feature, which gated the blocking client, to `std`.

  A consumer naming it moves to the new name:

  ```toml
  # before
  io-gpeople = { version = "0.8", default-features = false, features = ["client"] }
  # after
  io-gpeople = { version = "0.9", default-features = false, features = ["std"] }
  ```

- **BREAKING**: Changed the `client` feature to gate the coroutines (`coroutine`, `v1::send`, `v1::query` and every method submodule of `v1::rest`, `v1::rest::other_contacts` included) and the base64-codec, io-http, log, thiserror and url dependencies.

  It is on by default and implied by `std` and the TLS features. A consumer turning default features off to drive the coroutines itself adds it:

  ```toml
  # before
  io-gpeople = { version = "0.8", default-features = false }
  # after
  io-gpeople = { version = "0.9", default-features = false, features = ["client"] }
  ```

  The resource types of `v1::rest` stay compiled without it, and so does the `vcard` bridge.

## [0.8.1] - 2026-11-15

### Fixed

- Fixed `GpeoplePerson::unremovable_properties` naming the stashed properties an update drops while the person still carries a stash, which replaces the stored one whole: it now names them only when the person carries no stash.

## [0.8.0] - 2026-11-15

### Changed

- **BREAKING**: Changed the pimalaya-stream dependency to 0.4.

  Its `tls::Tls` moved the trusted certificate from `cert` to `server`, and gained `client`, the certificate presented when the server asks for one (mutual TLS).

- **BREAKING**: Changed the io-http dependency to 0.8.

### Fixed

- Fixed `GpeoplePerson::from_vcard` stashing a year-less `BDAY` instead of reading it into a birthday.

- Fixed `GpeoplePerson::to_vcard` dropping a birthday without a year instead of writing it as `--MMDD`.

## [0.7.0] - 2026-11-13

### Added

- Added `GpeoplePerson::merge_unprojected`.

  Called with the server's person and the update mask before an update built from a vCard, it keeps in each masked field what the vCard does not show and the update would erase: other relations, further organizations and occupations, custom types, sub-fields without a vCard slot, the client data of other clients.

- Added `GpeoplePersonVcard`, a person projected from a vCard with the names of the properties too long for the stash.

### Changed

- Changed `GpeoplePerson::from_vcard` to return a `GpeoplePersonVcard`. **Breaking change.**

  The person is its `person` field, and `dropped` names the lines over 8 KiB the stash does not hold.

- Changed `GpeopleSourceType`, `GpeopleObjectType`, `GpeopleAgeRange`, `GpeopleContentType`, `GpeopleMiscKeywordType`, `GpeopleNicknameType` and `GpeopleContactGroupType` to carry an `Unknown` variant. **Breaking change.**

  A value the crate does not know reads as `Unknown` instead of failing the whole response, and is left out of written bodies.

- **BREAKING**: Changed the io-http dependency to 0.7.

  `GpeopleSendError::Send` carries io-http 0.7's `Http11SendError`, which fails with `InvalidRequest`, `UnsupportedTransferCoding` and `TooManyInterimResponses`. The `HttpAuthBearer` the coroutines take has no `Display`.

### Fixed

- Fixed an empty 2xx body failing every struct response.

  It reads as `{}`, so the response takes its defaults.

- Fixed `GpeoplePerson::from_vcard` and `GpeoplePerson::to_vcard` truncating a folded unmanaged property.

  The stash holds logical lines, and a stash stored with its folds reads back whole, the UID behind `GpeoplePerson::stashed_uid` included.

- Fixed `GpeoplePerson::from_vcard` stashing the empty `FN` of a person without a name.

  The stash no longer gains one `FN:` line per round trip, and a stashed one is not restored.

### Security

- Fixed `GpeoplePerson::to_vcard` writing a line break held by a URL or an IM client as a vCard line break.

  Control characters of URL and IMPP values are percent-encoded.

- Fixed the coroutines taking a resource name joining it as a relative URL reference.

  The id is one percent-encoded path segment, and a name outside the coroutine's collection (`people`, `contactGroups` or `otherContacts`), or whose id holds a tab or a line break, fails with `GpeopleSendError::InvalidRequest`.

- Fixed a bearer token, a method or a content type holding a line break adding lines to the request.

  The first resume fails with `GpeopleSendError::Send` carrying `Http11SendError::InvalidRequest`, before any write.

## [0.6.0] - 2026-11-04

### Changed

- Changed the io-http dependency to 0.6. **Breaking change.**

  `GpeopleSendError::Send` carries io-http 0.6's `Http11SendError`, which fails with `HeadersTooLarge`, `BodyTooLarge` and `Eof` on an oversized or truncated response.

- Changed the vcard-rs dependency to 0.6. **Breaking change.**

  `GpeoplePersonVcardError::Parse` carries vcard-rs 0.6's `VcardParseError`. `GpeoplePerson::to_vcard` folds lines longer than 75 octets.

- Changed the minimum Rust version to 1.89.

- Replaced the base64 crate with [base64-codec](https://crates.io/crates/base64-codec) for `GpeopleContactPhotoUpdate`.

  It runs on the CPU token the application installs with `simd_cpu::SimdCpu::install_detected`, the portable baseline when none is.

## [0.5.0] - 2026-10-07

### Added

- Added `GpeopleApiError`, Google's error envelope kept whole: the status, the message, the reasons of `error.errors[]`, the canonical `error.status` and the reasons of `error.details[]`.

  Callers match codes instead of text through `has_reason`, `is_rate_limited` (429, `RESOURCE_EXHAUSTED`, or a 403 for `rateLimitExceeded`, `userRateLimitExceeded`, `quotaExceeded` or `RATE_LIMIT_EXCEEDED`; the daily quota is not a rate limit), `is_retryable`, `is_not_found` and `is_sync_token_expired` (a 410, or a 400 carrying `EXPIRED_SYNC_TOKEN`: list again without the sync token).

- Added `GpeopleSendError::api`, `is_rate_limited`, `is_not_found` and `is_sync_token_expired`.

### Changed

- Changed `GpeopleSendError::Api` to carry a `GpeopleApiError`. **Breaking change.**

  `GpeopleSendError::Api { status, message }` becomes `GpeopleSendError::Api(err)`, with `err.status` and `err.message`. `is_retryable` now also holds for a rate-limiting 403.

## [0.4.2] - 2026-10-01

### Added

- Added `GpeoplePerson::stashed_uid`, the vCard UID a person's stash carries, for a sync engine to check that a write kept it.

### Changed

- The vCard UID rides the stash, so a person keeps the UID it was written with. **Behaviour change.**

  It used to be dropped on write and minted from the person id on read, which gave one person two identities across a sync. A person with no stashed UID, created by Google itself or by an earlier version, still reads back with one minted from its person id.

## [0.4.1] - 2026-10-01

### Added

- Added the `vcard` feature: `GpeoplePerson::to_vcard` and `from_vcard` project a person onto a vCard 4.0 document and back, and `changed_fields` and `unremovable_properties` shape an update against the base person.

  Google-scoped fields ride as read-only `X-GOOGLE-*` properties, every other line round-trips through a `clientData` stash. A read meant for the projection passes `GPEOPLE_PERSON_VCARD_FIELDS`. The projection moved here from Cardamum, stash key included, so persons Cardamum already stashed still read back.

- Added `GpeoplePerson::id`, the bare id behind the `people/<id>` resource name.

## [0.4.0] - 2026-10-01

### Added

- **BREAKING** Added `GpeopleClientStdConnectOptions::proxy`, routing the connection through a SOCKS5 or HTTP proxy. The default resolves it from the environment, as before.

### Changed

- **BREAKING** Renamed every `People*` type to `Gpeople*`, the `people_try!` macro to `gpeople_try!` and `PEOPLE_API_BASE` to `GPEOPLE_API_BASE`, matching io-gcal and io-gmail. The `rest::people` module keeps the API's resource name.

### Fixed

- Fixed the `client` feature failing to build without a TLS feature.

## [0.3.1] - 2026-09-28

### Changed

- Renamed the crate from io-people to io-gpeople.

  The library path moved from `io_people` to `io_gpeople`, types are unchanged.

### Fixed

- Fixed `no_std` builds pulling in `std` ([io-gmail#2]).

  The `serde_variant` dependency was dropped, enum query parameters now go through the in-crate query serializer.

## [0.3.0] - 2026-08-15

### Changed

- Bumped pimalaya-stream to 0.3. **Behaviour change.**

  `StreamStd` became `stream::Stream`, with per-transport connect options. The transport now retries a spurious `EAGAIN` for a minute before failing with `TimedOut`, and arms a read deadline at connect time.

- Bumped io-http to 0.5.

  The coroutines take and yield its types, so consumers must bump in step.

- Raised the minimum supported Rust version from 1.87 to 1.88.

### Fixed

- Fixed non-JSON error responses surfacing their whole body.

  `parse_api_error` now keeps the HTML `title`, or else the stripped text capped at 200 characters.

## [0.2.0] - 2026-07-16

### Changed

- Moved each resource's types out of its private `types` submodule into the resource module.

  Public paths such as `people::PeoplePerson` are unchanged.

- Documented every public item.

## [0.1.0] - 2026-07-16

### Added

- Added the I/O-free coroutines for the Google People API v1: people, connections, contact groups and other contacts.
- Added `PeopleClientStd`, a std blocking client behind the `client` feature.

[unreleased]: https://github.com/pimalaya/io-gpeople/compare/v0.9.1..HEAD
[0.9.1]: https://github.com/pimalaya/io-gpeople/compare/v0.9.0..v0.9.1
[0.9.0]: https://github.com/pimalaya/io-gpeople/compare/v0.8.1..v0.9.0
[0.8.1]: https://github.com/pimalaya/io-gpeople/compare/v0.8.0..v0.8.1
[0.8.0]: https://github.com/pimalaya/io-gpeople/compare/v0.7.0..v0.8.0
[0.7.0]: https://github.com/pimalaya/io-gpeople/compare/v0.6.0..v0.7.0
[0.6.0]: https://github.com/pimalaya/io-gpeople/compare/v0.5.0..v0.6.0
[0.5.0]: https://github.com/pimalaya/io-gpeople/compare/v0.4.2..v0.5.0
[0.4.2]: https://github.com/pimalaya/io-gpeople/compare/v0.4.1..v0.4.2
[0.4.1]: https://github.com/pimalaya/io-gpeople/compare/v0.4.0..v0.4.1
[0.4.0]: https://github.com/pimalaya/io-gpeople/compare/v0.3.1..v0.4.0
[0.3.1]: https://github.com/pimalaya/io-gpeople/compare/v0.3.0..v0.3.1
[0.3.0]: https://github.com/pimalaya/io-gpeople/compare/v0.2.0..v0.3.0
[0.2.0]: https://github.com/pimalaya/io-gpeople/compare/v0.1.0..v0.2.0
[0.1.0]: https://github.com/pimalaya/io-gpeople/compare/root..v0.1.0

[io-gmail#2]: https://github.com/pimalaya/io-gmail/issues/2
