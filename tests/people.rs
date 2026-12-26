//! # People live suite
//!
//! End-to-end People API test.
//!
//! Exercises the whole CRUD surface (contacts, contact photos, contact
//! groups, group members, batch methods, search, "Other contacts").
//! Everything the run creates is named after one
//! `io-gpeople-test-<millis>` tag, and [`with_cleanup`] deletes it
//! however the run ends, leaving the account untouched. With the
//! `vcard` feature, [`vcard`] also round-trips a contact through the
//! vCard projection, and with the `pim` feature, which implies it, [`pim`]
//! runs the capabilities of the io-pim binding.
//!
//! It needs the https://www.googleapis.com/auth/contacts and
//! https://www.googleapis.com/auth/contacts.other.readonly scopes, and
//! there are two ways to hand it a Bearer token.
//!
//! A token minted by hand acts as you and dies within the hour:
//!
//! ```sh
//! GPEOPLE_ACCESS_TOKEN="<token>" \
//! cargo test --features pim --test people -- --include-ignored
//! ```
//!
//! A Workspace service account with domain-wide delegation instead
//! signs its own assertion on behalf of a user of the domain, so the
//! run needs no human. The account owns no contacts of its own, hence
//! the subject naming the user whose contacts the test borrows:
//!
//! ```sh
//! GPEOPLE_SERVICE_ACCOUNT_KEY_FILE=key.json \
//! GPEOPLE_SERVICE_ACCOUNT_SUBJECT=google@pimalaya.org \
//! cargo test --features pim --test people -- --include-ignored
//! ```
//!
//! CI passes the key itself rather than a path, as
//! `GPEOPLE_SERVICE_ACCOUNT_KEY`, since it comes straight out of a
//! secret. The subject defaults to `google@pimalaya.org`, the Pimalaya
//! test user. The delegation must grant both scopes above.
//!
//! Left out on purpose: copying an "Other contact" into the contacts,
//! which moves an entry the run did not create, and the directory
//! methods, which need the `directory.readonly` scope.
//!
//! The crate picks no TLS provider: the suite runs on io-net-std's net
//! module, with the provider its dev-dependency enables (`rustls-ring`).

use core::fmt::Debug;

