//! Update a batch of People contacts (`people.batchUpdateContacts`).
//!
//! Each person must carry its server-assigned resource name and the etag
//! from the latest read.
//!
//! <https://developers.google.com/people/api/rest/v1/people/batchUpdateContacts>

use alloc::{collections::BTreeMap, string::String, vec::Vec};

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

/// People REST contacts batch update response, keyed by resource name.
#[derive(Debug, Clone, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpeopleContactBatchUpdateResponse {
    /// Updated persons keyed by their resource name.
    #[serde(default)]
    pub update_result: BTreeMap<String, GpeoplePersonResponse>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request<'a> {
    contacts: BTreeMap<&'a str, &'a GpeoplePerson>,
    update_mask: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    read_mask: String,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    sources: &'a [GpeopleReadSourceType],
}

/// I/O-free coroutine updating contacts, 200 at most, keyed by each
/// person's resource name (`people.batchUpdateContacts`).
///
/// Each person must have a non-empty `resource_name` and a valid etag.
/// `update_mask` must be non-empty; `read_mask` controls the response.
/// The persons sent are never logged, their resource names are; the
/// persons the server returns are, at trace level.
pub async fn gpeople_contact_batch_update<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    persons: &[GpeoplePerson],
    update_mask: &[GpeoplePersonField],
    read_mask: &[GpeoplePersonField],
    sources: &[GpeopleReadSourceType],
) -> Result<GpeopleContactBatchUpdateResponse, GpeopleSendError> {
    debug!("prepare people contacts batch update");
    trace!(
        "resource_names: {:?}",
        persons
            .iter()
            .map(|person| person.resource_name.as_str())
            .collect::<Vec<_>>()
    );
    trace!("update_mask: {update_mask:?}");
    trace!("read_mask: {read_mask:?}");
    trace!("sources: {sources:?}");

    if persons.is_empty() {
        let err = GpeopleSendError::InvalidRequest("Contacts cannot be empty".into());
        return Err(err);
    }

    if persons
        .iter()
        .any(|person| person.resource_name.trim().is_empty())
    {
        let err = GpeopleSendError::InvalidRequest("Person resource name cannot be empty".into());
        return Err(err);
    }

    if update_mask.is_empty() {
        let err = GpeopleSendError::InvalidRequest("Update mask cannot be empty".into());
        return Err(err);
    }

    let url = Url::parse(GPEOPLE_API_BASE)?.join("./people:batchUpdateContacts")?;

    let body = Request {
        contacts: persons
            .iter()
            .map(|person| (person.resource_name.as_str(), person))
            .collect(),
        update_mask: to_field_mask(update_mask),
        read_mask: to_field_mask(read_mask),
        sources,
    };

    let request = gpeople_request_json(http_auth, "POST", url, &body)?;
    let out = gpeople_send(io, request).await?;

    debug!("people contacts batch updated");
    trace!("out: {out:?}");

    Ok(out)
}
