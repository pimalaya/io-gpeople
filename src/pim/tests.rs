//! # Tests of the io-pim binding
//!
//! The capabilities of [`GpeoplePimConfig`] resumed in the test's thread
//! over io-net's vocabulary, each request answered by a written response.

use core::{future::Future, mem, pin::pin};

use alloc::{collections::VecDeque, vec};

use io_free::{
    buffer::ReadBuffer,
    pump::{Pump, PumpState},
    vocab,
};
use io_net::{NetAnswer, NetError, NetOutput, NetYield, connect::NetConnectTo};
use io_pim::{collection::PimItemSearchParams, contact::PimCardSearchParams};
use serde_json::{Value, json};

use crate::{pim::*, v1::rest::people::vcard::GPEOPLE_PERSON_STASH_KEY};

vocab! {
    Hand, HandYield, HandOutput {
        Net(group io_net::net_group),
    }
}

const IO: Io<Hand> = Io::new();

/// The etag People gives [`person`].
const ETAG: &str = "%EgUBAi43PRoEAQIFByIM";

const JANE: &[u8] = b"BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Jane Doe\r\nEND:VCARD\r\n";

const JOHN: &[u8] =
    b"BEGIN:VCARD\r\nVERSION:4.0\r\nUID:c1\r\nFN:John Doe\r\nN:Doe;John;;;\r\nEND:VCARD\r\n";

const CREATE: PimCollectionCreateParams<'static> = PimCollectionCreateParams {
    id: None,
    name: "Work",
    description: None,
    color: None,
};

const RENAME: PimCollectionUpdateParams<'static> = PimCollectionUpdateParams {
    id: "g1",
    name: Some("Friends"),
    description: None,
    color: None,
};

/// What a run by hand gave.
struct Ran<T> {
    output: T,
    requests: Vec<String>,
    connects: Vec<NetConnectTo>,
    closed: usize,
}

impl<T> Ran<Result<T>> {
    /// The error of a capability expected to fail.
    fn err(self) -> PimError {
        match self.output {
            Ok(_) => panic!("expected a failure"),
            Err(err) => err,
        }
    }

    /// The output of a capability expected to succeed.
    fn ok(self) -> T {
        match self.output {
            Ok(output) => output,
            Err(err) => panic!("{err}: {:?}", err.sources),
        }
    }
}

impl<T> Ran<T> {
    /// The method and the path of each request sent.
    fn lines(&self) -> Vec<String> {
        let line = |request: &String| {
            let line = request.lines().next().unwrap_or_default();
            let line = line.trim_end_matches(" HTTP/1.1");
            line.split('?').next().unwrap_or_default().to_string()
        };
        self.requests.iter().map(line).collect()
    }

    /// The JSON body of the request at `index`.
    fn body(&self, index: usize) -> Value {
        let (_, body) = self.requests[index].split_once("\r\n\r\n").unwrap();
        serde_json::from_str(body).unwrap()
    }
}

/// Runs `coroutine`, each request sent answered the next of `responses`.
/// An idle connection probed is still open.
fn hand<F: Future>(responses: &[Vec<u8>], coroutine: F) -> Ran<F::Output> {
    let coroutine = pin!(coroutine);
    let mut buffer = ReadBuffer::new(1024, 64 * 1024);
    let mut pump = Pump::<Hand, _, _>::new(coroutine, &mut buffer);
    let mut responses = VecDeque::from_iter(responses.iter().cloned());
    let (mut written, mut unread) = (Vec::new(), Vec::new());
    let (mut requests, mut connects) = (Vec::new(), Vec::new());
    let mut closed = 0;

    let output = loop {
        let (request, mut answer) = match pump.resume() {
            PumpState::Yielded { request, answer } => (request, answer),
            PumpState::Complete(output) => break output,
        };

        match request {
            HandYield::Net(NetYield::Connect(to)) => {
                connects.push(to);
                answer.reply(HandOutput::Net(NetOutput::Connect(Ok(Handle(0)))));
            }
            HandYield::Net(NetYield::Write(params)) => {
                written.extend_from_slice(&params.bytes);
                answer.reply(HandOutput::Net(NetOutput::Write(Ok(()))));
            }
            HandYield::Net(NetYield::Read(params)) if params.timeout.is_some() => {
                answer.reply(HandOutput::Net(NetOutput::Read(Err(NetError::TimedOut))));
            }
            HandYield::Net(NetYield::Read(params)) => {
                if unread.is_empty() {
                    let request = mem::take(&mut written);
                    requests.push(String::from_utf8(request).unwrap());
                    unread = responses.pop_front().expect("one request too many");
                }

                let spare = answer.spare(params.handle).expect("read buffer full");
                let len = spare.len().min(unread.len());
                spare[..len].copy_from_slice(&unread[..len]);
                unread.drain(..len);
                answer.filled(params.handle, len);
            }
            HandYield::Net(NetYield::Close(_)) => {
                closed += 1;
                answer.reply(HandOutput::Net(NetOutput::Close(Ok(()))));
            }
            _ => panic!("a binding asks no other request"),
        }
    };

    assert!(responses.is_empty(), "{} never asked", responses.len());
    Ran {
        output,
        requests,
        connects,
        closed,
    }
}