use std::{
    borrow::Cow,
    env, fs,
    panic::{self, AssertUnwindSafe},
    slice,
    sync::{Arc, Mutex, PoisonError},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use base64_codec::codec::Base64Codec;
use io_free::app;
#[cfg(feature = "pim")]
use io_gpeople::pim::GpeoplePimConfig;
#[cfg(feature = "vcard")]
use io_gpeople::v1::rest::people::vcard::GPEOPLE_PERSON_VCARD_FIELDS;
use io_gpeople::v1::{
    client::{GpeopleRun, GpeopleSession},
    rest::{
        contact_groups::{GpeopleContactGroup, GpeopleGroupField},
        other_contacts::list::GpeopleOtherContactListParams,
        people::{
            GpeopleEmailAddress, GpeopleName, GpeoplePerson, GpeoplePersonField,
            connections::list::GpeopleConnectionListParams,
        },
    },
};
use io_net_std::view::NetView;
use io_oauth::{
    client::{Oauth20Run, Oauth20Session},
    rfc7523::{
        assertion::{Oauth20JwtBearerClaims, Oauth20JwtBearerKey},
        auth_grant::Oauth20JwtBearerGrantRequestParams,
    },
};
#[cfg(feature = "pim")]
use io_pim::{
    backends::PimBackends,
    collection::{
        PimCollectionCreateParams, PimCollectionDeleteParams, PimCollectionListParams,
        PimCollectionUpdateParams, PimItemAddParams, PimItemDeleteParams, PimItemGetParams,
        PimItemListParams, PimItemUpdateParams, PimNote,
    },
    endpoint::PimEndpoint,
    error::{PimError, PimErrorCode},
    run::PimRun,
};
#[cfg(feature = "pim")]
use pimalaya_config::secret::Secret;
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use url::Url;

app! {
    net: io_net_std;
    env: io_env_std;
    process: io_process_std;
    time: io_time_std;
}

/// The application's configuration: the net view alone, shared with the
/// net module.
struct Config(Arc<NetView>);

impl AsRef<Arc<NetView>> for Config {
    fn as_ref(&self) -> &Arc<NetView> {
        &self.0
    }
}

/// The scopes the test needs: read and write on the contacts, read on
/// the "Other contacts".
const GPEOPLE_SCOPES: [&str; 2] = [
    "https://www.googleapis.com/auth/contacts",
    "https://www.googleapis.com/auth/contacts.other.readonly",
];

/// The Pimalaya Workspace user the service account acts as when
/// `GPEOPLE_SERVICE_ACCOUNT_SUBJECT` names none.
const DEFAULT_SUBJECT: &str = "google@pimalaya.org";

/// A 1x1 PNG, the contact photo the run uploads.
const PHOTO_BASE64: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=";

/// The fields the run reads back from a person.
const NAME_FIELDS: &[GpeoplePersonField] = &[
    GpeoplePersonField::Names,
    GpeoplePersonField::EmailAddresses,
];

/// How long a socket operation waits for Google: a server gone silent
/// fails the request rather than blocking the run.
const TIMEOUT: Duration = Duration::from_secs(60);

/// Serializes the tests, which share one account: People aborts
/// concurrent writes to the contacts of one user (409).
static ACCOUNT: Mutex<()> = Mutex::new(());

/// A catalogue over the std net module, and the session its commands
/// are lent.
struct Live {
    app: App<'static>,
    session: GpeopleSession,
}

/// The same catalogue, and the account of the io-pim binding.
#[cfg(feature = "pim")]
struct PimLive {
    app: App<'static>,
    backends: PimBackends<PimEndpoint<GpeoplePimConfig>>,
}

#[test]
#[ignore = "requires GPEOPLE_ACCESS_TOKEN or a service account key, and --include-ignored"]
fn people() {
    let _account = ACCOUNT.lock().unwrap_or_else(PoisonError::into_inner);
    let mut client = connect();
    let tag = format!("io-gpeople-test-{}", unix_millis());
    let mut leftovers = Leftovers::default();

    with_cleanup(
        &mut client,
        &mut leftovers,
        |client, leftovers| {
            let sync_token = baseline(client);
            let group = contact_group(client, &tag, leftovers);
            let contact = contact(client, &tag, leftovers);
            membership(client, &group, &contact);
            photo(client, &contact);
            search(client, &tag, &contact);
            batch(client, &tag, leftovers);
            other_contacts(client);

            client
                .app
                .gpeople_contact_delete(&mut client.session, &contact)
                .expect("contact delete");
            leftovers.contacts.retain(|c| c != &contact);

            deleted_contact(client, &contact);
            sync(client, &sync_token);
        },
        |client, leftovers| {
            for name in &leftovers.contacts {
                if let Err(err) = client.app.gpeople_contact_delete(&mut client.session, name) {
                    report_leftover("contact", name, &err);
                }
            }

            if let Some(name) = &leftovers.group
                && let Err(err) =
                    client
                        .app
                        .gpeople_contact_group_delete(&mut client.session, name, false)
            {
                report_leftover("contact group", name, &err);
            }
        },
    );
}

/// Writes a contact from a vCard and reads it back as one, then edits
/// the vCard and writes the change through the update mask the
/// projection computes.
///
/// Whatever Google normalizes or drops shows as a difference between
/// the projection of the card written and that of the card read back.
/// Needs the `vcard` feature.
#[cfg(feature = "vcard")]
#[test]
#[ignore = "requires GPEOPLE_ACCESS_TOKEN or a service account key, and --include-ignored"]
fn vcard() {
    let _account = ACCOUNT.lock().unwrap_or_else(PoisonError::into_inner);
    let mut client = connect();
    let tag = format!("io-gpeople-test-{}", unix_millis());
    let uid = format!("{tag}@pimalaya.org");
    let mut leftovers = Leftovers::default();

    with_cleanup(
        &mut client,
        &mut leftovers,
        |client, leftovers| {
            let card = vcard_document(&tag, &uid, "+33 6 12 34 56 78", true);
            let written = GpeoplePerson::from_vcard(&card)
                .expect("the card projects")
                .person;
            let created = client
                .app
                .gpeople_contact_create(
                    &mut client.session,
                    &written,
                    GPEOPLE_PERSON_VCARD_FIELDS,
                    &[],
                )
                .expect("contact create");
            leftovers.contacts.push(created.resource_name.clone());

            let fetched = client
                .app
                .gpeople_person_get(
                    &mut client.session,
                    &created.resource_name,
                    GPEOPLE_PERSON_VCARD_FIELDS,
                    &[],
                )
                .expect("person get");
            assert_eq!(
                fetched.stashed_uid().as_deref(),
                Some(uid.as_str()),
                "the UID survives through the stash"
            );

            let read = fetched.to_vcard();
            assert!(
                read.contains("X-PIMALAYA-TEST:kept verbatim"),
                "the stash restores the unmanaged lines:\n{read}"
            );

            let back = GpeoplePerson::from_vcard(&read)
                .expect("the read card projects")
                .person;
            let changed = back.changed_fields(&written);
            assert!(
                changed.is_empty(),
                "Google altered {changed:?}\nwritten:\n{card}\nread:\n{read}"
            );

            let edited_card = vcard_document(&tag, &uid, "+33 6 98 76 54 32", false);
            let edited = GpeoplePerson::from_vcard(&edited_card)
                .expect("the edited card projects")
                .person;
            let mask = edited.changed_fields(&back);
            assert!(
                mask.len() == 2
                    && mask.contains(&GpeoplePersonField::PhoneNumbers)
                    && mask.contains(&GpeoplePersonField::Biographies),
                "the mask holds the phone and the note alone, got {mask:?}"
            );

            let mut update = GpeoplePerson {
                resource_name: fetched.resource_name.clone(),
                etag: fetched.etag.clone(),
                ..edited.clone()
            };
            update.merge_unprojected(&fetched, &mask);

            let updated = client
                .app
                .gpeople_contact_update(
                    &mut client.session,
                    &update,
                    &mask,
                    GPEOPLE_PERSON_VCARD_FIELDS,
                    &[],
                )
                .expect("contact update");

            let reread = updated.to_vcard();
            let back = GpeoplePerson::from_vcard(&reread)
                .expect("the updated card projects")
                .person;
            let changed = back.changed_fields(&edited);
            assert!(
                changed.is_empty(),
                "Google altered {changed:?}\nwritten:\n{edited_card}\nread:\n{reread}"
            );
        },
        |client, leftovers| {
            for name in &leftovers.contacts {
                if let Err(err) = client.app.gpeople_contact_delete(&mut client.session, name) {
                    report_leftover("contact", name, &err);
                }
            }
        },
    );
}

/// Every capability of the io-pim binding, run through an endpoint as an
/// application runs them, in a contact group the run creates and deletes.
///
/// Needs the `pim` feature.
#[cfg(feature = "pim")]
#[test]
#[ignore = "requires GPEOPLE_ACCESS_TOKEN or a service account key, and --include-ignored"]
fn pim() {
    let _account = ACCOUNT.lock().unwrap_or_else(PoisonError::into_inner);
    let mut client = connect_pim();
    let tag = format!("io-gpeople-test-{}", unix_millis());
    let mut leftovers = Leftovers::default();

    with_cleanup(
        &mut client,
        &mut leftovers,
        |client, leftovers| {
            let book = pim_addressbook(client, &tag, leftovers);
            pim_cards(client, &book, &tag, leftovers);

            let params = PimCollectionDeleteParams { id: &book };
            let deleted = client.app.addressbook_delete(&mut client.backends, &params);
            deleted.expect("addressbook delete");
            leftovers.group = None;
            pim_deleted_addressbook(client, &book);
        },
        |client, leftovers| {
            for id in &leftovers.contacts {
                let params = PimItemDeleteParams {
                    collection: "myContacts",
                    id,
                    if_match: None,
                };
                if let Err(err) = client.app.card_delete(&mut client.backends, &params) {
                    report_leftover("contact", id, &err);
                }
            }

            if let Some(id) = &leftovers.group {
                let params = PimCollectionDeleteParams { id };
                let deleted = client.app.addressbook_delete(&mut client.backends, &params);
                if let Err(err) = deleted {
                    report_leftover("contact group", id, &err);
                }
            }

            client.app.close(&mut client.backends).expect("close");
        },
    );
}

/// Lists the contacts and the contact groups the account starts with, and
/// returns the sync token of the contacts listing.
fn baseline(client: &mut Live) -> String {
    let params = GpeopleConnectionListParams {
        request_sync_token: true,
        ..Default::default()
    };
    let connections = client
        .app
        .gpeople_connection_list(&mut client.session, NAME_FIELDS, &params)
        .expect("connections list");
    let sync_token = connections
        .next_sync_token
        .expect("a listing asking a sync token should give one");

    let groups = client
        .app
        .gpeople_contact_group_list(&mut client.session, &[], &Default::default())
        .expect("contact groups list");
    assert!(
        groups
            .contact_groups
            .iter()
            .any(|group| group.resource_name == "contactGroups/myContacts"),
        "contact groups list should contain the myContacts system group"
    );

    sync_token
}

/// Creates, reads, renames and batch-reads the test contact group, and
/// returns its resource name.
///
/// A group may answer 404 for a moment after its creation, hence the
/// polling of the first read.
fn contact_group(client: &mut Live, tag: &str, leftovers: &mut Leftovers) -> String {
    let group = client
        .app
        .gpeople_contact_group_create(
            &mut client.session,
            &GpeopleContactGroup {
                name: Some(tag.to_owned()),
                ..Default::default()
            },
            &[],
        )
        .expect("contact group create");
    let name = group.resource_name.clone();
    leftovers.group = Some(name.clone());
    assert_eq!(
        group.name.as_deref(),
        Some(tag),
        "created group name mismatch"
    );

    let mut attempts = 0;
    let fetched = loop {
        attempts += 1;

        match client
            .app
            .gpeople_contact_group_get(&mut client.session, &name, None, &[])
        {
            Ok(out) => break out,
            Err(_) if attempts < 10 => thread::sleep(Duration::from_secs(1)),
            Err(err) => panic!("contact group get: {err:?}"),
        }
    };
    assert_eq!(
        fetched.resource_name, name,
        "contact group get resource name mismatch"
    );

    let renamed_name = format!("{tag}-renamed");
    let renamed = client
        .app
        .gpeople_contact_group_update(
            &mut client.session,
            &GpeopleContactGroup {
                name: Some(renamed_name.clone()),
                ..fetched
            },
            &[GpeopleGroupField::Name],
            &[],
        )
        .expect("contact group update");
    assert_eq!(
        renamed.name.as_deref(),
        Some(renamed_name.as_str()),
        "group rename not reflected"
    );

    let fetched = client
        .app
        .gpeople_contact_group_batch_get(&mut client.session, slice::from_ref(&name), None, &[])
        .expect("contact groups batch get");
    assert!(
        fetched.responses.iter().any(|response| response
            .contact_group
            .as_ref()
            .is_some_and(|group| group.resource_name == name)),
        "batch get should return the test group"
    );

    name
}

/// Creates, reads and renames the test contact, and returns its
/// resource name.
fn contact(client: &mut Live, tag: &str, leftovers: &mut Leftovers) -> String {
    let given_name = format!("{tag}-contact");
    let contact = client
        .app
        .gpeople_contact_create(
            &mut client.session,
            &GpeoplePerson {
                names: vec![GpeopleName {
                    given_name: Some(given_name.clone()),
                    ..Default::default()
                }],
                email_addresses: vec![GpeopleEmailAddress {
                    value: Some(format!("{tag}@example.com")),
                    ..Default::default()
                }],
                ..Default::default()
            },
            NAME_FIELDS,
            &[],
        )
        .expect("contact create");
    let name = contact.resource_name.clone();
    leftovers.contacts.push(name.clone());
    assert_eq!(
        contact.names[0].given_name.as_deref(),
        Some(given_name.as_str()),
        "created contact name mismatch"
    );

    let fetched = client
        .app
        .gpeople_person_get(&mut client.session, &name, NAME_FIELDS, &[])
        .expect("person get");
    assert_eq!(
        fetched.resource_name, name,
        "person get resource name mismatch"
    );

    let renamed_name = format!("{given_name}-renamed");
    let renamed = client
        .app
        .gpeople_contact_update(
            &mut client.session,
            &GpeoplePerson {
                names: vec![GpeopleName {
                    given_name: Some(renamed_name.clone()),
                    ..Default::default()
                }],
                ..fetched
            },
            &[GpeoplePersonField::Names],
            NAME_FIELDS,
            &[],
        )
        .expect("contact update");
    assert_eq!(
        renamed.names[0].given_name.as_deref(),
        Some(renamed_name.as_str()),
        "contact rename not reflected"
    );

    name
}

/// Adds the test contact to the test group, checks it, then removes it.
fn membership(client: &mut Live, group: &str, contact: &str) {
    let contact = [contact.to_owned()];

    let modified = client
        .app
        .gpeople_contact_group_member_modify(&mut client.session, group, &contact, &[])
        .expect("contact group members add");
    assert!(
        modified.not_found_resource_names.is_empty(),
        "contact should have been found when adding to the group"
    );

    let membership = client
        .app
        .gpeople_contact_group_get(&mut client.session, group, Some(10), &[])
        .expect("contact group get members");
    assert!(
        membership.member_resource_names.contains(&contact[0]),
        "group should carry the test contact after members modify"
    );

    client
        .app
        .gpeople_contact_group_member_modify(&mut client.session, group, &[], &contact)
        .expect("contact group members remove");
}

/// Uploads a photo for the test contact, then deletes it.
///
/// The person the delete answers, and the reads right after, may still
/// carry the custom photo for a moment, hence the polling.
fn photo(client: &mut Live, contact: &str) {
    let mut photo = Vec::new();
    let clean = Base64Codec::default().decode_vec(PHOTO_BASE64.as_bytes(), &mut photo);
    assert!(clean, "the photo is base64");
    let fields = &[GpeoplePersonField::Photos];

    let updated = client
        .app
        .gpeople_contact_photo_update(&mut client.session, contact, &photo, fields, &[])
        .expect("contact photo update");
    let person = updated.person.expect("the update returns the person");
    assert!(
        person.photos.iter().any(|p| p.default != Some(true)),
        "the contact carries a custom photo after the update"
    );

    let deleted = client
        .app
        .gpeople_contact_photo_delete(&mut client.session, contact, fields, &[])
        .expect("contact photo delete");
    assert!(deleted.person.is_some(), "the delete returns the person");

    for _ in 0..10 {
        let person = client
            .app
            .gpeople_person_get(&mut client.session, contact, fields, &[])
            .expect("person get");

        if person.photos.iter().all(|p| p.default == Some(true)) {
            return;
        }

        thread::sleep(Duration::from_secs(1));
    }

    panic!("the custom photo outlived its delete");
}

/// Searches the contacts for the test contact.
///
/// The search runs on a cache that a request has to warm up first, as
/// the reference advises, and that only catches up with a write after a
/// few seconds, hence the polling.
fn search(client: &mut Live, tag: &str, contact: &str) {
    client
        .app
        .gpeople_contact_search(&mut client.session, "", NAME_FIELDS, Some(10), &[])
        .expect("contacts search warmup");

    for _ in 0..10 {
        let found = client
            .app
            .gpeople_contact_search(&mut client.session, tag, NAME_FIELDS, Some(10), &[])
            .expect("contacts search");

        if found
            .results
            .iter()
            .filter_map(|result| result.person.as_ref())
            .any(|person| person.resource_name == contact)
        {
            return;
        }

        thread::sleep(Duration::from_secs(3));
    }

    panic!("contacts search never surfaced the test contact");
}

/// Creates, reads, renames then deletes two contacts in batch.
fn batch(client: &mut Live, tag: &str, leftovers: &mut Leftovers) {
    let names = &[GpeoplePersonField::Names];

    let contacts: Vec<GpeoplePerson> = (0..2)
        .map(|i| GpeoplePerson {
            names: vec![GpeopleName {
                given_name: Some(format!("{tag}-batch-{i}")),
                ..Default::default()
            }],
            ..Default::default()
        })
        .collect();
    let created = client
        .app
        .gpeople_contact_batch_create(&mut client.session, &contacts, names, &[])
        .expect("contacts batch create");
    let resource_names: Vec<String> = created
        .created_people
        .iter()
        .filter_map(|response| response.person.as_ref())
        .map(|person| person.resource_name.clone())
        .collect();
    leftovers.contacts.extend(resource_names.iter().cloned());
    assert_eq!(
        resource_names.len(),
        2,
        "batch create should expose both created resource names"
    );

    let fetched = client
        .app
        .gpeople_person_batch_get(&mut client.session, &resource_names, names, &[])
        .expect("persons batch get");
    assert_eq!(
        fetched.responses.len(),
        2,
        "batch get should return both contacts"
    );

    let renamed: Vec<GpeoplePerson> = fetched
        .responses
        .iter()
        .filter_map(|response| response.person.clone())
        .map(|person| GpeoplePerson {
            names: vec![GpeopleName {
                given_name: person.names[0]
                    .given_name
                    .as_ref()
                    .map(|name| format!("{name}-renamed")),
                ..Default::default()
            }],
            ..person
        })
        .collect();
    let updated = client
        .app
        .gpeople_contact_batch_update(&mut client.session, &renamed, names, names, &[])
        .expect("contacts batch update");
    assert_eq!(
        updated.update_result.len(),
        2,
        "batch update should return both contacts"
    );

    client
        .app
        .gpeople_contact_batch_delete(&mut client.session, &resource_names)
        .expect("contacts batch delete");
    leftovers.contacts.retain(|c| !resource_names.contains(c));
}

/// Lists and searches the "Other contacts", read-only.
fn other_contacts(client: &mut Live) {
    let fields = &[GpeoplePersonField::EmailAddresses];

    client
        .app
        .gpeople_other_contact_list(
            &mut client.session,
            fields,
            &GpeopleOtherContactListParams::default(),
        )
        .expect("other contacts list");

    client
        .app
        .gpeople_other_contact_search(&mut client.session, "", fields, Some(10))
        .expect("other contacts search warmup");

    client
        .app
        .gpeople_other_contact_search(&mut client.session, "io-gpeople", fields, Some(10))
        .expect("other contacts search");
}

/// Reads the contact the run deleted: Google answers a 404, which reads
/// as not found and not worth sending again.
fn deleted_contact(client: &mut Live, contact: &str) {
    let err = client
        .app
        .gpeople_person_get(&mut client.session, contact, NAME_FIELDS, &[])
        .expect_err("a deleted contact should not be found");

    assert!(err.is_not_found(), "{err:?}");
    assert!(!err.is_retryable(), "{err:?}");
}

/// Lists the contacts again on the sync token of the baseline: the
/// incremental listing reads, its total unknown or counted, and hands a
/// new token.
fn sync(client: &mut Live, sync_token: &str) {
    let params = GpeopleConnectionListParams {
        sync_token: Some(sync_token),
        request_sync_token: true,
        ..Default::default()
    };
    let page = client
        .app
        .gpeople_connection_list(&mut client.session, NAME_FIELDS, &params)
        .expect("incremental connections list");

    assert!(
        page.next_sync_token.is_some(),
        "an incremental listing should hand a new sync token"
    );
}

/// Creates the contact group `tag`, refused twice, renames it and returns
/// its id.
#[cfg(feature = "pim")]
fn pim_addressbook(client: &mut PimLive, tag: &str, leftovers: &mut Leftovers) -> String {
    let PimLive { app, backends } = client;
    let params = PimCollectionCreateParams {
        id: None,
        name: tag,
        description: None,
        color: None,
    };
    let created = app.addressbook_create(backends, &params);
    let id = created.expect("addressbook create").id;
    leftovers.group = Some(id.clone());

    let again = settled(|| match app.addressbook_create(backends, &params) {
        Ok(created) => {
            let params = PimCollectionDeleteParams { id: &created.id };
            app.addressbook_delete(backends, &params)
                .expect("delete the second group");
            None
        }
        Err(err) => Some(err),
    });
    assert_eq!(again.code.name(), "addressbook-duplicate", "{again:?}");

    let name = format!("{tag}-renamed");
    let params = PimCollectionUpdateParams {
        id: &id,
        name: Some(&name),
        description: None,
        color: None,
    };
    settled(|| found(app.addressbook_update(backends, &params)));

    let books = settled(|| {
        let listed = app.addressbook_list(backends, &PimCollectionListParams);
        let books = listed.expect("addressbook list").collections;
        let renamed = books.iter().any(|book| book.id == id && book.name == name);
        renamed.then_some(books)
    });
    assert_eq!(books[0].id, "myContacts");
    assert!(books[0].default);

    id
}

/// Adds a card to the contact group `book`, lists, reads and updates it
/// there, then deletes it, which deletes it from myContacts too.
#[cfg(feature = "pim")]
fn pim_cards(client: &mut PimLive, book: &str, tag: &str, leftovers: &mut Leftovers) {
    let PimLive { app, backends } = client;
    let uid = format!("{tag}@pimalaya.org");
    let long = format!("X-PIMALAYA-LONG:{}\r\nEND:VCARD", "a".repeat(9000));
    let vcard = vcard_document(tag, &uid, "+33 6 12 34 56 78", true);
    let vcard = vcard.replace("END:VCARD", &long);

    let params = PimItemAddParams {
        collection: book,
        contents: vcard.as_bytes(),
    };
    let added = settled(|| {
        let added = app.card_add(backends, &params);
        let left = added.as_ref().err();
        let left = left.and_then(|err| err.text.strip_prefix("Card `")?.split('`').next());
        leftovers.contacts.extend(left.map(String::from));
        found(added)
    });
    leftovers.contacts.push(added.id.clone());
    assert_eq!(added.notes, [PimNote::TooLong("X-PIMALAYA-LONG".into())]);

    let params = PimItemListParams {
        collection: book,
        skip: 0,
        take: Some(1),
    };
    let listed = settled(|| {
        let listed = app.card_list(backends, &params).expect("card list");
        (!listed.items.is_empty()).then_some(listed)
    });
    assert_eq!(listed.items[0].id, added.id);
    assert!(!listed.more && listed.errors.is_empty());

    let get = PimItemGetParams {
        collection: book,
        id: &added.id,
    };
    let read = settled(|| found(app.card_get(backends, &get))).item;
    let vcard = String::from_utf8(read.contents.expect("contents")).unwrap();
    assert!(vcard.contains("X-PIMALAYA-TEST:kept verbatim"), "{vcard}");
    let stale = read.etag.expect("etag");

    let edited = vcard.replace("written by", "edited by");
    let mut params = PimItemUpdateParams {
        collection: book,
        id: &added.id,
        contents: edited.as_bytes(),
        if_match: Some(&stale),
        read: None,
    };
    let updated = app.card_update(backends, &params).expect("card update");
    assert!(updated.notes.is_empty(), "{:?}", updated.notes);

    params.contents = vcard.as_bytes();
    let refused = app.card_update(backends, &params);
    let refused = refused.expect_err("an update naming a stale version");
    assert_eq!(refused.code.name(), "precondition-failed", "{refused:?}");

    let bare = format!("BEGIN:VCARD\r\nVERSION:4.0\r\nFN:{tag}\r\nEND:VCARD\r\n");
    params.contents = bare.as_bytes();
    params.if_match = None;
    let emptied = app.card_update(backends, &params);
    let notes = emptied.expect("card update emptying the stash").notes;
    assert!(
        notes.contains(&PimNote::Kept("X-PIMALAYA-TEST".into())),
        "{notes:?}"
    );

    let params = PimItemDeleteParams {
        collection: book,
        id: &added.id,
        if_match: None,
    };
    app.card_delete(backends, &params).expect("card delete");
    leftovers.contacts.clear();

    let params = PimItemGetParams {
        collection: "myContacts",
        id: &added.id,
    };
    let gone = settled(|| app.card_get(backends, &params).err());
    assert_eq!(gone.code.name(), "card-not-found", "{gone:?}");
}

/// Lists the cards of the contact group `book` the run deleted, not found
/// once People shows the deletion. The id is one People gave: it refuses
/// an id it could not have given with a 400, not a 404.
#[cfg(feature = "pim")]
fn pim_deleted_addressbook(client: &mut PimLive, book: &str) {
    let params = PimItemListParams {
        collection: book,
        skip: 0,
        take: None,
    };
    let missing = settled(|| client.app.card_list(&mut client.backends, &params).err());
    assert_eq!(missing.code.name(), "addressbook-not-found", "{missing:?}");
}

/// What `attempt` gives, tried again each second while it gives none:
/// People takes a few seconds to show a write to the next reads.
#[cfg(feature = "pim")]
fn settled<T>(mut attempt: impl FnMut() -> Option<T>) -> T {
    for _ in 0..30 {
        if let Some(output) = attempt() {
            return output;
        }

        thread::sleep(Duration::from_secs(1));
    }

    panic!("People never showed the write");
}

/// The output of `result`, none when it found no address book or card yet,
/// a request then having written nothing.
#[cfg(feature = "pim")]
fn found<T>(result: Result<T, PimError>) -> Option<T> {
    match result {
        Ok(output) => Some(output),
        Err(err)
            if matches!(
                err.code,
                PimErrorCode::AddressbookNotFound | PimErrorCode::CardNotFound
            ) =>
        {
            None
        }
        Err(err) => panic!("{err}: {:?}", err.sources),
    }
}

/// What the run created and has not deleted yet, for [`with_cleanup`]
/// to remove whichever way the run ends.
#[derive(Debug, Default)]
struct Leftovers {
    group: Option<String>,
    contacts: Vec<String>,
}

/// A vCard 4.0 touching every property the projection manages, plus
/// one it stashes.
#[cfg(feature = "vcard")]
fn vcard_document(tag: &str, uid: &str, tel: &str, note: bool) -> String {
    let mut lines = vec![
        String::from("BEGIN:VCARD"),
        String::from("VERSION:4.0"),
        format!("UID:{uid}"),
        format!("FN:{tag} Doe"),
        format!("N:Doe;{tag};;;"),
        String::from("NICKNAME:jd"),
        format!("EMAIL;TYPE=work:{tag}@example.com"),
        format!("TEL;TYPE=cell:{tel}"),
        String::from("ADR;TYPE=home:;;1 rue de la Paix;Paris;;75002;France"),
        String::from("ORG:Pimalaya"),
        String::from("TITLE:Tester"),
        String::from("URL:https://pimalaya.org"),
        String::from("BDAY:19900102"),
        String::from("RELATED;TYPE=spouse;VALUE=text:Jane Doe"),
        String::from("X-PIMALAYA-TEST:kept verbatim"),
    ];

    if note {
        lines.push(String::from("NOTE:written by the io-gpeople suite"));
    }

    lines.push(String::from("END:VCARD"));
    lines.push(String::new());
    lines.join("\r\n")
}

/// Builds the catalogue and the session out of the environment token;
/// the connections open as the requests need them.
fn connect() -> Live {
    let mut app = catalogue();
    let token = token(&mut app);
    let session = GpeopleSession::new(SecretString::from(format!("Bearer {token}")));

    Live { app, session }
}

/// Builds the catalogue and the endpoint of the account, its secret the
/// environment token.
#[cfg(feature = "pim")]
fn connect_pim() -> PimLive {
    let mut app = catalogue();
    let secret = Secret::Raw(SecretString::from(token(&mut app)));
    let account = GpeoplePimConfig {
        alpn: vec![String::from("http/1.1")],
        profile: Default::default(),
    };
    let mut backends = PimBackends::new();
    backends.push("gpeople", PimEndpoint::new(account, Some(secret)));

    PimLive { app, backends }
}

/// The catalogue, each socket operation bounded by [`TIMEOUT`].
fn catalogue() -> App<'static> {
    env_logger::try_init().ok();

    let view = NetView {
        connect_timeout: Some(TIMEOUT),
        read_timeout: Some(TIMEOUT),
        write_timeout: Some(TIMEOUT),
        ..NetView::default()
    };

    App::new(&Config(Arc::new(view)))
}

