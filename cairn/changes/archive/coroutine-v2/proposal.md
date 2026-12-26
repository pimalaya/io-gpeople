---
cairn: change
id: coroutine-v2
status: landed
created: 2026-12-06
---

# io-gpeople on io-free, over io-http's exchange request

## Why

The owner ruled on 2026-12-05 (io-free cairn/changes/family-migration, "Owner rulings, 2026-12-05 evening") that every Pimalaya protocol crate moves to io-free, one coroutine model per crate, applications being io-free hosts. io-http defines `HttpSend` (a request and its `NetProfile` up, an owned response back) and `HttpLayer`, which answers it over io-free's network requests with one connection per origin. io-jmap, io-gmail and io-msgraph moved first, io-gtasks as the Google template; the owner's alignment rulings of 2026-12-06 (io-free cairn/changes/family-alignment, "Owner rulings, 2026-12-06") fix the shape every HTTP crate takes, so io-gpeople is born aligned, and reads like io-gtasks.

Master io-gpeople drives its own state machines (`GpeopleCoroutine::resume`, `GpeopleYield::WantsRead/WantsWrite`, `gpeople_try!`) over io-http 0.9's `Http11Send`; its 24 method coroutines wrap one `GpeopleSend`. Its std client wraps one boxed stream to `people.googleapis.com` opened by `connect` behind a TLS feature, with convenience methods for 15 of the 24 methods.

The active change the-live-night-findings has one task left, a release (io-free family-migration question 13, settled on 2026-12-06): it does not block the port and stays as it is.

## What

- Every method coroutine becomes a plain `async fn` taking `Io<V>`, the credential and the arguments of master's `new`, bounded by `Yields<HttpSend>` only, named Domain-Target-Verb with a singular target: `gpeople_person_get`, `gpeople_person_batch_get`, `gpeople_connection_list`, `gpeople_contact_create`, `gpeople_contact_update`, `gpeople_contact_delete`, `gpeople_contact_batch_create`, `gpeople_contact_batch_update`, `gpeople_contact_batch_delete`, `gpeople_contact_search`, `gpeople_contact_photo_update`, `gpeople_contact_photo_delete`, `gpeople_directory_list`, `gpeople_directory_search`, `gpeople_contact_group_list`, `gpeople_contact_group_get`, `gpeople_contact_group_batch_get`, `gpeople_contact_group_create`, `gpeople_contact_group_update`, `gpeople_contact_group_delete`, `gpeople_contact_group_member_modify`, `gpeople_other_contact_list`, `gpeople_other_contact_search`, `gpeople_other_contact_copy`. Their `Params` and `Response` companions follow the function name (`GpeopleConnectionListParams`, `GpeopleContactBatchCreateResponse`); the resource types keep theirs. A batch method keeps its REST verb after the singular target (`contact_batch_create` for `batchCreateContacts`), and the directory target stays `directory` (`listDirectoryPeople`, `searchDirectoryPeople`).
- One exchange, `gpeople_send`, sends a request built by `gpeople_request`, `gpeople_request_json` or `gpeople_request_with` (the `Authorization` header value, JSON) and parses its 2xx body or the People error envelope, the HTML summary of master kept. Outputs lose `keep_alive` and `GpeopleSendOutput`: connections are the host's.
- The credential is the whole `Authorization` header value as a `SecretString` (ruling 5), checked for control characters where the request is built.
- A redirect comes back as a value (`HttpRedirect::from_response`) and fails with `UnexpectedRedirect(url)`, the URL printed through io-http's `HttpUrlLog` (ruling 8), as master never followed one.
- `GpeopleClient`/`GpeopleClientAsync`, a trait pair written once by a macro under the `client` feature (no std, no pimalaya-stream), every one of the 24 methods a Target_Verb default over `run` and `http_auth`, plus the `raw` passthrough; `GpeopleClientError` with `http_send_error` (ruling 6). `GpeopleClientStd` and `GpeopleClientStdOptions` under `std` wrap io-http's `HttpClientStd`, 60 s reads, `http/1.1` offered by default. `gpeople_api_url` builds a URL for the passthrough.
- The TLS features go (`rustls-ring`, `rustls-aws`, `native-tls`, `vendored`) and `anyhow` with them: the application enables a provider on pimalaya-stream. `default` is `client` and `std`.
- Request bodies (a person, persons, a contact group, a photo) are no longer logged at trace.
- io-free, io-http, io-oauth (a dev dependency, for the live tests) and pimalaya-stream come by `[patch.crates-io]` git pins on their `coroutine-v2` branches; deny.toml already allows the pimalaya organisation. The unused dev dependencies `rustls`, `rustls-platform-verifier`, `tokio` and `tokio-rustls` go.

Out of scope: an io-pim backend for contacts (wave 3 of family-migration), the consumers (neverest, cardamum, carillon, the Android app), which move in wave 4; the report of this change says what each must change.