/// A response of `status` carrying `body`.
fn response(status: u16, body: Value) -> Vec<u8> {
    let body = body.to_string();
    let head = format!(
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}",
        body.len()
    );
    format!("{head}\r\n\r\n{body}").into_bytes()
}

fn ok(body: Value) -> Vec<u8> {
    response(200, body)
}

/// People's answer to a request on something it does not hold.
fn missing() -> Vec<u8> {
    let error = json!({
        "code": 404,
        "message": "Requested entity was not found.",
        "status": "NOT_FOUND",
    });
    response(404, json!({ "error": error }))
}

fn config() -> GpeoplePimConfig {
    GpeoplePimConfig {
        alpn: vec!["http/1.1".into()],
        profile: NetProfile(7),
    }
}

/// A configuration and the session it opens.
fn account() -> (GpeoplePimConfig, GpeopleSession) {
    let config = config();
    let secret = Some(SecretString::from("token"));
    let session = hand(&[], config.session_open(IO, secret)).ok();
    (config, session)
}

/// The group `id`, as People answers its read.
fn group(id: &str) -> Value {
    json!({"resourceName": format!("contactGroups/{id}"), "etag": "e1", "name": "Work"})
}

/// The memberships of a person in `groups`.
fn memberships(groups: &[&str]) -> Value {
    let membership = |id: &&str| {
        let name = format!("contactGroups/{id}");
        json!({"contactGroupMembership": {
            "contactGroupId": id,
            "contactGroupResourceName": name,
        }})
    };
    groups.iter().map(membership).collect()
}

/// The person `c1`, a member of myContacts and of the group `g2`.
fn person() -> Value {
    json!({
        "resourceName": "people/c1",
        "etag": ETAG,
        "names": [{"displayName": "Jane Doe", "unstructuredName": "Jane Doe"}],
        "memberships": memberships(&["myContacts", "g2"]),
    })
}

/// [`person`], with the vCard lines `stash` stashed.
fn stashed(stash: &str) -> Value {
    let mut person = person();
    person["clientData"] = json!([{"key": GPEOPLE_PERSON_STASH_KEY, "value": stash}]);
    person
}

/// A page of the contacts `ids`, each with its groups.
fn page(ids: &[(&str, &[&str])], next: Option<&str>) -> Vec<u8> {
    let person = |(id, groups): &(&str, &[&str])| {
        json!({
            "resourceName": format!("people/{id}"),
            "etag": format!("e-{id}"),
            "names": [{"displayName": id}],
            "memberships": memberships(groups),
        })
    };
    let connections = Vec::from_iter(ids.iter().map(person));
    ok(json!({"connections": connections, "nextPageToken": next}))
}

/// A vCard holding a photo too long for the stash.
fn photographed() -> Vec<u8> {
    let photo = "A".repeat(9000);
    let lines = format!("UID:c1\r\nFN:Jane Doe\r\nPHOTO:data:image/png;base64,{photo}\r\n");
    format!("BEGIN:VCARD\r\nVERSION:4.0\r\n{lines}END:VCARD\r\n").into_bytes()
}

fn list(collection: &str, skip: usize, take: Option<usize>) -> PimItemListParams<'_> {
    PimItemListParams {
        collection,
        skip,
        take,
    }
}

fn get(collection: &str) -> PimItemGetParams<'_> {
    PimItemGetParams {
        collection,
        id: "c1",
    }
}

