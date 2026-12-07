//! # Get a batch of People persons (`people.getBatchGet`)
//!
//! <https://developers.google.com/people/api/rest/v1/people/getBatchGet>

use alloc::{string::String, vec::Vec};

use io_free::{io::Io, vocab::Yields};
use io_http::{coroutine::HttpSend, rfc3986::query::http_query_field_serialize};
use log::{debug, trace};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::v1::{
    rest::people::{GpeoplePersonField, GpeoplePersonResponse, GpeopleReadSourceType},
    send::{GPEOPLE_API_BASE, GpeopleSendError, gpeople_request, gpeople_send, to_field_mask},
};

/// People REST persons batch retrieval response (one entry per requested
/// resource name).
#[derive(Debug, Clone, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpeoplePersonBatchGetResponse {
    /// One entry per requested resource name, in request order.
    #[serde(default)]
    pub responses: Vec<GpeoplePersonResponse>,
}

/// I/O-free coroutine getting persons by full resource names, 200 at
/// most (`people.getBatchGet`).
///
/// Both `resource_names` and `person_fields` must be non-empty.
pub async fn gpeople_person_batch_get<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    resource_names: &[String],
    person_fields: &[GpeoplePersonField],
    sources: &[GpeopleReadSourceType],
) -> Result<GpeoplePersonBatchGetResponse, GpeopleSendError> {
    debug!("prepare people persons batch retrieval");
    trace!("resource_names: {resource_names:?}");
    trace!("person_fields: {person_fields:?}");
    trace!("sources: {sources:?}");

    if resource_names.is_empty() {
        let err = GpeopleSendError::InvalidRequest("Resource names cannot be empty".into());
        return Err(err);
    }

    if person_fields.is_empty() {
        let err = GpeopleSendError::InvalidRequest("Person fields cannot be empty".into());
        return Err(err);
    }

    let mut url = Url::parse(GPEOPLE_API_BASE)?.join("./people:batchGet")?;

    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("personFields", &to_field_mask(person_fields)?);
        for resource_name in resource_names {
            pairs.append_pair("resourceNames", resource_name);
        }
        pairs.extend_pairs(http_query_field_serialize("sources", sources)?);
    }

    let request = gpeople_request(http_auth, "GET", url)?;
    let out = gpeople_send(io, request).await?;

    debug!("people persons batch retrieved");
    trace!("out: {out:?}");

    Ok(out)
}
