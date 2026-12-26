---
cairn: change
id: shared-query-serializer
status: landed
created: 2026-12-07
---

# The query serializer is io-http's

## Why

The coroutine-v2 audit of 2026-12-06 found five copies of one serde serializer flattening a parameter struct into URL query pairs, src/v1/query.rs being one of them. io-http now holds the family's single copy, `io_http::rfc3986::query`, behind its `serde` feature (io-http `coroutine-v2` 08724f7, its cairn/changes/archive/query-serializer). The copy of this crate also swallowed a failure: `to_query_pairs` and `to_field_pairs` ended in `unwrap_or_default()`, and `to_field_mask` was built over them, so parameters the serializer refused sent their request with no query, or with an empty mask, and no error.

## What

- src/v1/query.rs removed; io-http's own tests/query.rs holds the merged tests of the five copies.
- `client` turns on io-http's `serde` feature.
- The five sites of `to_query_pairs` call `http_query_serialize(params)?` (`contactGroups.list`, `otherContacts.list`, `people.connections.list`, `people.listDirectoryPeople`, `people.searchDirectoryPeople`) and the eight sites of `to_field_pairs` call `http_query_field_serialize("sources", sources)?`. The three `skip_serializing_if` attributes name `http_query_is_false`.
- `to_field_mask` stays in the crate, the comma-joined mask being this API's own format: it moves to `v1::send`, is rebuilt over `http_query_field_serialize` and returns `Result<String, GpeopleSendError>`. Its twenty-four call sites take `?`.
- A refused parameter or mask fails the call with `GpeopleSendError::InvalidRequest`, through `From<HttpQuerySerializeError> for GpeopleSendError`, shaped as io-gmail's conversion of its own query error: the reason holds the serializer's message and nothing returns it as a source.
- No URL changes. The call sites keep extending `query_pairs_mut()` as they did, so a listing with no mask and no parameter keeps its bare `?`: `http_query_append`, which io-gcal and io-gtasks use, would drop it.
- The pumps over `Http`, a vocabulary that never reads, take io-free's `ReadBufferNone` in place of `ReadBuffer::new(1, 1)`: the example of src/lib.rs, src/script.rs and tests/common/mod.rs.
- The lock moves io-http from 8e83850 to 08724f7 and io-free from 45a7cce to 840cad1.

## Limits

No parameter of the crate holds a value the serializer refuses: every field is a string, a number, a flag, a unit enum, or an option or a slice of those, and the masks are slices of unit enums. The failure cannot be provoked through a coroutine today, so the test runs the lines the call sites build their URL with over values of its own; `to_field_mask`, generic and public, is refused directly. The conversion guards a field of another shape added later.

`to_field_mask` keeps its name, which carries no `Gpeople` prefix. Dropping the bare `?` is a wire change left to decide.

Capabilities: requests.
