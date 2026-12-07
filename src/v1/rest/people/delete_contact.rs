//! # Delete a People contact (`people.deleteContact`)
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
/// A DELETE lost with a reused connection fails with the network error
/// that lost it, written once: io-http's layer never sends a write again,
/// since its first attempt may have landed. Read the contact again before
/// deleting it again: a landed deletion removed the contact a second one
/// names, which fails with a 404.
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
