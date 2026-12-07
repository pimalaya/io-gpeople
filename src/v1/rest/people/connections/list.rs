//! # List the contacts of a user (`people.connections.list`)
//!
//! List the authenticated user's contacts
//! (`people.connections.list`).
//!
//! Set `request_sync_token` on the first full listing, then pass the
//! returned `next_sync_token` back as `sync_token` to fetch incremental
//! changes (deleted contacts come back with only `metadata.deleted`).
//!
//! <https://developers.google.com/people/api/rest/v1/people.connections/list>

use alloc::{string::String, vec::Vec};

use io_free::{io::Io, vocab::Yields};
use io_http::{
    coroutine::HttpSend,
    rfc3986::query::{http_query_is_false, http_query_serialize},
};
use log::{debug, trace};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::v1::{
    rest::people::{GpeoplePerson, GpeoplePersonField, GpeopleReadSourceType, GpeopleSortOrder},
    send::{GPEOPLE_API_BASE, GpeopleSendError, gpeople_request, gpeople_send, to_field_mask},
};

/// Optional query parameters for listing connections
/// (`people.connections.list`).
#[derive(Debug, Clone, Default, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpeopleConnectionListParams<'a> {
    /// Maximum number of connections to return per page (max 1000).
    pub page_size: Option<u32>,
    /// Page token from a previous response, used to retrieve the next page.
    pub page_token: Option<&'a str>,
    /// When true, a `next_sync_token` is included in the final page response.
    #[serde(skip_serializing_if = "http_query_is_false")]
    pub request_sync_token: bool,
    /// Sync token from a previous full listing, for incremental change fetch.
    pub sync_token: Option<&'a str>,
    /// Sort order for the returned connections.
    pub sort_order: Option<GpeopleSortOrder>,
    /// Data sources to include; defaults to all sources when empty.
    pub sources: &'a [GpeopleReadSourceType],
}

/// People REST connections listing response (one page of persons).
#[derive(Debug, Clone, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpeopleConnectionListResponse {
    /// Contacts returned for this page.
    #[serde(default)]
    pub connections: Vec<GpeoplePerson>,
    /// Token for retrieving the next page; absent on the final page.
    #[serde(default)]
    pub next_page_token: Option<String>,
    /// Token for fetching incremental changes on subsequent calls.
    #[serde(default)]
    pub next_sync_token: Option<String>,
    /// Total number of people in the list without pagination.
    #[serde(default)]
    pub total_people: Option<u32>,
    /// Total number of items in the list without pagination, none when
    /// unknown (a sync-token listing answers `-1`).
    #[serde(default, deserialize_with = "crate::v1::rest::deserialize_total")]
    pub total_items: Option<u32>,
}

/// I/O-free coroutine listing a page of the authenticated user's
/// contacts (`people.connections.list`; only `people/me` is a valid
/// owner).
///
/// `person_fields` must be non-empty; `params` carries optional
/// pagination and sync-token arguments.
pub async fn gpeople_connection_list<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    person_fields: &[GpeoplePersonField],
    params: &GpeopleConnectionListParams<'_>,
) -> Result<GpeopleConnectionListResponse, GpeopleSendError> {
    debug!("prepare people connections listing");
    trace!("person_fields: {person_fields:?}");
    trace!("params: {params:?}");

    if person_fields.is_empty() {
        let err = GpeopleSendError::InvalidRequest("Person fields cannot be empty".into());
        return Err(err);
    }

    let mut url = Url::parse(GPEOPLE_API_BASE)?.join("people/me/connections")?;

    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("personFields", &to_field_mask(person_fields)?);
        pairs.extend_pairs(http_query_serialize(params)?);
    }

    let request = gpeople_request(http_auth, "GET", url)?;
    let out = gpeople_send(io, request).await?;

    debug!("people connections listed");
    trace!("out: {out:?}");

    Ok(out)
}
