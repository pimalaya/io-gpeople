//! Update a People contact group (`contactGroups.update`).
//!
//! The group must carry its server-assigned resource name and the etag
//! from the latest read; every field named in the update mask is fully
//! replaced.
//!
//! <https://developers.google.com/people/api/rest/v1/contactGroups/update>

use alloc::string::String;

use io_free::{io::Io, vocab::Yields};
use io_http::coroutine::HttpSend;
use log::{debug, trace};
use secrecy::SecretString;
use serde::Serialize;

use crate::v1::{
    query::to_field_mask,
    rest::contact_groups::{GpeopleContactGroup, GpeopleGroupField},
    send::{GpeopleSendError, gpeople_request_json, gpeople_send, resource_url},
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request<'a> {
    contact_group: &'a GpeopleContactGroup,
    #[serde(skip_serializing_if = "String::is_empty")]
    update_group_fields: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    read_group_fields: String,
}

/// I/O-free coroutine updating a contact group, replacing the masked
/// fields (`contactGroups.update`; only `name` and `clientData` can be
/// updated).
///
/// `update_group_fields` names the fields to replace;
/// `read_group_fields` controls the response. The group sent is never
/// logged, its resource name is; the group the server returns is, at
/// trace level.
///
/// An etag mismatch after a lost connection may come from the caller's
/// own write: io-http's layer resends a PUT once on a new connection when
/// a reused one fails before any byte of the response, and a first
/// attempt that landed moved the etag the second carries. Read the group
/// again before taking it for a concurrent change.
pub async fn gpeople_contact_group_update<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    group: &GpeopleContactGroup,
    update_group_fields: &[GpeopleGroupField],
    read_group_fields: &[GpeopleGroupField],
) -> Result<GpeopleContactGroup, GpeopleSendError> {
    debug!("prepare people contact group for update");
    trace!("resource_name: {:?}", group.resource_name);
    trace!("update_group_fields: {update_group_fields:?}");
    trace!("read_group_fields: {read_group_fields:?}");

    if group.resource_name.trim().is_empty() {
        let err = GpeopleSendError::InvalidRequest("Group resource name cannot be empty".into());
        return Err(err);
    }

    let url = resource_url("contactGroups", &group.resource_name, "")?;

    let body = Request {
        contact_group: group,
        update_group_fields: to_field_mask(update_group_fields),
        read_group_fields: to_field_mask(read_group_fields),
    };

    let request = gpeople_request_json(http_auth, "PUT", url, &body)?;
    let out = gpeople_send(io, request).await?;

    debug!("people contact group updated");
    trace!("out: {out:?}");

    Ok(out)
}
