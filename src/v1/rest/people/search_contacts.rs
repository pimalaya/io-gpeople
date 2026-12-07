//! # Search the People contacts (`people.searchContacts`)
//!
//! Matches prefix phrases of the fields on a contact. Recently mutated
//! data may not appear until the server-side cache is refreshed; see the
//! reference for the warmup request advice.
//!
//! <https://developers.google.com/people/api/rest/v1/people/searchContacts>

use alloc::string::ToString;

use io_free::{io::Io, vocab::Yields};
use io_http::{coroutine::HttpSend, rfc3986::query::http_query_field_serialize};
use log::{debug, trace};
use secrecy::SecretString;
use url::Url;

use crate::v1::{
    rest::people::{GpeoplePersonField, GpeopleReadSourceType, GpeopleSearchResponse},
    send::{GPEOPLE_API_BASE, GpeopleSendError, gpeople_request, gpeople_send, to_field_mask},
};

/// I/O-free coroutine searching the contacts by plain-text prefix query
/// (`people.searchContacts`).
///
/// `read_mask` must be non-empty. `query` is matched as a prefix phrase
/// against contact fields; results may lag recent mutations.
pub async fn gpeople_contact_search<V: Yields<HttpSend>>(
    io: Io<V>,
    http_auth: &SecretString,
    query: &str,
    read_mask: &[GpeoplePersonField],
    page_size: Option<u32>,
    sources: &[GpeopleReadSourceType],
) -> Result<GpeopleSearchResponse, GpeopleSendError> {
    debug!("prepare people contacts search");
    trace!("query: {query:?}");
    trace!("read_mask: {read_mask:?}");
    trace!("page_size: {page_size:?}");
    trace!("sources: {sources:?}");

    if read_mask.is_empty() {
        let err = GpeopleSendError::InvalidRequest("Read mask cannot be empty".into());
        return Err(err);
    }

    let mut url = Url::parse(GPEOPLE_API_BASE)?.join("./people:searchContacts")?;

    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("query", query);
        pairs.append_pair("readMask", &to_field_mask(read_mask)?);
        if let Some(page_size) = page_size {
            pairs.append_pair("pageSize", &page_size.to_string());
        }
        pairs.extend_pairs(http_query_field_serialize("sources", sources)?);
    }

    let request = gpeople_request(http_auth, "GET", url)?;
    let out = gpeople_send(io, request).await?;

    debug!("people contacts searched");
    trace!("out: {out:?}");

    Ok(out)
}
