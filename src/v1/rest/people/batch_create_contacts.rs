//! Create a batch of People contacts (`people.batchCreateContacts`).
//!
//! <https://developers.google.com/people/api/rest/v1/people/batchCreateContacts>

use alloc::{string::String, vec::Vec};

use io_free::{io::Io, vocab::Yields};
use io_http::coroutine::HttpSend;
use log::{debug, trace};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::v1::{
    query::to_field_mask,
    rest::people::{
        GpeoplePerson, GpeoplePersonField, GpeoplePersonResponse, GpeopleReadSourceType,
    },
    send::{GPEOPLE_API_BASE, GpeopleSendError, gpeople_request_json, gpeople_send},
};

/// People REST contacts batch creation response.
#[derive(Debug, Clone, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpeopleContactBatchCreateResponse {
    /// Person responses for each newly created contact, in request order.
    #[serde(default)]
    pub created_people: Vec<GpeoplePersonResponse>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request<'a> {
    contacts: Vec<Contact<'a>>,
    read_mask: String,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    sources: &'a [GpeopleReadSourceType],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Contact<'a> {
    contact_person: &'a GpeoplePerson,
}

/// I/O-free coroutine creating contacts, 200 at most
/// (`people.batchCreateContacts`).
///
/// `persons` and `read_mask` must be non-empty; `read_mask` controls
/// which fields are populated on the returned persons. The persons sent
/// are never logged; the persons the server returns are, at trace level.
pub async fn gpeople_contact_batch_create<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    persons: &[GpeoplePerson],
    read_mask: &[GpeoplePersonField],
    sources: &[GpeopleReadSourceType],
) -> Result<GpeopleContactBatchCreateResponse, GpeopleSendError> {
    debug!("prepare people contacts batch creation");
    trace!("persons: {}", persons.len());
    trace!("read_mask: {read_mask:?}");
    trace!("sources: {sources:?}");

    if persons.is_empty() {
        let err = GpeopleSendError::InvalidRequest("Contacts cannot be empty".into());
        return Err(err);
    }

    if read_mask.is_empty() {
        let err = GpeopleSendError::InvalidRequest("Read mask cannot be empty".into());
        return Err(err);
    }

    let url = Url::parse(GPEOPLE_API_BASE)?.join("./people:batchCreateContacts")?;

    let body = Request {
        contacts: persons
            .iter()
            .map(|contact_person| Contact { contact_person })
            .collect(),
        read_mask: to_field_mask(read_mask),
        sources,
    };

    let request = gpeople_request_json(http_auth, "POST", url, &body)?;
    let out = gpeople_send(io, request).await?;

    debug!("people contacts batch created");
    trace!("out: {out:?}");

    Ok(out)
}
