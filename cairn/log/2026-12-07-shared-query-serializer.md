---
cairn: log
change: shared-query-serializer
landed: 2026-12-07
---

# The query serializer is io-http's

io-gpeople drops its copy of the family's query serializer (src/v1/query.rs, one of the five the coroutine-v2 audit of 2026-12-06 found) for io-http's `rfc3986::query` (io-http `coroutine-v2` 08724f7), which `client` turns on with io-http's `serde` feature. `v1::query::to_query_pairs`, `to_field_pairs`, `is_false` and `QueryError` are gone; the five listings and searches taking a parameter struct call `http_query_serialize`, the eight coroutines taking `sources` call `http_query_field_serialize`, and the parameter structs skip their flag with `http_query_is_false`.

`to_field_mask` stays, the comma-joined mask being this API's own format: it lives in `v1::send`, is built over `http_query_field_serialize` and returns `Result<String, GpeopleSendError>`.

The old copy swallowed a failure (`unwrap_or_default()`): parameters the serializer refused sent their request with no query, a refused mask an empty `personFields=`. The thirteen sites and the twenty-four masks now fail with `GpeopleSendError::InvalidRequest`, through `From<HttpQuerySerializeError> for GpeopleSendError`, the reason holding the serializer's message and no source returning it again (GUIDELINES crate-009). No parameter of the crate holds a value the serializer refuses today, so no call that worked fails now.

No URL changed: the call sites extend `query_pairs_mut()` as before, a listing with nothing set keeping its bare `?`, which io-http's `http_query_append` would drop; `writes_the_whole_query_of_a_listing` pins two whole request lines, the same on the code before. The pumps over `Http` (the example of src/lib.rs, src/script.rs, tests/common/mod.rs) take io-free's `ReadBufferNone` in place of `ReadBuffer::new(1, 1)`. The lock moved io-http from 8e83850 to 08724f7 and io-free from 45a7cce to 840cad1; io-http's entry gained `serde`.

Capabilities moved: requests ("Query parameters are serialized by io-http" added).

Verified by tests: `refuses_a_parameter_the_query_cannot_carry` (tests/coroutines.rs), seen failing on the code before, where the three URLs came back with a bare `?` or an empty mask; `writes_the_whole_query_of_a_listing`, passing before and after, in place of `serializes_params_into_query_pairs` (same parameters, asserted on the wire, the serializer's own cases being io-http's); `joins_field_masks` unwraps the `Result`; every other test passes unchanged.
