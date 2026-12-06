//! Get a People contact group (`contactGroups.get`).
//!
//! <https://developers.google.com/people/api/rest/v1/contactGroups/get>

use alloc::string::ToString;

use io_free::{io::Io, vocab::Yields};
use io_http::coroutine::HttpSend;
use log::{debug, trace};
use secrecy::SecretString;

use crate::v1::{
    query::to_field_mask,
    rest::contact_groups::{GpeopleContactGroup, GpeopleGroupField},
    send::{GpeopleSendError, gpeople_request, gpeople_send, resource_url},
};

/// I/O-free coroutine getting a contact group by full resource name,
/// with an optional member cap and a field mask (`contactGroups.get`).
pub async fn gpeople_contact_group_get<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    resource_name: &str,
    max_members: Option<u32>,
    group_fields: &[GpeopleGroupField],
) -> Result<GpeopleContactGroup, GpeopleSendError> {
    debug!("prepare people contact group retrieval");
    trace!("resource_name: {resource_name:?}");
    trace!("max_members: {max_members:?}");
    trace!("group_fields: {group_fields:?}");

    if resource_name.trim().is_empty() {
        let err = GpeopleSendError::InvalidRequest("Group resource name cannot be empty".into());
        return Err(err);
    }

    let mut url = resource_url("contactGroups", resource_name, "")?;

    {
        let mut pairs = url.query_pairs_mut();
        if let Some(max_members) = max_members {
            pairs.append_pair("maxMembers", &max_members.to_string());
        }
        if !group_fields.is_empty() {
            pairs.append_pair("groupFields", &to_field_mask(group_fields));
        }
    }

    let request = gpeople_request(http_auth, "GET", url)?;
    let out = gpeople_send(io, request).await?;

    debug!("people contact group retrieved");
    trace!("out: {out:?}");

    Ok(out)
}
