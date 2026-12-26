//! # PIM
//!
//! Google People as a backend of io-pim's contract: [`GpeoplePimConfig`]
//! lists, creates, renames and deletes the contact groups of an account as
//! its address books, and lists, reads, adds, updates and deletes the
//! contacts of one as its cards, on the [`GpeopleSession`] its caller
//! lends: the credential and the HTTP connections.
//!
//! The myContacts system group, the one every contact belongs to, is the
//! default address book, named Contacts; the groups the user made follow.
//! A contact sits in several groups at once, so one card shows under each
//! of them: a read, an update and a deletion act on it only through a
//! group holding it, and a deletion deletes the contact, not its
//! membership.
//!
//! A card is the vCard projection of a person (the `vcard` module). What
//! People has no field for is stashed beside the person; a property too
//! long for the stash is noted [`PimNote::TooLong`], one the stash refuses
//! to drop [`PimNote::Kept`].
//!
//! The binding opens the session on the token given in clear, no request
//! sent, and closes it by closing its connections (`PimSessionOpen`); the
//! HTTP layer reconnecting itself, the session is never lost. The caller
//! may also run any command of [`GpeopleRun`](crate::v1::client::GpeopleRun)
//! on it.
//!
//! It searches no card: a caller lists them and matches them itself.

use core::result;

use alloc::{
    format,
    string::{String, ToString},
    vec::Vec,
};

use io_free::{buffer::Handle, io::Io};
use io_http::coroutine::Http;
use io_net::{NetIo, connect::NetProfile};
use io_pim::{
    capability::{
        PimCapabilities, PimCapability as C,
        PimSupport::{self, Full, None as Not, Partial},
    },
    collection::{
        PimCollection, PimCollectionCreateParams, PimCollectionCreated, PimCollectionDeleteParams,
        PimCollectionDeleted, PimCollectionListParams, PimCollectionUpdateParams,
        PimCollectionUpdated, PimCollections, PimItem, PimItemAddParams, PimItemAdded,
        PimItemDeleteParams, PimItemDeleted, PimItemGetParams, PimItemListParams, PimItemRead,
        PimItemUpdateParams, PimItemUpdated, PimItems, PimNote,
    },
    contact::{
        PimAddressbookCreate, PimAddressbookDelete, PimAddressbookList, PimAddressbookUpdate,
        PimCardAdd, PimCardDelete, PimCardGet, PimCardList, PimCardSearch, PimCardUpdate,
    },
    error::{PimError, PimErrorCode, Result},
    session::{PimBackend, PimSession, PimSessionOpen},
};
use secrecy::{ExposeSecret, SecretString};

use crate::v1::{
    client::GpeopleSession,
    rest::{
        contact_groups::{
            GpeopleContactGroup, GpeopleContactGroupType,
            create::gpeople_contact_group_create,
            delete::gpeople_contact_group_delete,
            get::gpeople_contact_group_get,
            list::{GpeopleContactGroupListParams, gpeople_contact_group_list},
            members::modify::gpeople_contact_group_member_modify,
            update::gpeople_contact_group_update,
        },
        people::{
            GpeoplePerson, GpeoplePersonField,
            connections::list::{GpeopleConnectionListParams, gpeople_connection_list},
            create_contact::gpeople_contact_create,
            delete_contact::gpeople_contact_delete,
            get::gpeople_person_get,
            update_contact::gpeople_contact_update,
            vcard::{GPEOPLE_PERSON_VCARD_FIELDS, GpeoplePersonVcard, GpeoplePersonVcardError},
        },
    },
    send::{GpeopleApiError, GpeopleSendError},
};

/// The id of myContacts, the group every contact belongs to.
const MY_CONTACTS: &str = "myContacts";

/// The largest page `people.connections.list` serves.
const PAGE_SIZE: u32 = 1000;

/// The refusal of a property no contact group has.
const NAME_ALONE: &str = "Google contact groups support neither description nor color";