fn add<'a>(collection: &'a str, contents: &'a [u8]) -> PimItemAddParams<'a> {
    PimItemAddParams {
        collection,
        contents,
    }
}

fn update<'a>(collection: &'a str, contents: &'a [u8]) -> PimItemUpdateParams<'a> {
    PimItemUpdateParams {
        collection,
        id: "c1",
        contents,
        if_match: None,
        read: None,
    }
}

fn delete(collection: &str) -> PimItemDeleteParams<'_> {
    PimItemDeleteParams {
        collection,
        id: "c1",
        if_match: None,
    }
}

#[test]
fn a_session_opens_with_no_request_and_closes_its_connection() {
    let config = config();
    let secret = Some(SecretString::from("token"));
    let ran = hand(&[], config.session_open(IO, secret));
    assert!(ran.connects.is_empty());

    let mut session = ran.ok();
    assert_eq!(session.http_auth.expose_secret(), "Bearer token");
    assert_eq!(session.layer.alpn, ["http/1.1"]);
    assert!(session.handles().is_empty());

    let get = get(MY_CONTACTS);
    let ran = hand(&[ok(person())], config.card_get(IO, &mut session, &get));
    assert_eq!(ran.connects.len(), 1);
    assert_eq!(ran.connects[0].profile, NetProfile(7));
    assert!(ran.requests[0].contains("Bearer token"));
    assert!(!session.is_lost() && !session.handles().is_empty());

    let ran = hand(&[], config.session_close(IO, session));
    assert_eq!(ran.closed, 1);
    ran.ok();
}

/// myContacts, on whichever page it comes, is the first address book and
/// the default one; a deleted group and another system group are none.
#[test]
fn contact_groups_are_the_address_books() {
    let first = json!({
        "contactGroups": [
            {"resourceName": "contactGroups/starred", "groupType": "SYSTEM_CONTACT_GROUP"},
            {"resourceName": "contactGroups/g1", "groupType": "USER_CONTACT_GROUP",
             "name": "Work"},
            {"resourceName": "contactGroups/g2", "groupType": "USER_CONTACT_GROUP",
             "formattedName": "Family"},
        ],
        "nextPageToken": "t2",
    });
    let last = json!({"contactGroups": [
        {"resourceName": "contactGroups/myContacts", "groupType": "SYSTEM_CONTACT_GROUP"},
        {"resourceName": "contactGroups/g3", "groupType": "USER_CONTACT_GROUP"},
        {"resourceName": "contactGroups/g4", "groupType": "USER_CONTACT_GROUP",
         "metadata": {"deleted": true}},
    ]});
    let (config, mut session) = account();
    let list = config.addressbook_list(IO, &mut session, &PimCollectionListParams);
    let ran = hand(&[ok(first), ok(last)], list);

    assert_eq!(
        ran.lines(),
        ["GET /v1/contactGroups", "GET /v1/contactGroups"]
    );
    assert!(ran.requests[1].contains("pageToken=t2"));

    let books = ran.ok().collections;
    let books = books
        .iter()
        .map(|book| (&*book.id, &*book.name, book.default));
    assert_eq!(
        Vec::from_iter(books),
        [
            ("myContacts", "Contacts", true),
            ("g1", "Work", false),
            ("g2", "Family", false),
            ("g3", "g3", false),
        ]
    );
}

#[test]
fn an_address_book_is_created_under_the_id_people_gives() {
    let (config, mut session) = account();
    let create = config.addressbook_create(IO, &mut session, &CREATE);
    let ran = hand(&[ok(group("g1"))], create);

    assert_eq!(ran.lines(), ["POST /v1/contactGroups"]);
    assert_eq!(ran.body(0)["contactGroup"], json!({"name": "Work"}));
    assert_eq!(ran.ok().id, "g1");
}

#[test]
fn an_address_book_created_twice_is_a_duplicate() {
    let error = json!({"code": 409, "message": "Contact group name already exists."});
    let exists = [response(409, json!({ "error": error }))];
    let (config, mut session) = account();
    let create = config.addressbook_create(IO, &mut session, &CREATE);
    let err = hand(&exists, create).err();

    assert_eq!(err.code.name(), "addressbook-duplicate");
    assert_eq!(
        err.text,
        "Cannot create address book `Work`: it exists already"
    );
    assert_eq!(
        err.sources,
        ["People API returned HTTP 409: Contact group name already exists."]
    );
}

