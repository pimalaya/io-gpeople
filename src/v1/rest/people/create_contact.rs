//! # Create a People contact (`people.createContact`)
//!
//! <https://developers.google.com/people/api/rest/v1/people/createContact>

use io_free::{io::Io, vocab::Yields};
use io_http::{coroutine::HttpSend, rfc3986::query::http_query_field_serialize};
use log::{debug, trace};
use secrecy::SecretString;
use url::Url;

use crate::v1::{
    rest::people::{GpeoplePerson, GpeoplePersonField, GpeopleReadSourceType},
    send::{GPEOPLE_API_BASE, GpeopleSendError, gpeople_request_json, gpeople_send, to_field_mask},
};

/// I/O-free coroutine creating a contact from a whole person resource
/// (`people.createContact`).
///
/// `person_fields` is optional; when non-empty it controls which fields
/// are populated on the returned person after creation. The person sent
/// is never logged; the person the server returns is, at trace level.
pub async fn gpeople_contact_create<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    person: &GpeoplePerson,
    person_fields: &[GpeoplePersonField],
    sources: &[GpeopleReadSourceType],
) -> Result<GpeoplePerson, GpeopleSendError> {
    debug!("prepare people contact for creation");
    trace!("person_fields: {person_fields:?}");
    trace!("sources: {sources:?}");

    let mut url = Url::parse(GPEOPLE_API_BASE)?.join("./people:createContact")?;

    {
        let mut pairs = url.query_pairs_mut();
        if !person_fields.is_empty() {
            pairs.append_pair("personFields", &to_field_mask(person_fields)?);
        }
        pairs.extend_pairs(http_query_field_serialize("sources", sources)?);
    }

    let request = gpeople_request_json(http_auth, "POST", url, person)?;
    let out = gpeople_send(io, request).await?;

    debug!("people contact created");
    trace!("out: {out:?}");

    Ok(out)
}