/// The Google People account: the protocols an `https` connection offers
/// through ALPN, the OAuth 2.0 token given in clear when the session
/// opens. It serves the capabilities on the session its caller lends.
#[derive(Clone, Debug)]
pub struct GpeoplePimConfig {
    /// The protocols an `https` connection offers through ALPN.
    pub alpn: Vec<String>,
    /// The network settings (TLS, proxy) every request connects with, as
    /// the application numbers them in its net module: the session opened
    /// carries it ([`GpeopleSession::profile`]).
    pub profile: NetProfile,
}

impl GpeoplePimConfig {
    /// The error of a command the caller ran itself on the session, coded
    /// and worded as those of the capabilities are.
    pub fn error(&self, err: GpeopleSendError) -> PimError {
        failed(err)
    }

    /// The code [`error`](Self::error) gives `err`, read without taking
    /// it: `backend` when the request names a person or a group that does
    /// not exist, only the caller knowing which it named.
    pub fn error_code(err: &GpeopleSendError) -> PimErrorCode {
        let code = err.api().and_then(refusal);
        code.unwrap_or(PimErrorCode::Backend)
    }
}

impl PimBackend for GpeoplePimConfig {
    type Session = GpeopleSession;
}

impl<V: NetIo> PimSessionOpen<V> for GpeoplePimConfig {
    /// Builds the session on `secret` as a bearer token, empty when none
    /// is given, no request sent: a token People refuses fails the first
    /// request, coded `secret`.
    async fn session_open(
        &self,
        _io: Io<V>,
        secret: Option<SecretString>,
    ) -> Result<GpeopleSession> {
        let secret = secret.unwrap_or_else(|| SecretString::from(""));
        let auth = format!("Bearer {}", secret.expose_secret());
        let mut session = GpeopleSession::new(SecretString::from(auth));
        session.layer.alpn = self.alpn.clone();
        session.profile = self.profile;
        Ok(session)
    }

    /// Nothing: the HTTP layer reconnects itself.
    async fn session_keep(&self, _io: Io<V>, _session: &mut GpeopleSession) -> Result<()> {
        Ok(())
    }

    /// Closes every connection of the HTTP layer.
    async fn session_close(&self, io: Io<V>, mut session: GpeopleSession) -> Result<()> {
        let closed = session.layer.close(io).await;
        closed.map_err(|err| PimError::caused(PimErrorCode::Session, &err))
    }
}

/// Google People.
impl PimCapabilities for GpeoplePimConfig {
    const CAPABILITIES: &'static [(C, PimSupport)] = &[
        (C::AddressbookList, Full),
        (C::AddressbookCreate, Full),
        (
            C::AddressbookCreateId,
            Not("the server mints the id of an address book"),
        ),
        (
            C::AddressbookUpdate,
            Partial("the Contacts system group cannot be renamed"),
        ),
        (
            C::AddressbookDelete,
            Partial("contacts stay in Contacts, which cannot be deleted"),
        ),
        (
            C::AddressbookUpdateDescription,
            Not("a Google contact group carries no description"),
        ),
        (
            C::AddressbookUpdateColor,
            Not("a Google contact group carries no colour"),
        ),
        (C::CardList, Full),
        (C::CardRead, Full),
        (C::CardAdd, Full),
        (C::CardUpdate, Full),
        (C::CardDelete, Full),
        (C::CardUpdateIfMatch, Full),
        (
            C::CardDeleteIfMatch,
            Not("Google People cannot gate a delete on an etag"),
        ),
    ];
}

impl<V: NetIo> PimAddressbookList<V> for GpeoplePimConfig {
    /// myContacts first, named Contacts and the default one, then the
    /// groups the user made, as People lists them; the other system groups
    /// are left out.
    async fn addressbook_list(
        &self,
        io: Io<V>,
        session: &mut GpeopleSession,
        _params: &PimCollectionListParams,
    ) -> Result<PimCollections> {
        let list = session.run(io, async |http, auth| groups(http, auth).await);
        let mut collections = Vec::new();

        for group in list.await.map_err(failed)? {
            match collection(group) {
                Some(book) if book.default => collections.insert(0, book),
                Some(book) => collections.push(book),
                None => continue,
            }
        }

        Ok(PimCollections { collections })
    }
}

