---
cairn: delta
change: shared-query-serializer
---

## ADDED Requirements

### Requirement: Query parameters are serialized by io-http
A parameter struct SHALL reach the URL through io-http's `rfc3986::query` (`http_query_serialize`), and a single parameter through `http_query_field_serialize`, which the `client` feature turns on with io-http's `serde` feature; the crate SHALL hold no query serializer of its own. A field mask SHALL be joined by `v1::send::to_field_mask`, the names of its values separated by commas, over the same serializer. Parameters or a mask the serializer refuses SHALL fail the call with `GpeopleSendError::InvalidRequest` before any request is asked, its reason holding the serializer's message, which nothing returns as a source; the request SHALL NOT go out without its query, nor with an empty mask.

#### Scenario: A parameter of a shape the query cannot carry
- GIVEN parameters, a `sources` list or a mask holding a tuple, which the serializer refuses
- WHEN a URL is built as the coroutines taking parameters build theirs
- THEN the call fails with `InvalidRequest`, "Invalid People request: HTTP serialize query failed: parameters must be a flat struct of scalars and sequences", and has no source

#### Scenario: A listing with a mask, a token and two sources
- GIVEN `gpeople_connection_list` with the mask `names`, `emailAddresses`, a page size, a sync token and two sources
- WHEN the request is written
- THEN its query is `personFields=names%2CemailAddresses&pageSize=10&syncToken=sync-1&sources=READ_SOURCE_TYPE_CONTACT&sources=READ_SOURCE_TYPE_PROFILE`

## MODIFIED Requirements

## REMOVED Requirements
