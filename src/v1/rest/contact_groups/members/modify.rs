//! # Modify the members of a contact group (`contactGroups.members.modify`)
//!
//! Modify the members of a People contact group
//! (`contactGroups.members.modify`).
//!
//! Contacts can be removed from any group but can only be added to a
//! user group.
//!
//! <https://developers.google.com/people/api/rest/v1/contactGroups.members/modify>

use alloc::{string::String, vec::Vec};

use io_free::{io::Io, vocab::Yields};
use io_http::coroutine::HttpSend;
use log::{debug, trace};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};

use crate::v1::send::{GpeopleSendError, gpeople_request_json, gpeople_send, resource_url};

/// People REST contact group members modification response (the person
/// resource names that could not be processed).
#[derive(Debug, Clone, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpeopleContactGroupMemberModifyResponse {
    /// Person resource names from the request that were not found.
    #[serde(default)]
    pub not_found_resource_names: Vec<String>,
    /// Person resource names that could not be removed because they belong
    /// to no other contact group.
    #[serde(default)]
    pub can_not_remove_last_contact_group_resource_names: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request<'a> {
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    resource_names_to_add: &'a [String],
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    resource_names_to_remove: &'a [String],
}

/// I/O-free coroutine adding person resource names to a contact group
/// and removing others from it (`contactGroups.members.modify`).
///
/// At least one of the add and remove slices must be non-empty;
/// additions require a user group.
pub async fn gpeople_contact_group_member_modify<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    resource_name: &str,
    resource_names_to_add: &[String],
    resource_names_to_remove: &[String],
) -> Result<GpeopleContactGroupMemberModifyResponse, GpeopleSendError> {
    debug!("prepare people contact group members modification");
    trace!("resource_name: {resource_name:?}");
    trace!("resource_names_to_add: {resource_names_to_add:?}");
    trace!("resource_names_to_remove: {resource_names_to_remove:?}");

    if resource_name.trim().is_empty() {
        let err = GpeopleSendError::InvalidRequest("Group resource name cannot be empty".into());
        return Err(err);
    }

    if resource_names_to_add.is_empty() && resource_names_to_remove.is_empty() {
        let err = GpeopleSendError::InvalidRequest(
            "Resource names to add and to remove cannot both be empty".into(),
        );
        return Err(err);
    }

    let url = resource_url("contactGroups", resource_name, "/members:modify")?;

    let body = Request {
        resource_names_to_add,
        resource_names_to_remove,
    };

    let request = gpeople_request_json(http_auth, "POST", url, &body)?;
    let out = gpeople_send(io, request).await?;

    debug!("people contact group members modified");
    trace!("out: {out:?}");

    Ok(out)
}