impl<V: NetIo> PimAddressbookCreate<V> for GpeoplePimConfig {
    /// Creates a contact group; a name one holds already is a duplicate.
    /// An id, a description or a colour is refused before any request.
    async fn addressbook_create(
        &self,
        io: Io<V>,
        session: &mut GpeopleSession,
        params: &PimCollectionCreateParams<'_>,
    ) -> Result<PimCollectionCreated> {
        if params.id.is_some() {
            let text = "Google mints the id of a contact group, none can be given";
            return Err(PimError::new(PimErrorCode::Unsupported, text));
        }

        if params.description.is_some() || params.color.is_some() {
            return Err(PimError::new(PimErrorCode::Unsupported, NAME_ALONE));
        }

        let name = params.name;
        let group = GpeopleContactGroup {
            name: Some(name.to_string()),
            ..Default::default()
        };
        let create = session.run(io, async |http, auth| {
            gpeople_contact_group_create(http, auth, &group, &[]).await
        });

        let created = create.await.map_err(|err| create_error(name, err))?;

        Ok(PimCollectionCreated {
            id: group_id(&created.resource_name).to_string(),
            ..Default::default()
        })
    }
}

impl<V: NetIo> PimAddressbookUpdate<V> for GpeoplePimConfig {
    /// Renames a contact group, gated on the etag a read gives first;
    /// nothing is sent without a name. myContacts, a description and a
    /// colour are refused before any request.
    async fn addressbook_update(
        &self,
        io: Io<V>,
        session: &mut GpeopleSession,
        params: &PimCollectionUpdateParams<'_>,
    ) -> Result<PimCollectionUpdated> {
        let id = params.id;

        if params.description.is_some() || params.color.is_some() {
            return Err(PimError::new(PimErrorCode::Unsupported, NAME_ALONE));
        }

        if id == MY_CONTACTS {
            return Err(backend("The Contacts system group cannot be updated"));
        }

        let Some(name) = params.name else {
            return Ok(PimCollectionUpdated);
        };

        let update = session.run(io, async |http, auth| {
            let resource_name = format!("contactGroups/{id}");
            let current = gpeople_contact_group_get(http, auth, &resource_name, None, &[]).await;
            let group = GpeopleContactGroup {
                resource_name,
                etag: current.map_err(|err| group_error(id, err))?.etag,
                name: Some(name.to_string()),
                ..Default::default()
            };

            let updated = gpeople_contact_group_update(http, auth, &group, &[], &[]).await;
            updated.map_err(failed)
        });

        update.await?;
        Ok(PimCollectionUpdated)
    }
}

impl<V: NetIo> PimAddressbookDelete<V> for GpeoplePimConfig {
    /// Deletes a contact group alone, its contacts staying in myContacts,
    /// which is refused before any request.
    async fn addressbook_delete(
        &self,
        io: Io<V>,
        session: &mut GpeopleSession,
        params: &PimCollectionDeleteParams<'_>,
    ) -> Result<PimCollectionDeleted> {
        let id = params.id;

        if id == MY_CONTACTS {
            return Err(backend("The Contacts system group cannot be deleted"));
        }

        let resource_name = format!("contactGroups/{id}");
        let delete = session.run(io, async |http, auth| {
            gpeople_contact_group_delete(http, auth, &resource_name, false).await
        });

        delete.await.map_err(|err| group_error(id, err))?;
        Ok(PimCollectionDeleted)
    }
}

impl<V: NetIo> PimCardList<V> for GpeoplePimConfig {
    /// People pages the contacts of every group at once and takes no
    /// offset, so those of the group are counted as they come, until the
    /// page and one place after it are held. A page People refuses fails
    /// the listing.
    async fn card_list(
        &self,
        io: Io<V>,
        session: &mut GpeopleSession,
        params: &PimItemListParams<'_>,
    ) -> Result<PimItems> {
        let PimItemListParams {
            collection,
            skip,
            take,
        } = *params;
        let end = take.map(|take| skip.saturating_add(take));
        let list = session.run(io, async |http, auth| {
            group_resolve(http, auth, collection).await?;
            members(http, auth, collection, end).await.map_err(failed)
        });

        let persons = list.await?;
        let more = end.is_some_and(|end| persons.len() > end);
        let persons = persons.into_iter().skip(skip);
        let persons = persons.take(take.unwrap_or(usize::MAX));

        Ok(PimItems {
            items: persons.map(|person| item(collection, person)).collect(),
            more,
            ..Default::default()
        })
    }
}

