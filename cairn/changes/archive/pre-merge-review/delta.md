---
cairn: delta
change: pre-merge-review
---

## ADDED Requirements

### Requirement: An error message says its own level once

Every error SHALL be written by hand, with its own `Display` and `Error`, and no derive crate. A `Display` SHALL never print the error it wraps, which `source()` alone returns, so that a chain walked through `source()` says each level once; a variant holding only a cause opaque to the caller (the reason of `GpeopleSendError::InvalidRequest`) MAY print it. A transparent variant (`GpeopleSendError::Api`, both variants of `GpeopleClientError`) SHALL show its inner error's message and hand on its inner error's source.

#### Scenario: A connection that could not open

- **GIVEN** `GpeopleSendError::Send` holding io-http's `HttpSendError::Connect`
- **WHEN** its chain is walked through `source()`
- **THEN** it reads "People HTTP request failed", then io-http's "HTTP send failed: cannot connect", then the network error, no message repeating another

### Requirement: Only a safe method is worth sending again on a 5xx

`GpeopleApiError` SHALL carry the method of the refused request in `method`, which the exchange fills in and `GpeopleApiError::parse` leaves empty. `GpeopleApiError::is_retryable`, and `GpeopleSendError::is_retryable` over it, SHALL be true for a rate limit (`is_rate_limited`) whatever the method, Google having taken none of it, and for a 500, 502, 503 or 504 only when the method is safe (GET, HEAD, OPTIONS, TRACE): a write answered by a 5xx may have landed, and sent again could apply twice or read as a 404. An empty method SHALL read as a write.

#### Scenario: A deletion answered 503

- **GIVEN** `gpeople_contact_delete` answered 503
- **WHEN** the caller asks `is_retryable`
- **THEN** it is false, while a `people.get` answered 503 and a deletion answered 429 are worth sending again

## MODIFIED Requirements

### Requirement: The std client keeps one connection per origin

`GpeopleClientStd` (`std` feature) SHALL answer the requests of `Http` with io-http's `HttpClientStd`, its `HttpLayer` keeping one connection per origin over pimalaya-stream's `NetHost`, a read waiting `read_timeout`, 60 s by default (io-http's `HTTP_READ_TIMEOUT`), which bounds the connect, the TLS handshake and each write too. It SHALL offer `http/1.1` through ALPN unless `tls.rustls.alpn` names protocols, which then replace it. `GpeopleClientStd::new` SHALL take the header value as a `SecretString` and `GpeopleClientStdOptions`, and SHALL send nothing. Its `Debug` SHALL NOT show the credential. The crate SHALL pick no TLS provider. The layer resends a request of a safe method (GET) once on a new connection when a reused one fails before any byte of the response, io-http's family policy. A write lost that way (PUT, PATCH, POST, DELETE) SHALL fail with the network error that lost it, written once, which `GpeopleClientError::http_send_error` finds: its first attempt may have landed, so the caller reads the resource again before sending it again. Sent again after a landed first attempt, a `people.deleteContact` would fail with 404, and a `contactGroups.update` carrying the etag its first attempt moved as an etag mismatch. The docs of `GpeopleClientStd`, `GpeopleClient`, `GpeopleClientAsync`, `gpeople_contact_delete` and `gpeople_contact_group_update` SHALL say so.

### Requirement: Names take a singular target

Coroutines SHALL be named `gpeople_<target>_<verb>` with a singular target (`gpeople_connection_list`, `gpeople_contact_search`, `gpeople_other_contact_list`), a batch method keeping its REST batch verb after the target (`gpeople_contact_batch_create` for `people.batchCreateContacts`, `gpeople_person_batch_get` for `people.getBatchGet`), `contactGroups.members.modify` being `gpeople_contact_group_member_modify`, and the directory methods `gpeople_directory_list` and `gpeople_directory_search`. Their `Params` and `Response` companions SHALL take the name of their function (`GpeopleConnectionListParams`, `GpeopleContactBatchCreateResponse`), a response several functions share taking the name of what they do (`GpeopleSearchResponse`, answering `gpeople_contact_search` and `gpeople_other_contact_search`). The resource types keep the names the reference gives them (`GpeoplePerson`, `GpeopleContactGroup`).

## REMOVED Requirements