/// Milliseconds since the Unix epoch, to mint a unique tag per run.
fn unix_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis()
}

/// Runs `body`, then `cleanup` whichever way `body` went, and only then
/// re-raises a panic `body` may have raised.
///
/// The flow runs against a real account. Every step panics on failure,
/// so a teardown written as the last statements of the flow is skipped
/// the moment anything goes wrong, and each failed run leaves contacts
/// and groups behind for good. `body` records what it creates in
/// `state`, which `cleanup` then removes.
fn with_cleanup<L, S, B, C>(client: &mut L, state: &mut S, body: B, cleanup: C)
where
    B: FnOnce(&mut L, &mut S),
    C: FnOnce(&mut L, &mut S),
{
    let outcome = panic::catch_unwind(AssertUnwindSafe(|| body(client, state)));

    if panic::catch_unwind(AssertUnwindSafe(|| cleanup(client, state))).is_err() {
        eprintln!("WARNING: cleanup itself failed, the account may hold leftovers");
    }

    if let Err(payload) = outcome {
        panic::resume_unwind(payload);
    }
}

/// Reports a failed teardown without panicking, naming what was left
/// behind so it can be removed by hand.
fn report_leftover(what: &str, name: &str, err: &dyn Debug) {
    eprintln!("WARNING: could not clean up {what} `{name}`, remove it by hand: {err:?}");
}

