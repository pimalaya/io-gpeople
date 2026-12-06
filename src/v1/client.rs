//! # Google People client surfaces
//!
//! Two traits and one implementation of them. [`GpeopleClient`] and
//! [`GpeopleClientAsync`] carry the method surface (`client` feature, no
//! std): implement `run`, which pumps a coroutine over io-http's [`Http`]
//! vocabulary against a transport, and the accessor to the credential,
//! and inherit every method. [`GpeopleClientStd`] (`std` feature) is the
//! opinionated blocking implementation: io-http's [`HttpClientStd`], an
//! [`HttpLayer`] keeping one connection per origin over
//! pimalaya-stream's [`NetHost`].
//!
//! The crate picks no TLS provider: the application enables one on
//! pimalaya-stream (`rustls-ring`, `rustls-aws` or `native-tls`), and
//! feature unification hands it to the host. Without one, an `https`
//! request fails at its connection.
//!
//! # Example
//!
//! ```rust,no_run
//! # #[cfg(feature = "std")]
//! # fn main() {
//! use io_gpeople::v1::{
//!     client::{GpeopleClient, GpeopleClientStd},
//!     rest::people::GpeoplePersonField,
//! };
//! use secrecy::SecretString;
//!
//! let http_auth = SecretString::from("Bearer token");
//! let mut client = GpeopleClientStd::new(http_auth, Default::default());
//! let fields = [GpeoplePersonField::Names];
//! let page = client.connection_list(&fields, &Default::default()).unwrap();
//!
//! for person in &page.connections {
//!     println!("{}", person.resource_name);
//! }
//! # }
//! # #[cfg(not(feature = "std"))]
//! # fn main() {}
//! ```
//!
//! [`NetHost`]: pimalaya_stream::net::NetHost
//! [`HttpLayer`]: io_http::layer::HttpLayer
//! [`HttpClientStd`]: io_http::client::HttpClientStd
#[cfg(feature = "std")]
use core::time::Duration;
use core::{fmt, future::Future};

#[cfg(feature = "std")]
use alloc::vec::Vec;
use alloc::{boxed::Box, string::String};

use io_free::io::Io;
#[cfg(feature = "std")]
use io_http::client::{HTTP_READ_TIMEOUT, HttpClient, HttpClientError, HttpClientStd};
use io_http::{
    coroutine::{Http, HttpSendError, http_send_error},
    rfc9110::request::HttpRequest,
};
#[cfg(feature = "std")]
use pimalaya_stream::{net::NetHost, proxy::Proxy, tls::Tls};
use secrecy::SecretString;
use serde::de::DeserializeOwned;

use crate::v1::{
    rest::{
        contact_groups::{
            GpeopleContactGroup, GpeopleGroupField,
            batch_get::{GpeopleContactGroupBatchGetResponse, gpeople_contact_group_batch_get},
            create::gpeople_contact_group_create,
            delete::gpeople_contact_group_delete,
            get::gpeople_contact_group_get,
            list::{
                GpeopleContactGroupListParams, GpeopleContactGroupListResponse,
                gpeople_contact_group_list,
            },
            members::modify::{
                GpeopleContactGroupMemberModifyResponse, gpeople_contact_group_member_modify,
            },
            update::gpeople_contact_group_update,
        },
        other_contacts::{
            copy_other_contact_to_my_contacts_group::gpeople_other_contact_copy,
            list::{
                GpeopleOtherContactListParams, GpeopleOtherContactListResponse,
                gpeople_other_contact_list,
            },
            search::gpeople_other_contact_search,
        },
        people::{
            GpeopleDirectorySourceType, GpeoplePerson, GpeoplePersonField, GpeopleReadSourceType,
            GpeopleSearchResponse,
            batch_create_contacts::{
                GpeopleContactBatchCreateResponse, gpeople_contact_batch_create,
            },
            batch_delete_contacts::gpeople_contact_batch_delete,
            batch_update_contacts::{
                GpeopleContactBatchUpdateResponse, gpeople_contact_batch_update,
            },
            connections::list::{
                GpeopleConnectionListParams, GpeopleConnectionListResponse, gpeople_connection_list,
            },
            create_contact::gpeople_contact_create,
            delete_contact::gpeople_contact_delete,
            delete_contact_photo::{
                GpeopleContactPhotoDeleteResponse, gpeople_contact_photo_delete,
            },
            get::gpeople_person_get,
            get_batch_get::{GpeoplePersonBatchGetResponse, gpeople_person_batch_get},
            list_directory_people::{
                GpeopleDirectoryListParams, GpeopleDirectoryListResponse, gpeople_directory_list,
            },
            search_contacts::gpeople_contact_search,
            search_directory_people::{
                GpeopleDirectorySearchParams, GpeopleDirectorySearchResponse,
                gpeople_directory_search,
            },
            update_contact::gpeople_contact_update,
            update_contact_photo::{
                GpeopleContactPhotoUpdateResponse, gpeople_contact_photo_update,
            },
        },
    },
    send::{GpeopleNoResponse, GpeopleSendError, gpeople_send},
};

