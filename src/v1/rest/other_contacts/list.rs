//! # List the other contacts (`otherContacts.list`)
//!
//! List the authenticated user's "Other contacts"
//! (`otherContacts.list`).
//!
//! Set `request_sync_token` on the first full listing, then pass the
//! returned `next_sync_token` back as `sync_token` to fetch incremental
//! changes.
//!
//! <https://developers.google.com/people/api/rest/v1/otherContacts/list>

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
    rest::people::{GpeoplePerson, GpeoplePersonField, GpeopleReadSourceType},
    send::{GPEOPLE_API_BASE, GpeopleSendError, gpeople_request, gpeople_send, to_field_mask},
};

/// Optional query parameters for listing "Other contacts"
/// (`otherContacts.list`).
#[derive(Debug, Clone, Default, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpeopleOtherContactListParams<'a> {
    /// Maximum number of contacts to return per page (1–1000; default 100).
    pub page_size: Option<u32>,
    /// Page token received from a previous response's `next_page_token`.
    pub page_token: Option<&'a str>,
    /// When `true`, a `next_sync_token` is included in the last response
    /// page for use in subsequent incremental sync requests.
    #[serde(skip_serializing_if = "http_query_is_false")]
    pub request_sync_token: bool,
    /// Token from a prior `next_sync_token`; causes the response to
    /// return only changes since the previous full sync.
    pub sync_token: Option<&'a str>,
    /// Data sources to include in the response.
    pub sources: &'a [GpeopleReadSourceType],
}

/// People REST "Other contacts" listing response (one page of persons).
#[derive(Debug, Clone, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpeopleOtherContactListResponse {
    /// Persons returned for this page of results.
    #[serde(default)]
    pub other_contacts: Vec<GpeoplePerson>,
    /// Token to retrieve the next page; absent on the last page.
    #[serde(default)]
    pub next_page_token: Option<String>,
    /// Token to use in a future incremental sync; present only on the
    /// last page when `request_sync_token` was set.
    #[serde(default)]
    pub next_sync_token: Option<String>,
    /// Total number of contacts in the list, without page filtering.
    #[serde(default)]
    pub total_size: Option<u32>,
}

/// I/O-free coroutine listing a page of "Other contacts" with the given
/// `read_mask` fields and optional query `params` (`otherContacts.list`).
pub async fn gpeople_other_contact_list<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    read_mask: &[GpeoplePersonField],
    params: &GpeopleOtherContactListParams<'_>,
) -> Result<GpeopleOtherContactListResponse, GpeopleSendError> {
    debug!("prepare people other contacts listing");
    trace!("read_mask: {read_mask:?}");
    trace!("params: {params:?}");

    if read_mask.is_empty() {
        let err = GpeopleSendError::InvalidRequest("Read mask cannot be empty".into());
        return Err(err);
    }

    let mut url = Url::parse(GPEOPLE_API_BASE)?.join("otherContacts")?;

    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("readMask", &to_field_mask(read_mask)?);
        pairs.extend_pairs(http_query_serialize(params)?);
    }

    let request = gpeople_request(http_auth, "GET", url)?;
    let out = gpeople_send(io, request).await?;

    debug!("people other contacts listed");
    trace!("out: {out:?}");

    Ok(out)
}
