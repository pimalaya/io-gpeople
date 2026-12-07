//! # Get a People person (`people.get`)
//!
//! <https://developers.google.com/people/api/rest/v1/people/get>

use io_free::{io::Io, vocab::Yields};
use io_http::{coroutine::HttpSend, rfc3986::query::http_query_field_serialize};
use log::{debug, trace};
use secrecy::SecretString;

use crate::v1::{
    rest::people::{GpeoplePerson, GpeoplePersonField, GpeopleReadSourceType},
    send::{GpeopleSendError, gpeople_request, gpeople_send, resource_url, to_field_mask},
};

/// I/O-free coroutine getting a person by full resource name
/// (`people.get`).
///
/// `resource_name` (e.g. `people/me`) and `person_fields` must both be
/// non-empty.
pub async fn gpeople_person_get<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    resource_name: &str,
    person_fields: &[GpeoplePersonField],
    sources: &[GpeopleReadSourceType],
) -> Result<GpeoplePerson, GpeopleSendError> {
    debug!("prepare people person retrieval");
    trace!("resource_name: {resource_name:?}");
    trace!("person_fields: {person_fields:?}");
    trace!("sources: {sources:?}");

    if resource_name.trim().is_empty() {
        let err = GpeopleSendError::InvalidRequest("Person resource name cannot be empty".into());
        return Err(err);
    }

    if person_fields.is_empty() {
        let err = GpeopleSendError::InvalidRequest("Person fields cannot be empty".into());
        return Err(err);
    }

    let mut url = resource_url("people", resource_name, "")?;

    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("personFields", &to_field_mask(person_fields)?);
        pairs.extend_pairs(http_query_field_serialize("sources", sources)?);
    }

    let request = gpeople_request(http_auth, "GET", url)?;
    let out = gpeople_send(io, request).await?;

    debug!("people person retrieved");
    trace!("out: {out:?}");

    Ok(out)
}
