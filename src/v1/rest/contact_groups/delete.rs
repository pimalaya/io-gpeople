//! # Delete a People contact group (`contactGroups.delete`)
//!
//! <https://developers.google.com/people/api/rest/v1/contactGroups/delete>

use io_free::{io::Io, vocab::Yields};
use io_http::coroutine::HttpSend;
use log::{debug, trace};
use secrecy::SecretString;

use crate::v1::send::{
    GpeopleNoResponse, GpeopleSendError, gpeople_request, gpeople_send, resource_url,
};

/// I/O-free coroutine deleting a contact group, optionally deleting its
/// contacts too (`contactGroups.delete`).
///
/// Pass `delete_contacts: true` to also delete all contacts that belong
/// only to this group.
pub async fn gpeople_contact_group_delete<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    resource_name: &str,
    delete_contacts: bool,
) -> Result<GpeopleNoResponse, GpeopleSendError> {
    debug!("prepare people contact group for deletion");
    trace!("resource_name: {resource_name:?}");
    trace!("delete_contacts: {delete_contacts:?}");

    if resource_name.trim().is_empty() {
        let err = GpeopleSendError::InvalidRequest("Group resource name cannot be empty".into());
        return Err(err);
    }

    let mut url = resource_url("contactGroups", resource_name, "")?;

    if delete_contacts {
        url.query_pairs_mut().append_pair("deleteContacts", "true");
    }

    let request = gpeople_request(http_auth, "DELETE", url)?;
    let out = gpeople_send(io, request).await?;

    debug!("people contact group deleted");
    trace!("out: {out:?}");

    Ok(out)
}
