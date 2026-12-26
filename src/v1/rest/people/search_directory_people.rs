//! # Search the domain directory people (`people.searchDirectoryPeople`)
//!
//! Google Workspace only: requires a domain-wide directory.
//!
//! <https://developers.google.com/people/api/rest/v1/people/searchDirectoryPeople>

use alloc::{string::String, vec::Vec};

use io_free::{io::Io, vocab::Yields};
use io_http::{
    coroutine::HttpSend,
    rfc3986::query::{http_query_field_serialize, http_query_serialize},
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

/// Optional query parameters for searching directory people
/// (`people.searchDirectoryPeople`).
#[derive(Debug, Clone, Default, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpeopleDirectorySearchParams<'a> {
    /// Additional person data to merge into each directory entry.
    pub merge_sources: &'a [GpeopleDirectoryMergeSourceType],
    /// Maximum number of people to return per page (max 100).
    pub page_size: Option<u32>,
    /// Page token from a previous response, used to retrieve the next page.
    pub page_token: Option<&'a str>,
}

/// People REST directory people search response (one page of persons).
#[derive(Debug, Clone, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpeopleDirectorySearchResponse {
    /// Directory persons matching the query for this page.
    #[serde(default)]
    pub people: Vec<GpeoplePerson>,
    /// Token for retrieving the next page; absent on the final page.
    #[serde(default)]
    pub next_page_token: Option<String>,
    /// Total number of matching people across all pages.
    #[serde(default)]
    pub total_size: Option<u32>,
}

/// I/O-free coroutine searching the domain directory people by
/// plain-text prefix query (`people.searchDirectoryPeople`).
///
/// Both `read_mask` and `sources` must be non-empty. `query` is a
/// plain-text prefix string matched against the directory entries.
pub async fn gpeople_directory_search<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    query: &str,
    read_mask: &[GpeoplePersonField],
    sources: &[GpeopleDirectorySourceType],
    params: &GpeopleDirectorySearchParams<'_>,
) -> Result<GpeopleDirectorySearchResponse, GpeopleSendError> {
    debug!("prepare people directory search");
    trace!("query: {query:?}");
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

    let mut url = Url::parse(GPEOPLE_API_BASE)?.join("./people:searchDirectoryPeople")?;

    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("query", query);
        pairs.append_pair("readMask", &to_field_mask(read_mask)?);
        pairs.extend_pairs(http_query_field_serialize("sources", sources)?);
        pairs.extend_pairs(http_query_serialize(params)?);
    }

    let request = gpeople_request(http_auth, "GET", url)?;
    let out = gpeople_send(io, request).await?;

    debug!("people directory searched");
    trace!("out: {out:?}");

    Ok(out)
}