/// The bearer token the run authenticates with.
///
/// `GPEOPLE_ACCESS_TOKEN` short-circuits everything when it is set, for
/// the token you minted by hand. Otherwise a service account key, held
/// inline in `GPEOPLE_SERVICE_ACCOUNT_KEY` or at the path
/// `GPEOPLE_SERVICE_ACCOUNT_KEY_FILE`, is traded for a fresh token acting
/// as `GPEOPLE_SERVICE_ACCOUNT_SUBJECT`.
fn token(app: &mut App) -> String {
    if let Ok(token) = env::var("GPEOPLE_ACCESS_TOKEN") {
        return token;
    }

    if let Some(key) = env::var("GPEOPLE_SERVICE_ACCOUNT_KEY")
        .ok()
        .filter(|key| !key.is_empty())
    {
        return mint_token(app, &key);
    }

    if let Ok(path) = env::var("GPEOPLE_SERVICE_ACCOUNT_KEY_FILE") {
        let key = fs::read_to_string(&path)
            .unwrap_or_else(|err| panic!("cannot read the service account key at {path}: {err}"));

        return mint_token(app, &key);
    }

    panic!(
        "set GPEOPLE_ACCESS_TOKEN, or GPEOPLE_SERVICE_ACCOUNT_KEY / \
         GPEOPLE_SERVICE_ACCOUNT_KEY_FILE to mint one"
    );
}

