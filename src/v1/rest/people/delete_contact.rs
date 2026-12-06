//! Delete a People contact (`people.deleteContact`).
//!
//! <https://developers.google.com/people/api/rest/v1/people/deleteContact>

use io_free::{io::Io, vocab::Yields};
use io_http::coroutine::HttpSend;
use log::{debug, trace};
use secrecy::SecretString;

use crate::v1::send::{
    GpeopleNoResponse, GpeopleSendError, gpeople_request, gpeople_send, resource_url,
};

/// I/O-free coroutine deleting a contact by full resource name
/// (`people.deleteContact`).
///
/// `resource_name` must be non-empty and identify an existing contact.
///
/// A 404 after a lost connection may come from the caller's own delete:
/// io-http's layer resends a DELETE once on a new connection when a
/// reused one fails before any byte of the response, and a first attempt
/// that landed removed the contact the second names. Read the contact
/// again before taking it for a concurrent change.
pub async fn gpeople_contact_delete<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    resource_name: &str,
) -> Result<GpeopleNoResponse, GpeopleSendError> {
    debug!("prepare people contact for deletion");
    trace!("resource_name: {resource_name:?}");

    if resource_name.trim().is_empty() {
        let err = GpeopleSendError::InvalidRequest("Person resource name cannot be empty".into());
        return Err(err);
    }

    let url = resource_url("people", resource_name, ":deleteContact")?;
    let request = gpeople_request(http_auth, "DELETE", url)?;
    let out = gpeople_send(io, request).await?;

    debug!("people contact deleted");
    trace!("out: {out:?}");

    Ok(out)
}
