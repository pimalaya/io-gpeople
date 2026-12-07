#![no_std]
#![deny(missing_docs)]
#![cfg_attr(docsrs, feature(doc_cfg))]

//! # io-gpeople
//!
//! I/O-free coroutines for the [Google People REST API] on
//! [io-free](io_free): every method is a plain `async fn` asking
//! [io-http]'s `HttpSend` of its host instead of performing I/O itself
//! (the request and the network profile it connects with go up, an owned
//! response comes back). Who answers it is the application's choice:
//! io-http's layer over io-free's network requests, one connection per
//! origin, or an HTTP stack of its own. The `std` feature ships a
//! ready-made blocking client for callers who just want a working one.
//!
//! [Google People REST API]: https://developers.google.com/people/api/rest
//! [io-http]: https://docs.rs/io-http
//!
//! io-gpeople is the contacts sibling of [io-gmail] (mail), [io-gcal]
//! (calendar) and [io-gtasks] (tasks): same shape, same vendor.
//!
//! [io-gmail]: https://docs.rs/io-gmail
//! [io-gcal]: https://docs.rs/io-gcal
//! [io-gtasks]: https://docs.rs/io-gtasks
//!
//! ## Layers and features
//!
//! 1. **I/O-free coroutines** (`client` feature, on by default,
//!    `no_std`): the whole People REST logic, bound by `Yields<HttpSend>`
//!    only. Without it the crate keeps the `no_std` resource types and
//!    the `vcard` projection.
//! 2. **Client surfaces** ([`v1::client`], `client` feature): the
//!    [`GpeopleClient`](v1::client::GpeopleClient) and
//!    [`GpeopleClientAsync`](v1::client::GpeopleClientAsync) trait pair,
//!    every method a default over `run`, with no std; and, under the
//!    `std` feature (implying `connect`, which implies `client`),
//!    [`GpeopleClientStd`](v1::client::std::GpeopleClientStd), io-http's
//!    blocking client over pimalaya-stream's `NetHost`. The crate picks
//!    no TLS provider: the application enables one on pimalaya-stream.
//!    Its options,
//!    [`GpeopleClientOptions`](v1::client::connect::GpeopleClientOptions),
//!    need no runtime: the `connect` feature gives them alone.
//!
//! The `vcard` feature adds the vCard projection of a person and back,
//! in `v1::rest::people::vcard`.
//!
//! ## Layout: everything under `v1`
//!
//! The People API is versioned (`/v1/`), so the crate is too:
//! everything lives under [`v1`]. A future People v2 would slot in as a
//! sibling `v2` without breaking `v1` consumers.
//!
//! Inside [`v1`], [`v1::rest`] mirrors the REST reference one to one:
//! each resource is a folder ([`v1::rest::people`],
//! [`v1::rest::contact_groups`], `v1::rest::other_contacts`) and each
//! method a file named after the API method in snake_case (`getBatchGet`
//! becomes `get_batch_get`). A reader who knows the reference knows
//! where to look.
//!
//! ## The exchange
//!
//! A People call is a single HTTP request/response, so every REST
//! coroutine is a thin wrapper around one shared exchange,
//! `v1::send::gpeople_send`: it sends the authorized request built by
//! `gpeople_request`, `gpeople_request_json` or `gpeople_request_with`
//! (the `Authorization` header value, `Accept: application/json`, an
//! optional JSON body) and parses either the 2xx body into `T` or
//! People's JSON error envelope into `GpeopleSendError`. The envelope is
//! kept whole in `GpeopleApiError` (status, `errors[].reason`, `status`
//! and `details[].reason`), so callers match rate limits and an expired
//! sync token on Google's codes rather than on the message text.
//! Redirects are never followed: a 3xx fails with an unexpected-redirect
//! error naming the URL. A credential that would split the request (a
//! token holding a line break) is refused before anything is asked.
//! Connections are the host's: no output carries a keep-alive flag. An
//! empty 2xx body reads as `{}`: the `GpeopleNoResponse` unit marker
//! ignores it (delete), and a struct response takes its defaults.
//!
//! Every request carries the default `NetProfile`: a host serving several
//! backends sets the profile of the backend whose coroutine it runs.
//!
//! ## Naming
//!
//! Public items follow `<Domain><Target><Verb><Ext>`: the domain is
//! `Gpeople`, the target-verb pair mirrors the REST method with a
//! singular target (`gpeople_person_get` for `people.get`,
//! `gpeople_connection_list` for `people.connections.list`,
//! `gpeople_contact_batch_create` for `people.batchCreateContacts`) and
//! the extension distinguishes companions (`Params`, `Response`). Pure
//! data resources omit the verb ([`v1::rest::people::GpeoplePerson`],
//! [`v1::rest::contact_groups::GpeopleContactGroup`]).
//!
//! ## Types
//!
//! Domain types are `Gpeople`-prefixed, never re-exported at the crate
//! root, and mirror the REST schema fully. A full-resource request body
//! takes the whole resource by reference; enum-valued wire fields are
//! typed `Gpeople`-prefixed enums, while free-form `type` labels stay
//! `Option<String>` since the API accepts custom values there. An enum a
//! response fills reads a value it does not know as its `Unknown`
//! variant, which a write leaves out. Field masks take
//! `&[GpeoplePersonField]` / `&[GpeopleGroupField]` joined by
//! `v1::send::to_field_mask`; list methods take a borrowed `*Params`
//! struct flattened into query pairs by io-http's
//! `http_query_serialize`. A mask or a parameter the serializer refuses
//! fails the call.
//!
//! ## Incremental sync
//!
//! The People API has no push channel and no history log: incremental
//! sync is a token loop on the list methods. `people.connections.list`
//! and `otherContacts.list` return a sync token on the last page;
//! passing it back returns only what changed (deletions come back
//! flagged `metadata.deleted`). An expired token surfaces as a 410, or
//! as a 400 carrying `EXPIRED_SYNC_TOKEN`, both told by
//! `GpeopleSendError::is_sync_token_expired`, which callers handle by
//! re-baselining with a full listing. The etag gotcha `updateContact`
//! exposes is documented in
//! [cairn/spec/etags.md](https://github.com/pimalaya/io-gpeople/blob/master/cairn/spec/etags.md).
//!
//! ## Authentication and intentional omissions
//!
//! io-gpeople does no OAuth itself: People only accepts OAuth 2.0 bearer
//! tokens, so the credential is the `Authorization` header value
//! `Bearer <token>`, held as a `SecretString`, and minting or refreshing
//! the token is the caller's job. `Person` fields the reference marks as
//! returning no data (`ageRange`, `residences`, ...) and the deprecated
//! `requestMask.includeField` query parameter are deliberately omitted.
//!
//! ## Logging
//!
//! Coroutines pair a `debug!` lifecycle line with one `trace!` per input
//! variable when they start, request bodies apart (the person, the
//! contact group or the photo a write sends is never logged, the
//! resource names and masks are), and a `debug!` plus
//! `trace!("out: ...")` when they complete, the parsed response included
//! (the person or the contact group the server returns); the crate never
//! logs above `debug!`. The list and search coroutines trace their params
//! and queries, page and sync tokens included. A URL is logged through
//! io-http's `HttpUrlLog`: its userinfo marked `[REDACTED]@`, its query
//! values redacted behind their keys.
//!
//! ## Example
//!
//! A host answering `HttpSend` itself, with an HTTP stack of its own,
//! matches it in its own loop:
//!
//! ```rust
//! # #[cfg(feature = "client")]
//! # fn main() {
//! use std::pin::pin;
//!
//! use io_free::{
//!     buffer::ReadBufferNone,
//!     io::Io,
//!     pump::{Pump, PumpState},
//! };
//! use io_gpeople::v1::rest::people::{
//!     GpeoplePersonField, connections::list::gpeople_connection_list,
//! };
//! use io_http::{
//!     coroutine::{Http, HttpOutput, HttpSendError, HttpSendParams, HttpYield},
//!     rfc9110::{response::HttpResponse, status::HttpStatusCode},
//! };
//! use secrecy::SecretString;
//!
//! /// The platform's own HTTP stack.
//! fn platform_send(
//!     params: HttpSendParams,
//! ) -> Result<HttpResponse, HttpSendError> {
//!     assert_eq!(params.request.url.path(), "/v1/people/me/connections");
//!
//!     Ok(HttpResponse {
//!         status: HttpStatusCode(200),
//!         version: "HTTP/1.1".into(),
//!         headers: Vec::new(),
//!         body: br#"{"connections":[{"resourceName":"people/c1"}]}"#.to_vec(),
//!     })
//! }
//!
//! let auth = SecretString::from("Bearer token");
//! let fields = [GpeoplePersonField::Names];
//! let params = Default::default();
//! let io = Io::<Http>::new();
//! let coroutine = pin!(gpeople_connection_list(io, &auth, &fields, &params));
//! let buffers = ReadBufferNone::default();
//! let mut pump = Pump::<Http, _, _>::new(coroutine, buffers);
//!
//! let page = loop {
//!     match pump.resume() {
//!         PumpState::Yielded {
//!             request: HttpYield::Send(params),
//!             answer,
//!         } => answer.reply(HttpOutput::Send(platform_send(params))),
//!         PumpState::Yielded { .. } => unreachable!("no stream asked"),
//!         PumpState::Complete(page) => break page.unwrap(),
//!     }
//! };
//!
//! assert_eq!(page.connections[0].resource_name, "people/c1");
//! # }
//! # #[cfg(not(feature = "client"))]
//! # fn main() {}
//! ```

extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

pub mod v1;