/// What no contact group has is refused, never left out silently.
#[test]
fn an_address_book_takes_a_name_alone() {
    let (config, mut session) = account();
    let session = &mut session;
    let creations = [
        PimCollectionCreateParams {
            id: Some("w"),
            ..CREATE
        },
        PimCollectionCreateParams {
            description: Some("d"),
            ..CREATE
        },
        PimCollectionCreateParams {
            color: Some("#fff"),
            ..CREATE
        },
    ];
    for params in creations {
        let err = hand(&[], config.addressbook_create(IO, session, &params)).err();
        assert_eq!(err.code.name(), "unsupported", "{params:?}");
    }

    let updates = [
        PimCollectionUpdateParams {
            description: Some(None),
            ..RENAME
        },
        PimCollectionUpdateParams {
            color: Some(Some("#fff")),
            ..RENAME
        },
    ];
    for params in updates {
        let err = hand(&[], config.addressbook_update(IO, session, &params)).err();
        assert_eq!(err.code.name(), "unsupported", "{params:?}");
        assert_eq!(err.text, NAME_ALONE);
    }
}

#[test]
fn an_address_book_is_renamed_under_the_etag_read() {
    let (config, mut session) = account();
    let rename = config.addressbook_update(IO, &mut session, &RENAME);
    let ran = hand(&[ok(group("g1")), ok(group("g1"))], rename);

    assert_eq!(
        ran.lines(),
        ["GET /v1/contactGroups/g1", "PUT /v1/contactGroups/g1"]
    );
    let sent = &ran.body(1)["contactGroup"];
    assert_eq!(
        (&sent["etag"], &sent["name"]),
        (&json!("e1"), &json!("Friends"))
    );
    ran.ok();

    let params = PimCollectionUpdateParams {
        name: None,
        ..RENAME
    };
    let update = config.addressbook_update(IO, &mut session, &params);
    hand(&[], update).ok();
}

#[test]
fn an_address_book_is_deleted_without_its_contacts() {
    let (config, mut session) = account();
    let params = PimCollectionDeleteParams { id: "g1" };
    let deletion = config.addressbook_delete(IO, &mut session, &params);
    let ran = hand(&[ok(json!({}))], deletion);

    assert_eq!(ran.lines(), ["DELETE /v1/contactGroups/g1"]);
    assert!(!ran.requests[0].contains("deleteContacts=true"));
    ran.ok();
}

#[test]
fn my_contacts_is_neither_renamed_nor_deleted() {
    let (config, mut session) = account();
    let params = PimCollectionUpdateParams {
        id: MY_CONTACTS,
        ..RENAME
    };
    let update = config.addressbook_update(IO, &mut session, &params);
    let err = hand(&[], update).err();
    assert_eq!(err.code.name(), "backend");
    assert_eq!(err.text, "The Contacts system group cannot be updated");

    let params = PimCollectionDeleteParams { id: MY_CONTACTS };
    let deletion = config.addressbook_delete(IO, &mut session, &params);
    let err = hand(&[], deletion).err();
    assert_eq!(err.text, "The Contacts system group cannot be deleted");
}

/// One request reads the group, and nothing follows: a creation leaves no
/// contact behind in myContacts.
#[test]
fn an_unknown_address_book_is_not_found_before_anything_is_written() {
    let (config, mut session) = account();
    let session = &mut session;
    let gone = [missing()];
    let rename = PimCollectionUpdateParams {
        id: "nope",
        ..RENAME
    };
    let runs = [
        hand(&gone, async {
            let update = config.addressbook_update(IO, session, &rename);
            update.await.map(drop)
        }),
        hand(&gone, async {
            let list = list("nope", 0, None);
            config.card_list(IO, session, &list).await.map(drop)
        }),
        hand(&gone, async {
            let get = get("nope");
            config.card_get(IO, session, &get).await.map(drop)
        }),
        hand(&gone, async {
            let add = add("nope", JANE);
            config.card_add(IO, session, &add).await.map(drop)
        }),
        hand(&gone, async {
            let update = update("nope", JANE);
            config.card_update(IO, session, &update).await.map(drop)
        }),
        hand(&gone, async {
            let delete = delete("nope");
            config.card_delete(IO, session, &delete).await.map(drop)
        }),
    ];

    for ran in runs {
        assert_eq!(ran.lines(), ["GET /v1/contactGroups/nope"]);
        let err = ran.err();
        assert_eq!(err.code.name(), "addressbook-not-found");
        assert_eq!(err.text, "Addressbook `nope` not found");
        assert_eq!(
            err.sources,
            ["People API returned HTTP 404: Requested entity was not found."]
        );
    }
}