/// The vocabulary token every client method runs with.
pub const IO: Io<Http> = Io::new();

/// Errors returned by the client surfaces.
#[derive(Debug)]
pub enum GpeopleClientError {
    /// A People exchange failed.
    Send(GpeopleSendError),
    /// The implementor's own transport failed.
    ///
    /// [`GpeopleClientStd`] answers its network failures to the
    /// coroutine, so they come back in its error; this variant is for
    /// failures outside any coroutine, such as a JNI upcall or a
    /// runtime-specific socket error.
    Transport(Box<dyn core::error::Error + Send + Sync>),
}

impl fmt::Display for GpeopleClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Send(err) => fmt::Display::fmt(err, f),
            Self::Transport(err) => fmt::Display::fmt(err, f),
        }
    }
}

impl core::error::Error for GpeopleClientError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Send(err) => err.source(),
            Self::Transport(err) => err.source(),
        }
    }
}

impl From<GpeopleSendError> for GpeopleClientError {
    fn from(err: GpeopleSendError) -> Self {
        Self::Send(err)
    }
}

impl GpeopleClientError {
    /// The HTTP exchange failure this error comes from, if any, whatever
    /// the method: the connection could not be opened
    /// ([`HttpSendError::Connect`], no byte of the request written), was
    /// lost or interrupted once the exchange started
    /// ([`HttpSendError::Net`]), or the response could not be read
    /// ([`HttpSendError::Send`]).
    ///
    /// `None` for a failure of the People API's own: a status, a
    /// redirect, a response that does not parse, an argument refused; and
    /// `None` for a request refused before any byte of it was sent
    /// ([`HttpSendError::is_refused`]), which fails the same way when sent
    /// again.
    ///
    /// It walks the source chain with io-http's [`http_send_error`], so
    /// that a caller tells a network failure from a refusal without
    /// matching every method's error.
    pub fn http_send_error(&self) -> Option<&HttpSendError> {
        match self {
            Self::Transport(err) => http_send_error(err.as_ref()),
            err => http_send_error(err),
        }
    }
}

