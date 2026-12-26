//! # Delete a People contact's photo (`people.deleteContactPhoto`)
//!
//! <https://developers.google.com/people/api/rest/v1/people/deleteContactPhoto>

use io_free::{io::Io, vocab::Yields};
use io_http::{coroutine::HttpSend, rfc3986::query::http_query_field_serialize};
use log::{debug, trace};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};

use crate::v1::{
    rest::people::{GpeoplePerson, GpeoplePersonField, GpeopleReadSourceType},
    send::{GpeopleSendError, gpeople_request, gpeople_send, resource_url, to_field_mask},
};

/// People REST contact photo deletion response (the person after the
/// mutation, when a person fields mask was given).
#[derive(Debug, Clone, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpeopleContactPhotoDeleteResponse {
    /// The person after photo removal, populated when `person_fields` was
    /// given.
    #[serde(default)]
    pub person: Option<GpeoplePerson>,
}

/// I/O-free coroutine deleting the photo of a contact, by full resource
/// name (`people.deleteContactPhoto`).
///
/// `person_fields` is optional; when non-empty the response includes the
/// updated person with the specified fields populated.
pub async fn gpeople_contact_photo_delete<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    resource_name: &str,
    person_fields: &[GpeoplePersonField],
    sources: &[GpeopleReadSourceType],
) -> Result<GpeopleContactPhotoDeleteResponse, GpeopleSendError> {
    debug!("prepare people contact photo for deletion");
    trace!("resource_name: {resource_name:?}");
    trace!("person_fields: {person_fields:?}");
    trace!("sources: {sources:?}");

    if resource_name.trim().is_empty() {
        let err = GpeopleSendError::InvalidRequest("Person resource name cannot be empty".into());
        return Err(err);
    }

    let mut url = resource_url("people", resource_name, ":deleteContactPhoto")?;

    {
        let mut pairs = url.query_pairs_mut();
        if !person_fields.is_empty() {
            pairs.append_pair("personFields", &to_field_mask(person_fields)?);
        }
        pairs.extend_pairs(http_query_field_serialize("sources", sources)?);
    }

    let request = gpeople_request(http_auth, "DELETE", url)?;
    let out = gpeople_send(io, request).await?;

    debug!("people contact photo deleted");
    trace!("out: {out:?}");

    Ok(out)
}
