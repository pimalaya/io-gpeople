---
cairn: tasks
change: shared-query-serializer
---

# Tasks

- [x] Test `refuses_a_parameter_the_query_cannot_carry` (tests/coroutines.rs), seen failing on the code before with `to_query_pairs`, `to_field_pairs` and the old `to_field_mask`: the three URLs came back `Ok`, with a bare `?` or `personFields=`
- [x] Test `writes_the_whole_query_of_a_listing` (tests/coroutines.rs), pinning two whole request lines, seen passing on the code before and after; it takes the place of `serializes_params_into_query_pairs`, same parameters, asserted on the wire
- [x] `joins_field_masks` unwraps the `Result`
- [x] Cargo.lock re-locked: io-http 08724f7, io-free 840cad1; `client` turns on `io-http/serde`
- [x] src/v1/query.rs removed
- [x] Five call sites on `http_query_serialize(..)?`, eight on `http_query_field_serialize(..)?`, three attributes on `http_query_is_false`
- [x] `to_field_mask` in src/v1/send.rs, returning a `Result`; twenty-four call sites on `?`
- [x] `From<HttpQuerySerializeError> for GpeopleSendError` (src/v1/send.rs)
- [x] `ReadBufferNone` in the example of src/lib.rs, src/script.rs and tests/common/mod.rs
- [x] Header of src/lib.rs and of src/v1/mod.rs
- [x] CHANGELOG `[Unreleased]`
- [x] Spec folded, log written, change archived