/// The page is cut over the contacts of the group alone, and no page of
/// People is read past the place telling whether others follow.
#[test]
fn a_page_of_cards_counts_the_contacts_of_its_group() {
    let (mine, both): (&[&str], &[&str]) = (&["myContacts"], &["myContacts", "g1"]);
    let first = page(&[("1", both), ("2", mine), ("3", both)], Some("t2"));
    let second = page(&[("4", mine), ("5", both), ("6", both)], Some("t3"));
    let third = page(&[("7", mine)], None);
    let work = ok(group("g1"));
    let (config, mut session) = account();
    let mut ran = |responses: &[Vec<u8>], skip, take| {
        let params = list("g1", skip, take);
        hand(responses, config.card_list(IO, &mut session, &params))
    };
    let ids = |cards: &PimItems| Vec::from_iter(cards.items.iter().map(|card| card.id.clone()));

    let listed = ran(&[work.clone(), first.clone()], 0, Some(1));
    assert_eq!(
        listed.lines(),
        ["GET /v1/contactGroups/g1", "GET /v1/people/me/connections"]
    );
    assert!(listed.requests[1].contains("pageSize=1000"));
    let cards = listed.ok();
    assert_eq!(ids(&cards), ["1"]);
    assert!(cards.more);
    assert_eq!(cards.items[0].collection, "g1");
    assert_eq!(cards.items[0].etag.as_deref(), Some("e-1"));

    let listed = ran(&[work.clone(), first.clone(), second.clone()], 0, Some(2));
    assert!(listed.requests[2].contains("pageToken=t2"));
    let cards = listed.ok();
    assert_eq!(ids(&cards), ["1", "3"]);
    assert!(cards.more);

    let whole = [work, first, second, third];
    let cards = ran(&whole, 2, Some(2)).ok();
    assert_eq!(ids(&cards), ["5", "6"]);
    assert!(!cards.more);

    let cards = ran(&whole, 0, None).ok();
    assert_eq!(ids(&cards), ["1", "3", "5", "6"]);
    assert!(!cards.more && cards.errors.is_empty());
}

/// myContacts is every account's, so it is never read as a group.
#[test]
fn a_listing_of_my_contacts_costs_one_request() {
    let (config, mut session) = account();
    let params = list(MY_CONTACTS, 0, Some(50));
    let list = config.card_list(IO, &mut session, &params);
    let ran = hand(
        &[page(&[("1", &["myContacts"]), ("2", &["g1"])], None)],
        list,
    );
    assert_eq!(ran.lines(), ["GET /v1/people/me/connections"]);
    assert_eq!(ran.ok().items.len(), 1);
}

#[test]
fn a_card_is_read_through_every_group_holding_it() {
    let (config, mut session) = account();
    let params = get("g2");
    let responses = [ok(group("g2")), ok(person())];
    let read = config.card_get(IO, &mut session, &params);
    let ran = hand(&responses, read);
    assert_eq!(
        ran.lines(),
        ["GET /v1/contactGroups/g2", "GET /v1/people/c1"]
    );
    let shared = ran.ok().item;
    assert_eq!((&*shared.id, &*shared.collection), ("c1", "g2"));
    assert_eq!(shared.etag.as_deref(), Some(ETAG));

    let params = get(MY_CONTACTS);
    let read = config.card_get(IO, &mut session, &params);
    let ran = hand(&[ok(person())], read);
    assert_eq!(ran.lines(), ["GET /v1/people/c1"]);
    let own = ran.ok().item;
    assert_eq!(own.contents, shared.contents);
    let vcard = String::from_utf8(own.contents.unwrap()).unwrap();
    assert!(vcard.contains("FN:Jane Doe\r\n"), "{vcard}");
}

