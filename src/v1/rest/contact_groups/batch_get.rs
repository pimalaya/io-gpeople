//! Get a batch of People contact groups (`contactGroups.batchGet`).
//!
//! <https://developers.google.com/people/api/rest/v1/contactGroups/batchGet>

use alloc::{
    string::{String, ToString},
    vec::Vec,
};

use io_free::{io::Io, vocab::Yields};
use io_http::coroutine::HttpSend;
use log::{debug, trace};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::v1::{
    query::to_field_mask,
    rest::contact_groups::{GpeopleContactGroupResponse, GpeopleGroupField},
    send::{GPEOPLE_API_BASE, GpeopleSendError, gpeople_request, gpeople_send},
};

/// People REST contact groups batch retrieval response (one entry per
/// requested resource name).
#[derive(Debug, Clone, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpeopleContactGroupBatchGetResponse {
    /// One entry per requested resource name, in the same order.
    #[serde(default)]
    pub responses: Vec<GpeopleContactGroupResponse>,
}

/// I/O-free coroutine getting contact groups by full resource names,
/// 200 at most, with an optional member cap and a field mask
/// (`contactGroups.batchGet`).
pub async fn gpeople_contact_group_batch_get<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    resource_names: &[String],
    max_members: Option<u32>,
    group_fields: &[GpeopleGroupField],
) -> Result<GpeopleContactGroupBatchGetResponse, GpeopleSendError> {
    debug!("prepare people contact groups batch retrieval");
    trace!("resource_names: {resource_names:?}");
    trace!("max_members: {max_members:?}");
    trace!("group_fields: {group_fields:?}");

    if resource_names.is_empty() {
        let err = GpeopleSendError::InvalidRequest("Resource names cannot be empty".into());
        return Err(err);
    }

    let mut url = Url::parse(GPEOPLE_API_BASE)?.join("./contactGroups:batchGet")?;

    {
        let mut pairs = url.query_pairs_mut();
        for resource_name in resource_names {
            pairs.append_pair("resourceNames", resource_name);
        }
        if let Some(max_members) = max_members {
            pairs.append_pair("maxMembers", &max_members.to_string());
        }
        if !group_fields.is_empty() {
            pairs.append_pair("groupFields", &to_field_mask(group_fields));
        }
    }

    let request = gpeople_request(http_auth, "GET", url)?;
    let out = gpeople_send(io, request).await?;

    debug!("people contact groups batch retrieved");
    trace!("out: {out:?}");

    Ok(out)
}
