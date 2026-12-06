---
cairn: spec
capability: responses
status: current
---

# Responses

How the coroutines read what the People API answers.

### Requirement: An unknown enum value reads as unknown

Every enum a response fills (`GpeopleSourceType`, `GpeopleObjectType`, `GpeopleAgeRange`, `GpeopleContentType`, `GpeopleMiscKeywordType`, `GpeopleNicknameType`, `GpeopleContactGroupType`) SHALL read a value the crate does not know as its `Unknown` variant rather than fail the whole response. A field holding `Unknown` SHALL be left out of every body it is written in, so a write never states a value the server did not give. The enums a caller alone fills (field masks, sources, sort orders) have no such variant.

#### Scenario: A source type to come

- **WHEN** a listing page holds a person whose `metadata.sources[].type` is `FUTURE_SOURCE`
- **THEN** the page parses, and that source type is `GpeopleSourceType::Unknown`

#### Scenario: Written back

- **WHEN** a person read with a nickname of type `FUTURE_NICKNAME` is sent in an update
- **THEN** the body holds the nickname's value and no `type` for it

### Requirement: An empty success body reads as an empty object

A 2xx response without a body SHALL be read as `{}`: `GpeopleNoResponse` ignores it, and a struct response takes the default of each of its fields.

#### Scenario: A photo deletion answered without a body

- **WHEN** `gpeople_contact_photo_delete` receives a 200 with an empty body
- **THEN** it completes with a response whose `person` is `None`

### Requirement: An unknown listing total reads as none

`total_items` on `GpeopleContactGroupListResponse` and `GpeopleConnectionListResponse` SHALL read a value outside `u32` (the `-1` People answers on a sync-token listing) as `None` rather than fail the page. The field stays `Option<u32>`.

#### Scenario: A sync-token listing

- **WHEN** a contact-groups or connections listing page holds `"totalItems": -1`
- **THEN** the page parses, its groups or connections are read, and `total_items` is `None`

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