#[test]
fn a_card_of_another_group_is_not_found_and_not_written() {
    let (config, mut session) = account();
    let session = &mut session;
    let responses = [ok(group("g1")), ok(person())];
    let runs = [
        hand(&responses, async {
            let get = get("g1");
            config.card_get(IO, session, &get).await.map(drop)
        }),
        hand(&responses, async {
            let update = update("g1", JOHN);
            config.card_update(IO, session, &update).await.map(drop)
        }),
        hand(&responses, async {
            let delete = delete("g1");
            config.card_delete(IO, session, &delete).await.map(drop)
        }),
    ];

    for ran in runs {
        assert_eq!(
            ran.lines(),
            ["GET /v1/contactGroups/g1", "GET /v1/people/c1"]
        );
        let err = ran.err();
        assert_eq!(err.code.name(), "card-not-found");
        assert_eq!(err.text, "Card `c1` not found in address book `g1`");
        assert_eq!(
            err.sources,
            ["Google person is not a member of the contact group"]
        );
    }
}

#[test]
fn a_missing_card_is_not_found() {
    let (config, mut session) = account();
    let session = &mut session;
    let gone = [missing()];
    let errors = [
        hand(&gone, config.card_get(IO, session, &get(MY_CONTACTS))).err(),
        hand(
            &gone,
            config.card_update(IO, session, &update(MY_CONTACTS, JOHN)),
        )
        .err(),
        hand(&gone, config.card_delete(IO, session, &delete(MY_CONTACTS))).err(),
    ];

    for err in errors {
        assert_eq!(err.code.name(), "card-not-found");
        assert_eq!(err.text, "Card `c1` not found in address book `myContacts`");
        assert_eq!(err.sources.len(), 1);
    }
}

/// The etag of a contact moves when it joins its group, so none is given
/// there.
#[test]
fn a_card_is_added_to_my_contacts_then_to_its_group() {
    let (config, mut session) = account();
    let created = ok(json!({"resourceName": "people/c2", "etag": "e2"}));

    let params = add(MY_CONTACTS, JANE);
    let write = config.card_add(IO, &mut session, &params);
    let ran = hand(core::slice::from_ref(&created), write);
    assert_eq!(ran.lines(), ["POST /v1/people:createContact"]);
    let added = ran.ok();
    assert_eq!((&*added.id, added.etag.as_deref()), ("c2", Some("e2")));
    assert!(added.notes.is_empty());

    let params = add("g1", JANE);
    let write = config.card_add(IO, &mut session, &params);
    let ran = hand(&[ok(group("g1")), created, ok(json!({}))], write);
    assert_eq!(
        ran.lines(),
        [
            "GET /v1/contactGroups/g1",
            "POST /v1/people:createContact",
            "POST /v1/contactGroups/g1/members:modify",
        ]
    );
    assert_eq!(ran.body(2), json!({"resourceNamesToAdd": ["people/c2"]}));
    let added = ran.ok();
    assert_eq!((&*added.id, added.etag), ("c2", None));
}

/// The contact stays, so the failure says so, with what its creation left
/// out.
#[test]
fn a_membership_refused_says_what_stays() {
    let (config, mut session) = account();
    let created = ok(json!({"resourceName": "people/c2"}));
    let photographed = photographed();
    let params = add("g1", &photographed);
    let error = json!({"code": 403, "message": "Denied"});
    let refusals = [
        (missing(), "backend", "People API returned HTTP 404"),
        (
            response(403, json!({ "error": error })),
            "permission-denied",
            "People API returned HTTP 403: Denied",
        ),
        (
            ok(json!({"notFoundResourceNames": ["people/c2"]})),
            "backend",
            "Google group member add rejected: [\"people/c2\"] not found",
        ),
    ];

    for (refusal, code, source) in refusals {
        let responses = [ok(group("g1")), created.clone(), refusal];
        let write = config.card_add(IO, &mut session, &params);
        let err = hand(&responses, write).err();
        assert_eq!(err.code.name(), code);
        assert_eq!(
            err.text,
            "Card `c2` was created in Contacts but not added to addressbook `g1`: \
             delete it, or add it to the group"
        );
        assert_eq!(err.sources.len(), 1);
        assert!(err.sources[0].starts_with(source), "{}", err.sources[0]);
        assert_eq!(*err.notes(), [PimNote::TooLong("PHOTO".into())]);
    }
}

