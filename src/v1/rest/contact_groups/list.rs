//! # List the People contact groups (`contactGroups.list`)
//!
//! <https://developers.google.com/people/api/rest/v1/contactGroups/list>

use alloc::{string::String, vec::Vec};

use io_free::{io::Io, vocab::Yields};
use io_http::{coroutine::HttpSend, rfc3986::query::http_query_serialize};
use log::{debug, trace};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::v1::{
    rest::contact_groups::{GpeopleContactGroup, GpeopleGroupField},
    send::{GPEOPLE_API_BASE, GpeopleSendError, gpeople_request, gpeople_send, to_field_mask},
};

/// Optional query parameters for listing contact groups
/// (`contactGroups.list`).
#[derive(Debug, Clone, Default, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpeopleContactGroupListParams<'a> {
    /// Maximum number of groups to return per page (server default: 30,
    /// max: 1000).
    pub page_size: Option<u32>,
    /// Token from a previous response to retrieve the next page.
    pub page_token: Option<&'a str>,
    /// Token from a previous response to perform incremental sync.
    pub sync_token: Option<&'a str>,
}

/// People REST contact groups listing response (one page of groups).
#[derive(Debug, Clone, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpeopleContactGroupListResponse {
    /// Contact groups returned for this page of results.
    #[serde(default)]
    pub contact_groups: Vec<GpeopleContactGroup>,
    /// Token to pass as `page_token` to retrieve the next page.
    #[serde(default)]
    pub next_page_token: Option<String>,
    /// Token to pass as `sync_token` on the next incremental sync.
    #[serde(default)]
    pub next_sync_token: Option<String>,
    /// Total number of groups across all pages, none when unknown (a
    /// sync-token listing answers `-1`).
    #[serde(default, deserialize_with = "crate::v1::rest::deserialize_total")]
    pub total_items: Option<u32>,
}

/// I/O-free coroutine listing a page of contact groups for the given
/// field mask and optional pagination and sync parameters
/// (`contactGroups.list`).
pub async fn gpeople_contact_group_list<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    group_fields: &[GpeopleGroupField],
    params: &GpeopleContactGroupListParams<'_>,
) -> Result<GpeopleContactGroupListResponse, GpeopleSendError> {
    debug!("prepare people contact groups listing");
    trace!("group_fields: {group_fields:?}");
    trace!("params: {params:?}");

    let mut url = Url::parse(GPEOPLE_API_BASE)?.join("contactGroups")?;

    {
        let mut pairs = url.query_pairs_mut();
        if !group_fields.is_empty() {
            pairs.append_pair("groupFields", &to_field_mask(group_fields)?);
        }
        pairs.extend_pairs(http_query_serialize(params)?);
    }

    let request = gpeople_request(http_auth, "GET", url)?;
    let out = gpeople_send(io, request).await?;

    debug!("people contact groups listed");
    trace!("out: {out:?}");

    Ok(out)
}
