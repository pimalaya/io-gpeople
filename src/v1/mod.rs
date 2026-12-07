//! # People API v1
//!
//! `rest` mirrors the REST resource tree (`people`, `contactGroups`,
//! `otherContacts`); `send` holds the shared request primitives, and
//! `client` the client surfaces.

#[cfg(feature = "client")]
pub mod client;
pub mod rest;
#[cfg(feature = "client")]
pub mod send;