#[test]
fn a_property_too_long_to_stash_is_noted() {
    let (config, mut session) = account();
    let photographed = photographed();

    let params = add(MY_CONTACTS, &photographed);
    let write = config.card_add(IO, &mut session, &params);
    let ran = hand(&[ok(json!({"resourceName": "people/c2"}))], write);
    assert!(!ran.requests[0].contains("AAAA"));
    assert_eq!(ran.ok().notes, [PimNote::TooLong("PHOTO".into())]);

    let params = update(MY_CONTACTS, &photographed);
    let write = config.card_update(IO, &mut session, &params);
    let ran = hand(&[ok(person())], write);
    assert_eq!(ran.lines(), ["GET /v1/people/c1"]);
    assert_eq!(ran.ok().notes, [PimNote::TooLong("PHOTO".into())]);
}

/// The stash is replaced whole by another one, and never emptied.
#[test]
fn a_stashed_property_people_refuses_to_drop_is_noted() {
    let (config, mut session) = account();
    let stashed = ok(stashed("UID:u1\nCATEGORIES:a"));

    let params = update(MY_CONTACTS, JANE);
    let write = config.card_update(IO, &mut session, &params);
    let ran = hand(&[stashed.clone(), ok(person())], write);
    assert_eq!(
        ran.ok().notes,
        [
            PimNote::Kept("UID".into()),
            PimNote::Kept("CATEGORIES".into())
        ]
    );

    let vcard = b"BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Jane Doe\r\nCATEGORIES:c\r\nEND:VCARD\r\n";
    let params = update(MY_CONTACTS, vcard);
    let write = config.card_update(IO, &mut session, &params);
    let ran = hand(&[stashed, ok(person())], write);
    assert_eq!(ran.body(1)["clientData"][0]["value"], "CATEGORIES:c");
    assert!(ran.ok().notes.is_empty());
}

#[test]
fn an_update_sends_the_changed_fields_under_its_version() {
    let (config, mut session) = account();
    let mut written = person();
    written["etag"] = json!("e2");
    let responses = [ok(person()), ok(written)];

    for (if_match, sent) in [(None, ETAG), (Some("e9"), "e9")] {
        let params = PimItemUpdateParams {
            if_match,
            ..update(MY_CONTACTS, JOHN)
        };
        let write = config.card_update(IO, &mut session, &params);
        let ran = hand(&responses, write);
        assert_eq!(
            ran.lines(),
            ["GET /v1/people/c1", "PATCH /v1/people/c1:updateContact"]
        );
        assert!(ran.requests[1].contains("updatePersonFields=names&"));
        assert_eq!(ran.body(1)["etag"], sent);
        assert_eq!(ran.ok().etag.as_deref(), Some("e2"));
    }
}

#[test]
fn an_update_changing_nothing_writes_nothing() {
    let (config, mut session) = account();
    let same = serde_json::from_value::<GpeoplePerson>(person()).unwrap();
    let same = same.to_vcard();
    let params = update(MY_CONTACTS, same.as_bytes());
    let write = config.card_update(IO, &mut session, &params);
    let ran = hand(&[ok(person())], write);
    assert_eq!(ran.lines(), ["GET /v1/people/c1"]);
    assert_eq!(ran.ok().etag.as_deref(), Some(ETAG));
}

#[test]
fn an_update_naming_a_stale_version_fails() {
    let error = json!({
        "code": 400,
        "message": "Request person.etag is different than the current person.etag.",
        "status": "FAILED_PRECONDITION",
    });
    let (config, mut session) = account();
    let params = PimItemUpdateParams {
        if_match: Some("old"),
        ..update(MY_CONTACTS, JOHN)
    };
    let responses = [ok(person()), response(400, json!({ "error": error }))];
    let write = config.card_update(IO, &mut session, &params);
    let err = hand(&responses, write).err();
    assert_eq!(err.code.name(), "precondition-failed");
    assert!(err.sources.is_empty());
}

/// The contact goes, not its membership: every other group loses it too.
#[test]
fn a_deletion_deletes_the_contact_itself() {
    let (config, mut session) = account();
    let params = delete("g2");
    let responses = [ok(group("g2")), ok(person()), ok(json!({}))];
    let deletion = config.card_delete(IO, &mut session, &params);
    let ran = hand(&responses, deletion);
    assert_eq!(
        ran.lines(),
        [
            "GET /v1/contactGroups/g2",
            "GET /v1/people/c1",
            "DELETE /v1/people/c1:deleteContact",
        ]
    );
    assert!(ran.requests[1].contains("personFields=memberships "));
    ran.ok();

    let params = delete(MY_CONTACTS);
    let deletion = config.card_delete(IO, &mut session, &params);
    let ran = hand(&[ok(json!({}))], deletion);
    assert_eq!(ran.lines(), ["DELETE /v1/people/c1:deleteContact"]);
    ran.ok();
}