impl<V: NetIo> PimCardGet<V> for GpeoplePimConfig {
    async fn card_get(
        &self,
        io: Io<V>,
        session: &mut GpeopleSession,
        params: &PimItemGetParams<'_>,
    ) -> Result<PimItemRead> {
        let PimItemGetParams { collection, id } = *params;
        let read = session.run(io, async |http, auth| {
            group_resolve(http, auth, collection).await?;
            member(http, auth, collection, id, GPEOPLE_PERSON_VCARD_FIELDS).await
        });

        Ok(PimItemRead {
            item: item(collection, read.await?),
            ..Default::default()
        })
    }
}

impl<V: NetIo> PimCardAdd<V> for GpeoplePimConfig {
    /// Creates the contact, which lands in myContacts, then adds it to the
    /// group when it is another one, read before: an unknown group creates
    /// nothing. A membership refused fails saying that the contact stays
    /// in myContacts, with the notes of its creation.
    async fn card_add(
        &self,
        io: Io<V>,
        session: &mut GpeopleSession,
        params: &PimItemAddParams<'_>,
    ) -> Result<PimItemAdded> {
        let PimItemAddParams {
            collection,
            contents,
        } = *params;
        let GpeoplePersonVcard { person, dropped } = project(vcard_text(contents)?)?;
        let add = session.run(io, async |http, auth| {
            group_resolve(http, auth, collection).await?;

            let fields = GPEOPLE_PERSON_VCARD_FIELDS;
            let created = gpeople_contact_create(http, auth, &person, fields, &[]).await;
            let created = created.map_err(failed)?;
            let id = created.id().to_string();
            let notes = Vec::from_iter(dropped.into_iter().map(PimNote::TooLong));

            if collection == MY_CONTACTS {
                let etag = etag(created.etag);
                return Ok(PimItemAdded { id, etag, notes });
            }

            match group_join(http, auth, collection, created.resource_name).await {
                Ok(()) => Ok(PimItemAdded {
                    id,
                    etag: None,
                    notes,
                }),
                Err(err) => {
                    let text = format!(
                        "Card `{id}` was created in Contacts but not added to addressbook \
                         `{collection}`: delete it, or add it to the group"
                    );
                    let code = err.code;
                    Err(err.wrap(code, text).noted(notes))
                }
            }
        });

        add.await
    }
}

impl<V: NetIo> PimCardUpdate<V> for GpeoplePimConfig {
    /// Writes the fields that differ from the contact read first, each
    /// keeping what a vCard cannot show, gated on the version given, else
    /// on the one read; nothing is written when none differs.
    async fn card_update(
        &self,
        io: Io<V>,
        session: &mut GpeopleSession,
        params: &PimItemUpdateParams<'_>,
    ) -> Result<PimItemUpdated> {
        let PimItemUpdateParams {
            collection,
            id,
            contents,
            if_match,
            ..
        } = *params;
        let vcard = vcard_text(contents)?;
        let update = session.run(io, async |http, auth| {
            group_resolve(http, auth, collection).await?;

            let GpeoplePersonVcard {
                mut person,
                dropped,
            } = project(vcard)?;
            let fields = GPEOPLE_PERSON_VCARD_FIELDS;
            let current = member(http, auth, collection, id, fields).await?;
            let base = project(&current.to_vcard())?.person;
            let kept = person.unremovable_properties(&base);
            let changed = person.changed_fields(&base);

            let version = match changed.is_empty() {
                true => current.etag,
                false => {
                    person.merge_unprojected(&current, &changed);
                    person.resource_name = format!("people/{id}");
                    person.etag = if_match.map_or(current.etag, ToString::to_string);

                    let update = gpeople_contact_update(http, auth, &person, &changed, fields, &[]);
                    update.await.map_err(failed)?.etag
                }
            };

            let kept = kept.into_iter().map(PimNote::Kept);
            let dropped = dropped.into_iter().map(PimNote::TooLong);

            Ok(PimItemUpdated {
                etag: etag(version),
                notes: kept.chain(dropped).collect(),
            })
        });

        update.await
    }
}

