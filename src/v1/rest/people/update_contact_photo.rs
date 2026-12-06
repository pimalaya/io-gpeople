//! Update a People contact's photo (`people.updateContactPhoto`).
//!
//! Takes the raw photo bytes (JPEG or PNG) and base64-encodes them into
//! the request.
//!
//! <https://developers.google.com/people/api/rest/v1/people/updateContactPhoto>

use alloc::{string::String, vec::Vec};

use base64_codec::codec::Base64Codec;
use io_free::{io::Io, vocab::Yields};
use io_http::coroutine::HttpSend;
use log::{debug, trace};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};

use crate::v1::{
    query::to_field_mask,
    rest::people::{GpeoplePerson, GpeoplePersonField, GpeopleReadSourceType},
    send::{GpeopleSendError, gpeople_request_json, gpeople_send, resource_url},
};

/// People REST contact photo update response.
#[derive(Debug, Clone, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpeopleContactPhotoUpdateResponse {
    /// The updated person, populated when a `person_fields` mask was given.
    #[serde(default)]
    pub person: Option<GpeoplePerson>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request<'a> {
    photo_bytes: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    person_fields: String,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    sources: &'a [GpeopleReadSourceType],
}

/// I/O-free coroutine updating the photo of a contact from raw JPEG or
/// PNG bytes (`people.updateContactPhoto`).
///
/// `photo` must be non-empty JPEG or PNG bytes; they are base64-encoded
/// into the request body, never logged. `person_fields` controls the
/// returned person, which is logged at trace level.
pub async fn gpeople_contact_photo_update<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    resource_name: &str,
    photo: &[u8],
    person_fields: &[GpeoplePersonField],
    sources: &[GpeopleReadSourceType],
) -> Result<GpeopleContactPhotoUpdateResponse, GpeopleSendError> {
    debug!("prepare people contact photo for update");
    trace!("resource_name: {resource_name:?}");
    trace!("person_fields: {person_fields:?}");
    trace!("sources: {sources:?}");

    if resource_name.trim().is_empty() {
        let err = GpeopleSendError::InvalidRequest("Person resource name cannot be empty".into());
        return Err(err);
    }

    if photo.is_empty() {
        let err = GpeopleSendError::InvalidRequest("Photo bytes cannot be empty".into());
        return Err(err);
    }

    let url = resource_url("people", resource_name, ":updateContactPhoto")?;

    let body = Request {
        photo_bytes: encode_photo(photo),
        person_fields: to_field_mask(person_fields),
        sources,
    };

    let request = gpeople_request_json(http_auth, "PATCH", url, &body)?;
    let out = gpeople_send(io, request).await?;

    debug!("people contact photo updated");
    trace!("out: {out:?}");

    Ok(out)
}

/// Encodes photo bytes into the padded standard base64 of `photoBytes`, on
/// the CPU token the application installed.
///
/// The base64 alphabet is ASCII, so the conversion to a string never
/// falls back.
fn encode_photo(photo: &[u8]) -> String {
    let mut encoded = Vec::new();
    Base64Codec::default().encode_vec(photo, &mut encoded);

    String::from_utf8(encoded).unwrap_or_default()
}
