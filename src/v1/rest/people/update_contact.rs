//! # Update a People contact (`people.updateContact`)
//!
//! The person must carry its server-assigned resource name and an etag;
//! every field named in the update mask is fully replaced.
//!
//! The etag must come from a `people.get` or a prior create/update
//! response: a `connections.list` etag is rejected with `HTTP 400`, so the
//! first edit after a pull needs the etag re-read. See cairn/spec/etags.md.
//!
//! <https://developers.google.com/people/api/rest/v1/people/updateContact>

use io_free::{io::Io, vocab::Yields};
use io_http::{coroutine::HttpSend, rfc3986::query::http_query_field_serialize};
use log::{debug, trace};
use secrecy::SecretString;

use crate::v1::{
    rest::people::{GpeoplePerson, GpeoplePersonField, GpeopleReadSourceType},
    send::{GpeopleSendError, gpeople_request_json, gpeople_send, resource_url, to_field_mask},
};

/// I/O-free coroutine updating a contact, replacing the masked fields
/// (`people.updateContact`).
///
/// `person` must carry a non-empty `resource_name` and a valid etag from
/// a `people.get` response. `update_person_fields` must be non-empty and
/// lists the fields to fully replace; `person_fields` controls the
/// response. The person sent is never logged; the person the server
/// returns is, at trace level.
pub async fn gpeople_contact_update<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    person: &GpeoplePerson,
    update_person_fields: &[GpeoplePersonField],
    person_fields: &[GpeoplePersonField],
    sources: &[GpeopleReadSourceType],
) -> Result<GpeoplePerson, GpeopleSendError> {
    debug!("prepare people contact for update");
    trace!("resource_name: {:?}", person.resource_name);
    trace!("update_person_fields: {update_person_fields:?}");
    trace!("person_fields: {person_fields:?}");
    trace!("sources: {sources:?}");

    if person.resource_name.trim().is_empty() {
        let err = GpeopleSendError::InvalidRequest("Person resource name cannot be empty".into());
        return Err(err);
    }

    if update_person_fields.is_empty() {
        let err = GpeopleSendError::InvalidRequest("Update person fields cannot be empty".into());
        return Err(err);
    }

    let mut url = resource_url("people", &person.resource_name, ":updateContact")?;

    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("updatePersonFields", &to_field_mask(update_person_fields)?);
        if !person_fields.is_empty() {
            pairs.append_pair("personFields", &to_field_mask(person_fields)?);
        }
        pairs.extend_pairs(http_query_field_serialize("sources", sources)?);
    }

    let request = gpeople_request_json(http_auth, "PATCH", url, person)?;
    let out = gpeople_send(io, request).await?;

    debug!("people contact updated");
    trace!("out: {out:?}");

    Ok(out)
}