impl<V: NetIo> PimCardDelete<V> for GpeoplePimConfig {
    /// Deletes the contact, from every group holding it. Out of
    /// myContacts, its memberships are read first: one the group does not
    /// hold is not found, nothing deleted. People gates no deletion on a
    /// version, so one given is refused before any request.
    async fn card_delete(
        &self,
        io: Io<V>,
        session: &mut GpeopleSession,
        params: &PimItemDeleteParams<'_>,
    ) -> Result<PimItemDeleted> {
        let PimItemDeleteParams {
            collection,
            id,
            if_match,
        } = *params;

        if if_match.is_some() {
            let text = "Google People cannot gate a delete on an ETag";
            return Err(PimError::new(PimErrorCode::Unsupported, text));
        }

        let delete = session.run(io, async |http, auth| {
            group_resolve(http, auth, collection).await?;

            if collection != MY_CONTACTS {
                let fields = [GpeoplePersonField::Memberships];
                member(http, auth, collection, id, &fields).await?;
            }

            let deleted = gpeople_contact_delete(http, auth, &format!("people/{id}")).await;
            deleted.map_err(|err| card_error(collection, id, err))
        });

        delete.await?;
        Ok(PimItemDeleted::default())
    }
}

/// Unsupported: a caller matches the cards it lists.
impl<V> PimCardSearch<V> for GpeoplePimConfig {}

impl PimSession for GpeopleSession {
    /// The connections of the HTTP layer.
    fn handles(&self) -> Vec<Handle> {
        self.layer.handles()
    }
}

/// Every contact group, in the order People lists them.
async fn groups(
    http: Io<Http>,
    auth: &SecretString,
) -> result::Result<Vec<GpeopleContactGroup>, GpeopleSendError> {
    let mut groups = Vec::new();
    let mut page_token: Option<String> = None;

    loop {
        let params = GpeopleContactGroupListParams {
            page_token: page_token.as_deref(),
            ..Default::default()
        };
        let page = gpeople_contact_group_list(http, auth, &[], &params).await?;
        groups.extend(page.contact_groups);

        match page.next_page_token {
            Some(next) => page_token = Some(next),
            None => break Ok(groups),
        }
    }
}

/// The contacts of the group `id`, in the order People lists them, read
/// page by page until more than `end` are held, to the last one without
/// it.
async fn members(
    http: Io<Http>,
    auth: &SecretString,
    id: &str,
    end: Option<usize>,
) -> result::Result<Vec<GpeoplePerson>, GpeopleSendError> {
    let mut members = Vec::new();
    let mut page_token: Option<String> = None;

    loop {
        let params = GpeopleConnectionListParams {
            page_size: Some(PAGE_SIZE),
            page_token: page_token.as_deref(),
            ..Default::default()
        };
        let fields = GPEOPLE_PERSON_VCARD_FIELDS;
        let page = gpeople_connection_list(http, auth, fields, &params).await?;
        let persons = page.connections.into_iter();
        members.extend(persons.filter(|person| in_group(person, id)));

        match page.next_page_token {
            Some(next) if end.is_none_or(|end| members.len() <= end) => page_token = Some(next),
            _ => break Ok(members),
        }
    }
}

/// Fails not found unless People holds the contact group `id`, before
/// anything is read or written through it: a listing narrowed to an
/// unknown group reads as an empty one, and a contact is created before it
/// joins its group. myContacts is every account's and costs no request.
async fn group_resolve(http: Io<Http>, auth: &SecretString, id: &str) -> Result<()> {
    if id == MY_CONTACTS {
        return Ok(());
    }

    let resource_name = format!("contactGroups/{id}");
    let group = gpeople_contact_group_get(http, auth, &resource_name, None, &[]).await;
    group.map_err(|err| group_error(id, err))?;
    Ok(())
}