/// The subset of a service account key file the JWT bearer grant needs.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
struct ServiceAccountKey {
    client_email: String,
    private_key: String,
    #[serde(default = "default_token_uri")]
    token_uri: String,
}

fn default_token_uri() -> String {
    String::from("https://oauth2.googleapis.com/token")
}

/// Signs a JWT bearer assertion with the service account key, on behalf
/// of the delegated subject, and trades it for an access token (RFC 7523
/// section 2.1).
///
/// The scopes ride in the claims, which is Google's deviation from the
/// RFC, and io-oauth models it: the token endpoint reads them from there
/// rather than from the request body.
///
/// `iat` and `exp` come from the clock here, through the session; the
/// coroutines underneath stay clock-free.
fn mint_token(app: &mut App, key: &str) -> String {
    let key: ServiceAccountKey =
        serde_json::from_str(key).expect("the service account key is valid JSON");
    let subject = env::var("GPEOPLE_SERVICE_ACCOUNT_SUBJECT")
        .unwrap_or_else(|_| String::from(DEFAULT_SUBJECT));

    let signer = Oauth20JwtBearerKey::from_pkcs8_pem(&key.private_key)
        .expect("the service account key holds a PKCS#8 private key");

    let token_uri: Url = key.token_uri.parse().expect("the token URI is a valid URL");

    let mut session = Oauth20Session::new(token_uri, key.client_email.as_str());

    let claims = Oauth20JwtBearerClaims {
        iss: key.client_email.as_str().into(),
        sub: Some(subject.into()),
        scope: GPEOPLE_SCOPES.into_iter().map(Cow::from).collect(),
        ..Default::default()
    };

    let assertion = session
        .jwt_bearer_assertion_sign(&signer, claims, None, Duration::from_secs(600))
        .expect("sign the assertion");

    let params = Oauth20JwtBearerGrantRequestParams {
        assertion,
        scope: Default::default(),
    };

    let response = app
        .oauth20_jwt_bearer_grant_request(&mut session, params)
        .expect("trade the assertion for an access token");

    match response {
        Ok(granted) => granted.access_token.expose_secret().to_owned(),
        Err(err) => panic!("the token endpoint refused the assertion: {err:?}"),
    }
}
