//! # Delete a batch of People contacts (`people.batchDeleteContacts`)
//!
//! <https://developers.google.com/people/api/rest/v1/people/batchDeleteContacts>

use alloc::string::String;

use io_free::{io::Io, vocab::Yields};
use io_http::coroutine::HttpSend;
use log::{debug, trace};
use secrecy::SecretString;
use serde::Serialize;
use url::Url;

use crate::v1::send::{
    GPEOPLE_API_BASE, GpeopleNoResponse, GpeopleSendError, gpeople_request_json, gpeople_send,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request<'a> {
    resource_names: &'a [String],
}

/// I/O-free coroutine deleting contacts by full resource names, 500 at
/// most (`people.batchDeleteContacts`).
///
/// `resource_names` must be non-empty; each entry must identify an
/// existing contact resource.
pub async fn gpeople_contact_batch_delete<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    resource_names: &[String],
) -> Result<GpeopleNoResponse, GpeopleSendError> {
    debug!("prepare people contacts batch deletion");
    trace!("resource_names: {resource_names:?}");

    if resource_names.is_empty() {
        let err = GpeopleSendError::InvalidRequest("Resource names cannot be empty".into());
        return Err(err);
    }

    let url = Url::parse(GPEOPLE_API_BASE)?.join("./people:batchDeleteContacts")?;
    let body = Request { resource_names };
    let request = gpeople_request_json(http_auth, "POST", url, &body)?;
    let out = gpeople_send(io, request).await?;

    debug!("people contacts batch deleted");
    trace!("out: {out:?}");

    Ok(out)
}
