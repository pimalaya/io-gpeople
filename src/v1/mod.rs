//! People API v1.
//!
//! `rest` mirrors the REST resource tree (`people`, `contactGroups`,
//! `otherContacts`); `send` and `query` are the shared request
//! primitives, and `client` the client surfaces.

#[cfg(feature = "client")]
pub mod client;
#[cfg(feature = "client")]
pub mod query;
pub mod rest;
#[cfg(feature = "client")]
pub mod send;