/// Emits the [`GpeopleClient`] and [`GpeopleClientAsync`] method surfaces
/// from a single list of delegations.
///
/// Both traits carry the same one-line bodies, differing only in whether
/// they hand back a value or a future. Writing them twice is how two
/// implementations of one thing drift apart, so the list is written once
/// and expanded twice.
///
/// The invocation opens with `|auth|`, the name its coroutine expressions
/// give the credential: each generated body clones it out of the client
/// first, so that the coroutine borrows nothing of the client `run` takes
/// mutably.
macro_rules! gpeople_client_methods {
    (
        |$a:ident|
        $(
            $(#[$meta:meta])*
            fn $name:ident($($arg:ident: $ty:ty),* $(,)?) -> $out:ty {
                $coroutine:expr
            }
        )*
    ) => {
        /// Blocking Google People method surface: implement [`run`] and the
        /// credential accessor, and inherit every method.
        ///
        /// [`GpeopleClientStd`] (`std` feature) implements it over
        /// io-http's `HttpClientStd`; a caller whose transport is its own
        /// (an application host, a platform HTTP stack, a JNI upcall
        /// bridge, an in-memory test double) implements the same two
        /// methods, answering [`HttpSend`], and gets the rest.
        ///
        /// [`run`] takes any future, as io-free pumps them: a coroutine of
        /// another vocabulary, or a future that is no coroutine at all,
        /// compiles and panics at its first resume. The methods below run
        /// over [`Http`].
        ///
        /// The host stamps the network profile: a method asks with the
        /// default [`NetProfile`], and a host serving several backends sets
        /// the profile of the one whose coroutine it runs on each request
        /// before answering it ([`HttpYield::set_profile`]).
        ///
        /// The coroutines read with no deadline of their own: [`run`]
        /// bounds each read, as [`GpeopleClientStd`] does with the
        /// `read_timeout` of its `HttpClientStd`, or a server gone silent
        /// blocks the run for ever.
        ///
        /// A host hands a 3xx response back unchanged and never follows it
        /// itself: every request carries the `Authorization` of
        /// [`Self::http_auth`], which following would send to an origin
        /// the coroutine never chose. A platform stack following redirects
        /// by default must have that turned off. No People method follows
        /// a redirect: a 3xx fails it with
        /// [`GpeopleSendError::UnexpectedRedirect`]. A coroutine for which
        /// a redirect belongs to the protocol would ask io-http's
        /// [`HttpRedirectDecide`] first, which the host answers to decide;
        /// none here does.
        ///
        /// A host may resend a safe request: io-http's layer, which
        /// [`GpeopleClientStd`] runs, sends a GET once more on a new
        /// connection when a reused one fails before any byte of the
        /// response. It never sends a write again: a PUT, a PATCH, a POST
        /// or a DELETE lost that way is written once and fails with the
        /// network error that lost it, which
        /// [`GpeopleClientError::http_send_error`] finds. Its first attempt
        /// may have landed, so read the resource again before sending it
        /// again: sent again, a landed [`contact_delete`] reads as a 404,
        /// a landed [`contact_group_update`] as an etag mismatch.
        ///
        /// The trait is not dyn-compatible, because [`run`] is generic.
        ///
        /// [`run`]: Self::run
        /// [`contact_delete`]: Self::contact_delete
        /// [`contact_group_update`]: Self::contact_group_update
        /// [`HttpSend`]: io_http::coroutine::HttpSend
        /// [`HttpRedirectDecide`]: io_http::coroutine::HttpRedirectDecide
        /// [`HttpYield::set_profile`]: io_http::coroutine::HttpYield::set_profile
        /// [`NetProfile`]: io_free::net::NetProfile
        pub trait GpeopleClient {
            /// Runs a coroutine over [`Http`] to completion, answering its
            /// requests against the transport.
            fn run<F, T, E>(&mut self, coroutine: F) -> Result<T, GpeopleClientError>
            where
                F: Future<Output = Result<T, E>>,
                GpeopleClientError: From<E>;

            /// The `Authorization` header value every request carries
            /// (`Bearer <token>`).
            fn http_auth(&self) -> &SecretString;

            /// Sends `request` as it is ([`gpeople_send`]) and parses the
            /// 2xx body into `T`: the passthrough, for a request the
            /// methods below do not cover. Build it with
            /// [`gpeople_request`](crate::v1::send::gpeople_request) and
            /// [`Self::http_auth`].
            fn raw<T: DeserializeOwned>(
                &mut self,
                request: HttpRequest,
            ) -> Result<T, GpeopleClientError> {
                self.run(gpeople_send(IO, request))
            }

            $(
                $(#[$meta])*
                fn $name(&mut self, $($arg: $ty),*) -> Result<$out, GpeopleClientError> {
                    let auth = self.http_auth().clone();
                    self.run(async move {
                        let $a = &auth;
                        $coroutine.await
                    })
                }
            )*
        }

        /// Async Google People method surface, the [`GpeopleClient`] twin
        /// for callers whose transport is a future.
        ///
        /// The coroutines know nothing of the runtime: [`run`] answers their
        /// requests with the transport's own futures between two resumes.
        /// The `Send` bounds keep every method spawnable: a plain `async fn`
        /// in a trait cannot promise that the future it returns is `Send`,
        /// so the return types are spelled out as `impl Future<..> + Send`,
        /// with `Send` as a supertrait so `&mut Self` carries through, as
        /// io-http's `HttpClientAsync`. [`GpeopleClient`] carries no such
        /// bound: a blocking call returns a value, and requiring `Send`
        /// there would exclude a client built on a thread-affine handle.
        ///
        /// What [`GpeopleClient`] says of the profile, of the read
        /// deadline, of redirects and of resends holds here: a host stamps
        /// the profile ([`HttpYield::set_profile`]), bounds each read,
        /// hands a 3xx response back unchanged, never following it, and
        /// may resend a GET once on a new connection, never a write, which
        /// fails with its network error, written once.
        ///
        /// [`run`]: Self::run
        /// [`HttpYield::set_profile`]: io_http::coroutine::HttpYield::set_profile
        pub trait GpeopleClientAsync: Send {
            /// Runs a coroutine over [`Http`] to completion, answering its
            /// requests against the transport.
            fn run<F, T, E>(
                &mut self,
                coroutine: F,
            ) -> impl Future<Output = Result<T, GpeopleClientError>> + Send
            where
                F: Future<Output = Result<T, E>> + Send,
                T: Send,
                E: Send,
                GpeopleClientError: From<E>;

            /// The `Authorization` header value every request carries
            /// (`Bearer <token>`).
            fn http_auth(&self) -> &SecretString;

            /// Sends `request` as it is ([`gpeople_send`]) and parses the
            /// 2xx body into `T`: the passthrough.
            fn raw<T: DeserializeOwned + Send>(
                &mut self,
                request: HttpRequest,
            ) -> impl Future<Output = Result<T, GpeopleClientError>> + Send {
                async move { self.run(gpeople_send(IO, request)).await }
            }

            $(
                $(#[$meta])*
                fn $name(
                    &mut self,
                    $($arg: $ty),*
                ) -> impl Future<Output = Result<$out, GpeopleClientError>> + Send {
                    let auth = self.http_auth().clone();

                    async move {
                        let coroutine = async move {
                            let $a = &auth;
                            $coroutine.await
                        };

                        self.run(coroutine).await
                    }
                }
            )*
        }
    };
}

gpeople_client_methods! {
    |auth|

    /// Gets a person by full resource name (`people.get`,
    /// [`gpeople_person_get`]).
    fn person_get(
        resource_name: &str,
        person_fields: &[GpeoplePersonField],
        sources: &[GpeopleReadSourceType],
    ) -> GpeoplePerson {
        gpeople_person_get(IO, auth, resource_name, person_fields, sources)
    }

    /// Gets persons by full resource names, 200 at most
    /// (`people.getBatchGet`, [`gpeople_person_batch_get`]).
    fn person_batch_get(
        resource_names: &[String],
        person_fields: &[GpeoplePersonField],
        sources: &[GpeopleReadSourceType],
    ) -> GpeoplePersonBatchGetResponse {
        gpeople_person_batch_get(IO, auth, resource_names, person_fields, sources)
    }

    /// Lists a page of the contacts of the user
    /// (`people.connections.list`, [`gpeople_connection_list`]).
    fn connection_list(
        person_fields: &[GpeoplePersonField],
        params: &GpeopleConnectionListParams<'_>,
    ) -> GpeopleConnectionListResponse {
        gpeople_connection_list(IO, auth, person_fields, params)
    }

    /// Creates a contact (`people.createContact`,
    /// [`gpeople_contact_create`]).
    fn contact_create(
        person: &GpeoplePerson,
        person_fields: &[GpeoplePersonField],
        sources: &[GpeopleReadSourceType],
    ) -> GpeoplePerson {
        gpeople_contact_create(IO, auth, person, person_fields, sources)
    }

    /// Updates a contact, replacing the masked fields
    /// (`people.updateContact`, [`gpeople_contact_update`]).
    fn contact_update(
        person: &GpeoplePerson,
        update_person_fields: &[GpeoplePersonField],
        person_fields: &[GpeoplePersonField],
        sources: &[GpeopleReadSourceType],
    ) -> GpeoplePerson {
        gpeople_contact_update(IO, auth, person, update_person_fields, person_fields, sources)
    }

    /// Deletes a contact (`people.deleteContact`,
    /// [`gpeople_contact_delete`]).
    fn contact_delete(resource_name: &str) -> GpeopleNoResponse {
        gpeople_contact_delete(IO, auth, resource_name)
    }

    /// Creates contacts, 200 at most (`people.batchCreateContacts`,
    /// [`gpeople_contact_batch_create`]).
    fn contact_batch_create(
        persons: &[GpeoplePerson],
        read_mask: &[GpeoplePersonField],
        sources: &[GpeopleReadSourceType],
    ) -> GpeopleContactBatchCreateResponse {
        gpeople_contact_batch_create(IO, auth, persons, read_mask, sources)
    }

    /// Updates contacts, 200 at most (`people.batchUpdateContacts`,
    /// [`gpeople_contact_batch_update`]).
    fn contact_batch_update(
        persons: &[GpeoplePerson],
        update_mask: &[GpeoplePersonField],
        read_mask: &[GpeoplePersonField],
        sources: &[GpeopleReadSourceType],
    ) -> GpeopleContactBatchUpdateResponse {
        gpeople_contact_batch_update(IO, auth, persons, update_mask, read_mask, sources)
    }

    /// Deletes contacts, 500 at most (`people.batchDeleteContacts`,
    /// [`gpeople_contact_batch_delete`]).
    fn contact_batch_delete(resource_names: &[String]) -> GpeopleNoResponse {
        gpeople_contact_batch_delete(IO, auth, resource_names)
    }

    /// Searches the contacts by prefix query (`people.searchContacts`,
    /// [`gpeople_contact_search`]).
    fn contact_search(
        query: &str,
        read_mask: &[GpeoplePersonField],
        page_size: Option<u32>,
        sources: &[GpeopleReadSourceType],
    ) -> GpeopleSearchResponse {
        gpeople_contact_search(IO, auth, query, read_mask, page_size, sources)
    }

    /// Updates the photo of a contact from JPEG or PNG bytes
    /// (`people.updateContactPhoto`, [`gpeople_contact_photo_update`]).
    fn contact_photo_update(
        resource_name: &str,
        photo: &[u8],
        person_fields: &[GpeoplePersonField],
        sources: &[GpeopleReadSourceType],
    ) -> GpeopleContactPhotoUpdateResponse {
        gpeople_contact_photo_update(IO, auth, resource_name, photo, person_fields, sources)
    }

    /// Deletes the photo of a contact (`people.deleteContactPhoto`,
    /// [`gpeople_contact_photo_delete`]).
    fn contact_photo_delete(
        resource_name: &str,
        person_fields: &[GpeoplePersonField],
        sources: &[GpeopleReadSourceType],
    ) -> GpeopleContactPhotoDeleteResponse {
        gpeople_contact_photo_delete(IO, auth, resource_name, person_fields, sources)
    }

    /// Lists a page of the domain directory people
    /// (`people.listDirectoryPeople`, [`gpeople_directory_list`]).
    fn directory_list(
        read_mask: &[GpeoplePersonField],
        sources: &[GpeopleDirectorySourceType],
        params: &GpeopleDirectoryListParams<'_>,
    ) -> GpeopleDirectoryListResponse {
        gpeople_directory_list(IO, auth, read_mask, sources, params)
    }

    /// Searches the domain directory people by prefix query
    /// (`people.searchDirectoryPeople`, [`gpeople_directory_search`]).
    fn directory_search(
        query: &str,
        read_mask: &[GpeoplePersonField],
        sources: &[GpeopleDirectorySourceType],
        params: &GpeopleDirectorySearchParams<'_>,
    ) -> GpeopleDirectorySearchResponse {
        gpeople_directory_search(IO, auth, query, read_mask, sources, params)
    }

    /// Lists a page of the contact groups (`contactGroups.list`,
    /// [`gpeople_contact_group_list`]).
    fn contact_group_list(
        group_fields: &[GpeopleGroupField],
        params: &GpeopleContactGroupListParams<'_>,
    ) -> GpeopleContactGroupListResponse {
        gpeople_contact_group_list(IO, auth, group_fields, params)
    }

    /// Gets a contact group by full resource name (`contactGroups.get`,
    /// [`gpeople_contact_group_get`]).
    fn contact_group_get(
        resource_name: &str,
        max_members: Option<u32>,
        group_fields: &[GpeopleGroupField],
    ) -> GpeopleContactGroup {
        gpeople_contact_group_get(IO, auth, resource_name, max_members, group_fields)
    }

    /// Gets contact groups by full resource names, 200 at most
    /// (`contactGroups.batchGet`, [`gpeople_contact_group_batch_get`]).
    fn contact_group_batch_get(
        resource_names: &[String],
        max_members: Option<u32>,
        group_fields: &[GpeopleGroupField],
    ) -> GpeopleContactGroupBatchGetResponse {
        gpeople_contact_group_batch_get(IO, auth, resource_names, max_members, group_fields)
    }

    /// Creates a contact group (`contactGroups.create`,
    /// [`gpeople_contact_group_create`]).
    fn contact_group_create(
        group: &GpeopleContactGroup,
        read_group_fields: &[GpeopleGroupField],
    ) -> GpeopleContactGroup {
        gpeople_contact_group_create(IO, auth, group, read_group_fields)
    }

    /// Updates a contact group, replacing the masked fields
    /// (`contactGroups.update`, [`gpeople_contact_group_update`]).
    fn contact_group_update(
        group: &GpeopleContactGroup,
        update_group_fields: &[GpeopleGroupField],
        read_group_fields: &[GpeopleGroupField],
    ) -> GpeopleContactGroup {
        gpeople_contact_group_update(IO, auth, group, update_group_fields, read_group_fields)
    }

    /// Deletes a contact group, and its contacts too when
    /// `delete_contacts` (`contactGroups.delete`,
    /// [`gpeople_contact_group_delete`]).
    fn contact_group_delete(resource_name: &str, delete_contacts: bool) -> GpeopleNoResponse {
        gpeople_contact_group_delete(IO, auth, resource_name, delete_contacts)
    }

    /// Adds members to a contact group and removes others from it
    /// (`contactGroups.members.modify`,
    /// [`gpeople_contact_group_member_modify`]).
    fn contact_group_member_modify(
        resource_name: &str,
        resource_names_to_add: &[String],
        resource_names_to_remove: &[String],
    ) -> GpeopleContactGroupMemberModifyResponse {
        gpeople_contact_group_member_modify(
            IO,
            auth,
            resource_name,
            resource_names_to_add,
            resource_names_to_remove,
        )
    }

    /// Lists a page of the "Other contacts" (`otherContacts.list`,
    /// [`gpeople_other_contact_list`]).
    fn other_contact_list(
        read_mask: &[GpeoplePersonField],
        params: &GpeopleOtherContactListParams<'_>,
    ) -> GpeopleOtherContactListResponse {
        gpeople_other_contact_list(IO, auth, read_mask, params)
    }

    /// Searches the "Other contacts" by prefix query
    /// (`otherContacts.search`, [`gpeople_other_contact_search`]).
    fn other_contact_search(
        query: &str,
        read_mask: &[GpeoplePersonField],
        page_size: Option<u32>,
    ) -> GpeopleSearchResponse {
        gpeople_other_contact_search(IO, auth, query, read_mask, page_size)
    }

    /// Copies an "Other contact" into the "myContacts" group
    /// (`otherContacts.copyOtherContactToMyContactsGroup`,
    /// [`gpeople_other_contact_copy`]).
    fn other_contact_copy(
        resource_name: &str,
        copy_mask: &[GpeoplePersonField],
        read_mask: &[GpeoplePersonField],
        sources: &[GpeopleReadSourceType],
    ) -> GpeoplePerson {
        gpeople_other_contact_copy(IO, auth, resource_name, copy_mask, read_mask, sources)
    }
}

/// Optional settings for [`GpeopleClientStd`].
///
/// The default uses the TLS backend default, resolves the proxy from the
/// environment and waits io-http's [`HTTP_READ_TIMEOUT`], 60 s, for a
/// read.
#[cfg(feature = "std")]
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
#[derive(Clone, Debug)]
pub struct GpeopleClientStdOptions {
    /// How `https` connections are secured. A non-empty `tls.rustls.alpn`
    /// replaces the ALPN protocols offered; empty, the default, offers
    /// [`GpeopleClientStd::default_alpn`] (`http/1.1`).
    pub tls: Tls,
    /// How the connections reach the API: [`Proxy::System`] resolves it
    /// from the environment, [`Proxy::None`] connects directly.
    pub proxy: Proxy,
    /// How long a read waits for the server, `None` waiting for ever. It
    /// bounds the connect, the TLS handshake and each write too.
    pub read_timeout: Option<Duration>,
}

#[cfg(feature = "std")]
impl Default for GpeopleClientStdOptions {
    fn default() -> Self {
        Self {
            tls: Tls::default(),
            proxy: Proxy::default(),
            read_timeout: Some(HTTP_READ_TIMEOUT),
        }
    }
}

/// Std-blocking Google People client: io-http's [`HttpClientStd`],
/// keeping one connection per origin, plus the credential.
///
/// Nothing is sent until the first method runs: the connection opens as
/// the requests need it.
///
/// The layer resends a request of a safe method (GET) once on a new
/// connection when a reused one fails before any byte of the response. A
/// write lost that way is written once and fails with the network error
/// that lost it ([`GpeopleClientError::http_send_error`]): its first
/// attempt may have landed, so read the resource again before sending it
/// again, since a landed delete or group update would then fail with a
/// 404 or an etag mismatch.
#[cfg(feature = "std")]
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
pub struct GpeopleClientStd {
    http: HttpClientStd,
    /// The `Authorization` header value added to every request
    /// (`Bearer <token>`), to replace before the token expires.
    pub http_auth: SecretString,
}

#[cfg(feature = "std")]
impl GpeopleClient for GpeopleClientStd {
    fn run<F, T, E>(&mut self, coroutine: F) -> Result<T, GpeopleClientError>
    where
        F: Future<Output = Result<T, E>>,
        GpeopleClientError: From<E>,
    {
        let coroutine = async { Ok::<_, HttpClientError>(coroutine.await) };

        match self.http.run(coroutine) {
            Ok(output) => Ok(output?),
            Err(err) => Err(GpeopleClientError::Transport(Box::new(err))),
        }
    }

    fn http_auth(&self) -> &SecretString {
        &self.http_auth
    }
}

#[cfg(feature = "std")]
impl GpeopleClientStd {
    /// Builds a client sending `http_auth`, the whole `Authorization`
    /// header value (`Bearer <token>`), with every request, its
    /// connections opened with the TLS and the proxy of `opts` as the
    /// requests need them.
    pub fn new(http_auth: SecretString, opts: GpeopleClientStdOptions) -> Self {
        let GpeopleClientStdOptions {
            tls,
            proxy,
            read_timeout,
        } = opts;

        let alpn = tls.rustls.alpn.clone();
        let mut http = HttpClientStd::new(NetHost::new(tls, proxy));
        http.read_timeout = read_timeout;

        if !alpn.is_empty() {
            http.layer().alpn = alpn;
        }

        Self { http, http_auth }
    }

    /// Default ALPN list for People TLS handshakes: `["http/1.1"]`.
    pub fn default_alpn() -> Vec<String> {
        HttpClientStd::default_alpn()
    }

    /// The HTTP client answering the requests: its layer (ALPN, head
    /// limit, probe) and its read timeout are the People client's.
    pub fn http(&mut self) -> &mut HttpClientStd {
        &mut self.http
    }
}

#[cfg(feature = "std")]
impl fmt::Debug for GpeopleClientStd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GpeopleClientStd")
            .field("http_auth", &self.http_auth)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use core::{future::Future, mem};

    use alloc::{borrow::ToOwned, boxed::Box, string::String, vec, vec::Vec};

    use io_free::net::NetError;
    use io_http::{
        client::HttpClientError,
        coroutine::{HttpOutput, HttpSendError},
        rfc9112::send::Http11SendError,
    };
    use secrecy::SecretString;

    use crate::{
        script::*,
        v1::{
            client::{GpeopleClient, GpeopleClientAsync, GpeopleClientError},
            rest::people::GpeoplePersonField,
            send::{GpeopleSendError, gpeople_api_url, gpeople_request},
        },
    };

    const NAMES: &[GpeoplePersonField] = &[GpeoplePersonField::Names];

    /// A client answering each request with the next canned reply, and
    /// keeping the request lines it was asked.
    struct Scripted {
        replies: Vec<HttpOutput<'static>>,
        lines: Vec<String>,
        http_auth: SecretString,
    }

    impl Scripted {
        fn new(replies: Vec<HttpOutput<'static>>) -> Self {
            Self {
                replies,
                lines: Vec::new(),
                http_auth: SecretString::from("Bearer fake-token"),
            }
        }
    }

    impl GpeopleClient for Scripted {
        fn run<F, T, E>(&mut self, coroutine: F) -> Result<T, GpeopleClientError>
        where
            F: Future<Output = Result<T, E>>,
            GpeopleClientError: From<E>,
        {
            let run = script(coroutine, mem::take(&mut self.replies));

            for request in run.requests() {
                let wire = request.to_http_11_vec().unwrap();
                let wire = String::from_utf8(wire).unwrap();
                self.lines.extend(wire.lines().next().map(str::to_owned));
            }

            Ok(run.output?)
        }

        fn http_auth(&self) -> &SecretString {
            &self.http_auth
        }
    }

    /// A method runs its coroutine over the implementor, with the
    /// credential of the client.
    #[test]
    fn a_method_runs_over_the_implementor() {
        let mut client = Scripted::new(vec![ok(br#"{"resourceName":"people/c1"}"#)]);
        let person = client.person_get("people/c1", NAMES, &[]).unwrap();

        assert_eq!(person.resource_name, "people/c1");
        assert_eq!(
            client.lines,
            ["GET /v1/people/c1?personFields=names HTTP/1.1"]
        );
    }

    /// An argument refused before the request fails the method without
    /// asking the transport anything.
    #[test]
    fn a_refused_argument_asks_nothing() {
        let mut client = Scripted::new(Vec::new());
        let err = client.contact_delete("c1").unwrap_err();

        assert!(
            matches!(
                err,
                GpeopleClientError::Send(GpeopleSendError::InvalidRequest(_))
            ),
            "{err:?}"
        );
        assert!(client.lines.is_empty());
    }

    /// An async client whose transport is never reached.
    struct Detached {
        http_auth: SecretString,
    }

    impl GpeopleClientAsync for Detached {
        async fn run<F, T, E>(&mut self, coroutine: F) -> Result<T, GpeopleClientError>
        where
            F: Future<Output = Result<T, E>> + Send,
            T: Send,
            E: Send,
            GpeopleClientError: From<E>,
        {
            drop(coroutine);
            let err = GpeopleSendError::InvalidRequest("detached".into());
            Err(GpeopleClientError::Send(err))
        }

        fn http_auth(&self) -> &SecretString {
            &self.http_auth
        }
    }

    fn assert_send<T: Send>(_: T) {}

    /// The futures of the async twin move onto a spawned task.
    #[test]
    fn async_methods_are_send() {
        let mut client = Detached {
            http_auth: SecretString::from("Bearer fake-token"),
        };
        let person = Default::default();
        let names = vec![String::from("people/c1")];

        assert_send(client.connection_list(NAMES, &Default::default()));
        assert_send(client.contact_update(&person, NAMES, NAMES, &[]));
        assert_send(client.contact_photo_update("people/c1", &[1], NAMES, &[]));
        assert_send(client.contact_group_member_modify("contactGroups/a", &names, &[]));
        assert_send(client.directory_search("a", NAMES, &[], &Default::default()));
        assert_send(
            client.raw::<serde_json::Value>(
                gpeople_request(
                    &SecretString::from("Bearer t"),
                    "GET",
                    gpeople_api_url(&["people", "me"]).unwrap(),
                )
                .unwrap(),
            ),
        );
    }

    /// The same network failure reads the same whatever the method, and a
    /// failure of the People API's own reads as none.
    #[test]
    fn http_send_error_tells_the_network_from_a_refusal() {
        let connect = fail(HttpSendError::Connect(NetError::TimedOut));
        let mut client = Scripted::new(vec![connect]);
        let err = client
            .contact_group_list(&[], &Default::default())
            .unwrap_err();
        assert!(
            matches!(err.http_send_error(), Some(HttpSendError::Connect(_))),
            "{err:?}"
        );

        let lost = fail(HttpSendError::Net(NetError::Eof));
        let mut client = Scripted::new(vec![lost]);
        let err = client.contact_delete("people/c1").unwrap_err();
        assert!(
            matches!(err.http_send_error(), Some(HttpSendError::Net(_))),
            "{err:?}"
        );

        let cut = fail(HttpSendError::Send(Http11SendError::Eof));
        let mut client = Scripted::new(vec![cut]);
        let err = client
            .other_contact_search("jane", NAMES, None)
            .unwrap_err();
        assert!(
            matches!(err.http_send_error(), Some(HttpSendError::Send(_))),
            "{err:?}"
        );

        let refused = fail(HttpSendError::UrlMissingHost);
        let mut client = Scripted::new(vec![refused]);
        let err = client.person_get("people/me", NAMES, &[]).unwrap_err();
        assert!(err.http_send_error().is_none(), "{err:?}");

        let mut client = Scripted::new(vec![send(403, b"")]);
        let err = client
            .contact_group_get("contactGroups/a", None, &[])
            .unwrap_err();
        assert!(err.http_send_error().is_none(), "{err:?}");
        assert!(
            matches!(&err, GpeopleClientError::Send(err) if err.status() == Some(403)),
            "{err:?}"
        );

        let transport = HttpClientError::Send(HttpSendError::Net(NetError::Interrupted));
        let err = GpeopleClientError::Transport(Box::new(transport));
        assert!(matches!(
            err.http_send_error(),
            Some(HttpSendError::Net(NetError::Interrupted))
        ));
    }

    /// The passthrough sends the request as it is, its credential the one
    /// the caller put in it.
    #[test]
    fn raw_sends_the_request_as_it_is() {
        let mut client = Scripted::new(vec![ok(br#"{"resourceName":"people/me"}"#)]);
        let url = gpeople_api_url(&["people", "me"]).unwrap();
        let request = gpeople_request(client.http_auth(), "GET", url).unwrap();
        let me: serde_json::Value = client.raw(request).unwrap();

        assert_eq!(me, serde_json::json!({ "resourceName": "people/me" }));
        assert_eq!(client.lines, ["GET /v1/people/me HTTP/1.1"]);
    }

    /// The std client offers `http/1.1` through ALPN unless the options
    /// name protocols of their own, which replace it, and reads at 60 s
    /// by default.
    #[cfg(feature = "std")]
    #[test]
    fn std_client_offers_http11_unless_the_options_name_protocols() {
        use alloc::string::ToString;
        use core::time::Duration;

        use crate::v1::client::{GpeopleClientStd, GpeopleClientStdOptions};

        let auth = SecretString::from("Bearer t");
        let mut client = GpeopleClientStd::new(auth.clone(), Default::default());
        assert_eq!(client.http().layer().alpn, ["http/1.1"]);
        assert_eq!(client.http().read_timeout, Some(Duration::from_secs(60)));

        let mut opts = GpeopleClientStdOptions::default();
        opts.tls.rustls.alpn = vec!["h2".to_string()];
        opts.read_timeout = None;
        let mut client = GpeopleClientStd::new(auth, opts);
        assert_eq!(client.http().layer().alpn, ["h2"]);
        assert_eq!(client.http().read_timeout, None);
    }

    /// The std client's `Debug` never shows the credential.
    #[cfg(feature = "std")]
    #[test]
    fn std_client_keeps_the_token_out_of_its_debug_output() {
        use alloc::format;

        use crate::v1::client::GpeopleClientStd;

        let auth = SecretString::from("Bearer s3cr3t");
        let client = GpeopleClientStd::new(auth, Default::default());
        let debug = format!("{client:?}");

        assert!(!debug.contains("s3cr3t"), "{debug}");
    }

    /// Each message of an error's chain says its own level only: none
    /// repeats the message of a source below it, which a caller prints
    /// by walking `source()`.
    #[test]
    fn no_error_message_repeats_its_source() {
        use alloc::string::ToString;
        use core::error::Error;

        let json = || serde_json::from_str::<u8>("x").unwrap_err();
        let lost = || HttpSendError::Connect(NetError::Eof);
        let url = || url::Url::parse("no scheme").unwrap_err();

        let errors: Vec<Box<dyn Error>> = vec![
            Box::new(GpeopleSendError::Send(lost())),
            Box::new(GpeopleSendError::SerializeRequest(json())),
            Box::new(GpeopleSendError::ParseResponse(json())),
            Box::new(GpeopleSendError::ParseUrl(url())),
            Box::new(GpeopleClientError::from(GpeopleSendError::Send(lost()))),
            Box::new(GpeopleClientError::Transport(Box::new(
                HttpClientError::Send(lost()),
            ))),
        ];

        for err in errors {
            let top = err.to_string();
            let mut cur = err.source();

            while let Some(source) = cur {
                assert!(
                    !top.contains(&source.to_string()),
                    "{top:?} repeats {source}"
                );
                cur = source.source();
            }
        }
    }
}
