//! # Copy an other contact (`otherContacts.copyOtherContactToMyContactsGroup`)
//!
//! Copy an "Other contact" to the user's "myContacts" group
//! (`otherContacts.copyOtherContactToMyContactsGroup`).
//!
//! <https://developers.google.com/people/api/rest/v1/otherContacts/copyOtherContactToMyContactsGroup>

use alloc::string::String;

use io_free::{io::Io, vocab::Yields};
use io_http::coroutine::HttpSend;
use log::{debug, trace};
use secrecy::SecretString;
use serde::Serialize;

use crate::v1::{
    rest::people::{GpeoplePerson, GpeoplePersonField, GpeopleReadSourceType},
    send::{GpeopleSendError, gpeople_request_json, gpeople_send, resource_url, to_field_mask},
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request<'a> {
    copy_mask: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    read_mask: String,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    sources: &'a [GpeopleReadSourceType],
}

/// I/O-free coroutine copying the "Other contact" `resource_name` into
/// the user's "myContacts" group
/// (`otherContacts.copyOtherContactToMyContactsGroup`).
///
/// `copy_mask` selects which fields to copy (limited to
/// `emailAddresses`, `names`, `phoneNumbers`); `read_mask` and `sources`
/// control the returned `GpeoplePerson` representation.
pub async fn gpeople_other_contact_copy<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    resource_name: &str,
    copy_mask: &[GpeoplePersonField],
    read_mask: &[GpeoplePersonField],
    sources: &[GpeopleReadSourceType],
) -> Result<GpeoplePerson, GpeopleSendError> {
    debug!("prepare people other contact for copy");
    trace!("resource_name: {resource_name:?}");
    trace!("copy_mask: {copy_mask:?}");
    trace!("read_mask: {read_mask:?}");
    trace!("sources: {sources:?}");

    if resource_name.trim().is_empty() {
        let err = GpeopleSendError::InvalidRequest("Person resource name cannot be empty".into());
        return Err(err);
    }

    if copy_mask.is_empty() {
        let err = GpeopleSendError::InvalidRequest("Copy mask cannot be empty".into());
        return Err(err);
    }

    let tail = ":copyOtherContactToMyContactsGroup";
    let url = resource_url("otherContacts", resource_name, tail)?;

    let body = Request {
        copy_mask: to_field_mask(copy_mask)?,
        read_mask: to_field_mask(read_mask)?,
        sources,
    };

    let request = gpeople_request_json(http_auth, "POST", url, &body)?;
    let out = gpeople_send(io, request).await?;

    debug!("people other contact copied");
    trace!("out: {out:?}");

    Ok(out)
}