/// Adds the person `resource_name` to the contact group `id`.
async fn group_join(
    http: Io<Http>,
    auth: &SecretString,
    id: &str,
    resource_name: String,
) -> Result<()> {
    let (group, added) = (format!("contactGroups/{id}"), [resource_name]);
    let joined = gpeople_contact_group_member_modify(http, auth, &group, &added, &[]).await;
    let names = joined.map_err(failed)?.not_found_resource_names;

    match names.is_empty() {
        true => Ok(()),
        false => {
            let text = format!("Google group member add rejected: {names:?} not found");
            Err(backend(text))
        }
    }
}

/// The `fields` of the person `id`, not found unless the contact group
/// `addressbook` holds it, which myContacts does of every contact.
async fn member(
    http: Io<Http>,
    auth: &SecretString,
    addressbook: &str,
    id: &str,
    fields: &[GpeoplePersonField],
) -> Result<GpeoplePerson> {
    let person = gpeople_person_get(http, auth, &format!("people/{id}"), fields, &[]).await;
    let person = person.map_err(|err| card_error(addressbook, id, err))?;

    if addressbook != MY_CONTACTS && !in_group(&person, addressbook) {
        let cause = backend("Google person is not a member of the contact group");
        return Err(card_not_found(addressbook, id, cause));
    }

    Ok(person)
}

/// The address book a contact group is, none for a deleted group, one
/// naming no id, or a system group other than myContacts (starred, blocked
/// and the legacy ones hold no contact of their own).
fn collection(group: GpeopleContactGroup) -> Option<PimCollection> {
    if group.metadata.as_ref().and_then(|m| m.deleted) == Some(true) {
        return None;
    }

    let id = group_id(&group.resource_name).to_string();

    if id.is_empty() {
        return None;
    }

    if id == MY_CONTACTS {
        return Some(PimCollection {
            id,
            name: "Contacts".to_string(),
            default: true,
            ..Default::default()
        });
    }

    if group.group_type != Some(GpeopleContactGroupType::UserContactGroup) {
        return None;
    }

    let name = group.name.or(group.formatted_name);

    Some(PimCollection {
        name: name.unwrap_or_else(|| id.clone()),
        id,
        ..Default::default()
    })
}

/// The id of a contact group, its resource name without the collection.
fn group_id(resource_name: &str) -> &str {
    resource_name
        .strip_prefix("contactGroups/")
        .unwrap_or(resource_name)
}

/// Whether the person is a member of the contact group `id`.
fn in_group(person: &GpeoplePerson, id: &str) -> bool {
    person
        .memberships
        .iter()
        .filter_map(|membership| membership.contact_group_membership.as_ref())
        .filter_map(|group| {
            let name = group.contact_group_resource_name.as_deref();
            name.map(group_id).or(group.contact_group_id.as_deref())
        })
        .any(|group| group == id)
}

/// The person as a card of `addressbook`, its contents the vCard it
/// projects onto.
fn item(addressbook: &str, person: GpeoplePerson) -> PimItem {
    PimItem {
        id: person.id().to_string(),
        collection: addressbook.to_string(),
        contents: Some(person.to_vcard().into_bytes()),
        etag: etag(person.etag),
        summary: None,
    }
}

/// The version `etag` is, none when People gave none.
fn etag(etag: String) -> Option<String> {
    (!etag.is_empty()).then_some(etag)
}

/// The contents of a card as text.
fn vcard_text(contents: &[u8]) -> Result<&str> {
    str::from_utf8(contents).map_err(|_| backend("Card contents are not valid UTF-8"))
}

/// The person `vcard` projects onto.
fn project(vcard: &str) -> Result<GpeoplePersonVcard> {
    let invalid = |err: GpeoplePersonVcardError| PimError::caused(PimErrorCode::Backend, &err);
    GpeoplePerson::from_vcard(vcard).map_err(invalid)
}

/// A request that failed, coded by the refusal of People, else `backend`,
/// its causes kept.
fn failed(err: GpeopleSendError) -> PimError {
    PimError::originated(GpeoplePimConfig::error_code(&err), err)
}

