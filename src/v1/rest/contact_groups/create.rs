//! Create a People contact group (`contactGroups.create`).
//!
//! <https://developers.google.com/people/api/rest/v1/contactGroups/create>

use alloc::string::String;

use io_free::{io::Io, vocab::Yields};
use io_http::coroutine::HttpSend;
use log::{debug, trace};
use secrecy::SecretString;
use serde::Serialize;
use url::Url;

use crate::v1::{
    query::to_field_mask,
    rest::contact_groups::{GpeopleContactGroup, GpeopleGroupField},
    send::{GPEOPLE_API_BASE, GpeopleSendError, gpeople_request_json, gpeople_send},
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request<'a> {
    contact_group: &'a GpeopleContactGroup,
    #[serde(skip_serializing_if = "String::is_empty")]
    read_group_fields: String,
}

/// I/O-free coroutine creating a contact group from a whole group
/// resource (`contactGroups.create`).
///
/// `group.name` must be non-empty. `read_group_fields` controls the
/// fields in the response. The group sent is never logged; the group the
/// server returns is, at trace level.
pub async fn gpeople_contact_group_create<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    group: &GpeopleContactGroup,
    read_group_fields: &[GpeopleGroupField],
) -> Result<GpeopleContactGroup, GpeopleSendError> {
    debug!("prepare people contact group for creation");
    trace!("read_group_fields: {read_group_fields:?}");

    let name_is_empty = group
        .name
        .as_deref()
        .is_none_or(|name| name.trim().is_empty());

    if name_is_empty {
        let err = GpeopleSendError::InvalidRequest("Group name cannot be empty".into());
        return Err(err);
    }

    let url = Url::parse(GPEOPLE_API_BASE)?.join("contactGroups")?;

    let body = Request {
        contact_group: group,
        read_group_fields: to_field_mask(read_group_fields),
    };

    let request = gpeople_request_json(http_auth, "POST", url, &body)?;
    let out = gpeople_send(io, request).await?;

    debug!("people contact group created");
    trace!("out: {out:?}");

    Ok(out)
}
