//! # List the domain directory people (`people.listDirectoryPeople`)
//!
//! Google Workspace only: requires a domain-wide directory.
//!
//! <https://developers.google.com/people/api/rest/v1/people/listDirectoryPeople>

use alloc::{string::String, vec::Vec};

use io_free::{io::Io, vocab::Yields};
use io_http::{
    coroutine::HttpSend,
    rfc3986::query::{http_query_field_serialize, http_query_is_false, http_query_serialize},
};
use log::{debug, trace};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::v1::{
    rest::people::{
        GpeopleDirectoryMergeSourceType, GpeopleDirectorySourceType, GpeoplePerson,
        GpeoplePersonField,
    },
    send::{GPEOPLE_API_BASE, GpeopleSendError, gpeople_request, gpeople_send, to_field_mask},
};

/// Optional query parameters for listing directory people
/// (`people.listDirectoryPeople`).
#[derive(Debug, Clone, Default, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpeopleDirectoryListParams<'a> {
    /// Additional person data to merge into each directory entry.
    pub merge_sources: &'a [GpeopleDirectoryMergeSourceType],
    /// Maximum number of people to return per page (max 1000).
    pub page_size: Option<u32>,
    /// Page token from a previous response, used to retrieve the next page.
    pub page_token: Option<&'a str>,
    /// When true, a `next_sync_token` is included in the final page response.
    #[serde(skip_serializing_if = "http_query_is_false")]
    pub request_sync_token: bool,
    /// Sync token from a previous full listing, for incremental change fetch.
    pub sync_token: Option<&'a str>,
}

/// People REST directory people listing response (one page of persons).
#[derive(Debug, Clone, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpeopleDirectoryListResponse {
    /// Directory persons returned for this page.
    #[serde(default)]
    pub people: Vec<GpeoplePerson>,
    /// Token for retrieving the next page; absent on the final page.
    #[serde(default)]
    pub next_page_token: Option<String>,
    /// Token for fetching incremental changes on subsequent calls.
    #[serde(default)]
    pub next_sync_token: Option<String>,
}

/// I/O-free coroutine listing a page of the domain directory people
/// (`people.listDirectoryPeople`).
///
/// Both `read_mask` and `sources` must be non-empty. `params` carries
/// optional merge sources, pagination, and sync-token arguments.
pub async fn gpeople_directory_list<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    read_mask: &[GpeoplePersonField],
    sources: &[GpeopleDirectorySourceType],
    params: &GpeopleDirectoryListParams<'_>,
) -> Result<GpeopleDirectoryListResponse, GpeopleSendError> {
    debug!("prepare people directory listing");
    trace!("read_mask: {read_mask:?}");
    trace!("sources: {sources:?}");
    trace!("params: {params:?}");

    if read_mask.is_empty() {
        let err = GpeopleSendError::InvalidRequest("Read mask cannot be empty".into());
        return Err(err);
    }

    if sources.is_empty() {
        let err = GpeopleSendError::InvalidRequest("Directory sources cannot be empty".into());
        return Err(err);
    }

    let mut url = Url::parse(GPEOPLE_API_BASE)?.join("./people:listDirectoryPeople")?;

    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("readMask", &to_field_mask(read_mask)?);
        pairs.extend_pairs(http_query_field_serialize("sources", sources)?);
        pairs.extend_pairs(http_query_serialize(params)?);
    }

    let request = gpeople_request(http_auth, "GET", url)?;
    let out = gpeople_send(io, request).await?;

    debug!("people directory listed");
    trace!("out: {out:?}");

    Ok(out)
}