/// A failure the contract has no code for.
fn backend(text: impl ToString) -> PimError {
    PimError::new(PimErrorCode::Backend, text)
}

/// The failure of the creation of the group `name`, a duplicate when
/// People holds one of that name (409).
fn create_error(name: &str, err: GpeopleSendError) -> PimError {
    match err.status() {
        Some(409) => {
            let text = format!("Cannot create address book `{name}`: it exists already");
            failed(err).wrap(PimErrorCode::AddressbookDuplicate, text)
        }
        _ => failed(err),
    }
}

/// The failure of a request on the contact group `id`, not found when
/// People holds no such group.
fn group_error(id: &str, err: GpeopleSendError) -> PimError {
    match is_missing(&err) {
        true => {
            let text = format!("Addressbook `{id}` not found");
            failed(err).wrap(PimErrorCode::AddressbookNotFound, text)
        }
        false => failed(err),
    }
}

/// The failure of a request on the person `id`, not found when People
/// holds no such person.
fn card_error(addressbook: &str, id: &str, err: GpeopleSendError) -> PimError {
    match is_missing(&err) {
        true => card_not_found(addressbook, id, failed(err)),
        false => failed(err),
    }
}

/// The failure of the card `id` the address book does not hold.
fn card_not_found(addressbook: &str, id: &str, cause: PimError) -> PimError {
    let text = format!("Card `{id}` not found in address book `{addressbook}`");
    cause.wrap(PimErrorCode::CardNotFound, text)
}

/// Whether a request found nothing under its name: 404, or 410 for a
/// resource gone.
fn is_missing(err: &GpeopleSendError) -> bool {
    matches!(err.status(), Some(404 | 410))
}

/// The code of what People refused: the token (401); a rate limit, a 429
/// or a 403 naming one or a quota; another 403, a matter of rights; a
/// stale version, a 412 or the `FAILED_PRECONDITION` People answers the
/// old etag of an update.
fn refusal(err: &GpeopleApiError) -> Option<PimErrorCode> {
    match err.status {
        401 => Some(PimErrorCode::Secret),
        429 => Some(PimErrorCode::RateLimited),
        403 if names_rate_limit(err) => Some(PimErrorCode::RateLimited),
        403 => Some(PimErrorCode::PermissionDenied),
        412 => Some(PimErrorCode::PreconditionFailed),
        _ if names_stale_version(err) => Some(PimErrorCode::PreconditionFailed),
        _ => None,
    }
}

/// Whether a refusal says that the version a write carries is stale, an
/// expired sync token, refused the same way, aside.
fn names_stale_version(err: &GpeopleApiError) -> bool {
    let failed = err.google_status.as_deref() == Some("FAILED_PRECONDITION")
        || err.reasons.iter().any(|r| r == "failedPrecondition");
    let expired = err.detail_reasons.iter().any(|r| r == "EXPIRED_SYNC_TOKEN")
        || squeeze(&err.message).contains("synctoken");

    failed && !expired
}

/// Whether a refusal names a rate limit or a quota, by reason or by
/// message: a daily one, a per-minute one or a burst. The daily limit of
/// an unauthenticated request, which a missing token meets, is none.
fn names_rate_limit(err: &GpeopleApiError) -> bool {
    let mut text = err.message.clone();
    for reason in err.reasons.iter().chain(&err.detail_reasons) {
        text.push(' ');
        text.push_str(reason);
    }
    let text = squeeze(&text);

    let daily = err.has_reason("dailyLimitExceeded")
        || ((text.contains("dailylimit") || text.contains("perday"))
            && !text.contains("unauthenticated"));
    let minute = text.contains("perminute") || text.contains("per100seconds");
    let burst = err.google_status.as_deref() == Some("RESOURCE_EXHAUSTED")
        || text.contains("ratelimitexceeded")
        || text.contains("quotaexceeded");

    daily || minute || burst
}

/// The ASCII letters and digits of a text, lowercased.
fn squeeze(text: &str) -> String {
    let letters = text.chars().filter(char::is_ascii_alphanumeric);
    letters.map(|c| c.to_ascii_lowercase()).collect()
}

#[cfg(test)]
mod tests;