#[test]
fn a_deletion_takes_no_version() {
    let (config, mut session) = account();
    let params = PimItemDeleteParams {
        if_match: Some("e1"),
        ..delete(MY_CONTACTS)
    };
    let err = hand(&[], config.card_delete(IO, &mut session, &params)).err();
    assert_eq!(err.code.name(), "unsupported");
    assert_eq!(err.text, "Google People cannot gate a delete on an ETag");
}

/// A 403 is a matter of rights unless it names a rate limit or a quota,
/// and a failed precondition a stale version unless it names a sync token.
#[test]
fn a_refusal_carries_its_code() {
    let refusals = [
        (401, json!({"message": "Invalid Credentials"}), "secret"),
        (
            403,
            json!({"message": "Denied", "status": "PERMISSION_DENIED"}),
            "permission-denied",
        ),
        (
            403,
            json!({
                "message": "User Rate Limit Exceeded",
                "errors": [{"reason": "userRateLimitExceeded"}],
            }),
            "rate-limited",
        ),
        (
            403,
            json!({"message": "Quota exceeded for quota metric 'Reads' per minute"}),
            "rate-limited",
        ),
        (
            403,
            json!({"message": "No", "errors": [{"reason": "dailyLimitExceeded"}]}),
            "rate-limited",
        ),
        (
            403,
            json!({"message": "Daily Limit for Unauthenticated Use Exceeded."}),
            "permission-denied",
        ),
        (429, json!({"message": "Slow down"}), "rate-limited"),
        (412, json!({"message": "Stale"}), "precondition-failed"),
        (
            400,
            json!({
                "message": "Sync token is expired.",
                "status": "FAILED_PRECONDITION",
                "details": [{"reason": "EXPIRED_SYNC_TOKEN"}],
            }),
            "backend",
        ),
        (500, json!({"message": "Internal error"}), "backend"),
    ];
    let (config, mut session) = account();

    for (status, mut error, code) in refusals {
        error["code"] = json!(status);
        let refused = [response(status, json!({ "error": error.clone() }))];
        let list = config.addressbook_list(IO, &mut session, &PimCollectionListParams);
        let err = hand(&refused, list).err();
        assert_eq!(err.code.name(), code, "{error}");
        let message = error["message"].as_str().unwrap();
        let text = format!("People API returned HTTP {status}: {message}");
        assert_eq!(err.text, text);

        let origin = err.origin.unwrap();
        let origin = *origin.downcast::<GpeopleSendError>().unwrap();
        assert_eq!(
            GpeoplePimConfig::error_code(&origin).name(),
            code,
            "{error}"
        );
        assert_eq!(config.error(origin).code.name(), code, "{error}");
    }
}

#[test]
fn contents_that_are_no_vcard_are_refused_before_any_write() {
    let (config, mut session) = account();
    let session = &mut session;
    let text = "Card contents are not valid UTF-8";

    let err = hand(
        &[],
        config.card_add(IO, session, &add(MY_CONTACTS, b"\xff")),
    )
    .err();
    assert_eq!((err.code.name(), &*err.text), ("backend", text));
    let err = hand(
        &[],
        config.card_update(IO, session, &update(MY_CONTACTS, b"\xff")),
    )
    .err();
    assert_eq!((err.code.name(), &*err.text), ("backend", text));
}

#[test]
fn a_search_is_the_callers() {
    let (config, mut session) = account();
    let search = PimCardSearchParams {
        search: PimItemSearchParams {
            query: "jane",
            collection: None,
            size: None,
            page: 1,
            token: None,
        },
        sort: Default::default(),
    };
    let err = hand(&[], config.card_search(IO, &mut session, &search)).err();
    assert_eq!(err.code.name(), "unsupported");
    assert!(config.support(C::CardSearch).is_none());
}

#[test]
fn a_note_reads_in_fifty_characters() {
    for (capability, support) in GpeoplePimConfig::CAPABILITIES {
        let len = support.note().map_or(0, |note| note.chars().count());
        assert!(len <= 50, "{capability}: {len}");
    }
}
