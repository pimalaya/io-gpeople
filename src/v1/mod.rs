//! # People API v1
//!
//! `rest` mirrors the REST resource tree (`people`, `contactGroups`,
//! `otherContacts`); `send` holds the shared request primitives, and
//! `client` the commands extending io-free's runners with the session
//! they are lent.

#[cfg(feature = "client")]
pub mod client;
pub mod rest;
#[cfg(feature = "client")]
pub mod send;
