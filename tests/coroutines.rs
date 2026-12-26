//! # Coroutines
//!
//! Offline coverage of the coroutines: each one driven by hand, its request
//! answered in process with a canned response, the assertions holding on the
//! bytes io-http's serialiser writes for it.

mod scripted;

use io_gpeople::v1::{
    rest::{
        contact_groups::{
            GpeopleContactGroup, GpeopleContactGroupType, GpeopleGroupField,
            create::gpeople_contact_group_create,
            delete::gpeople_contact_group_delete,
            get::gpeople_contact_group_get,
            list::{GpeopleContactGroupListParams, gpeople_contact_group_list},
            members::modify::gpeople_contact_group_member_modify,
            update::gpeople_contact_group_update,
        },
        other_contacts::{
            copy_other_contact_to_my_contacts_group::gpeople_other_contact_copy,
            list::{GpeopleOtherContactListParams, gpeople_other_contact_list},
        },
        people::{
            GpeopleName, GpeoplePerson, GpeoplePersonField, GpeopleReadSourceType,
            connections::list::{GpeopleConnectionListParams, gpeople_connection_list},
            create_contact::gpeople_contact_create,
            delete_contact::gpeople_contact_delete,
            delete_contact_photo::gpeople_contact_photo_delete,
            get::gpeople_person_get,
            search_contacts::gpeople_contact_search,
            update_contact::gpeople_contact_update,
            update_contact_photo::gpeople_contact_photo_update,
        },
    },
    send::{GpeopleApiError, GpeopleSendError},
};
use serde_json::from_str;

use crate::scripted::*;

/// A person holding, in every enum a response fills, a value to come.
const FUTURE_PERSON: &str = r#"{"resourceName":"people/c1","etag":"tag-1","metadata":{"sources":[{"type":"FUTURE_SOURCE","id":"1"}],"objectType":"FUTURE_OBJECT"},"names":[{"metadata":{"primary":true,"source":{"type":"FUTURE_SOURCE","id":"1","profileMetadata":{"objectType":"FUTURE_OBJECT"}}},"displayName":"Jane Doe"}],"nicknames":[{"value":"Janie","type":"FUTURE_NICKNAME"}],"biographies":[{"value":"a note","contentType":"FUTURE_CONTENT"}],"miscKeywords":[{"value":"vip","type":"FUTURE_KEYWORD"}],"ageRanges":[{"ageRange":"FUTURE_RANGE"}]}"#;

/// The method and path a coroutine requests, its query left out.
fn request_path<F: Future>(coroutine: F) -> String {
    let (request, _) = exchange(coroutine, &empty_response("200 OK"));
    let line = request_line(&request);

    line.split('?').next().unwrap_or_default().to_string()
}

/// Whether `output` is the invalid request a coroutine fails with before
/// it asks anything.
fn is_invalid<T>(output: Option<Result<T, GpeopleSendError>>) -> bool {
    matches!(output, Some(Err(GpeopleSendError::InvalidRequest(_))))
}

#[test]
fn lists_connections() {
    let response = json_response(
        "200 OK",
        r#"{"connections":[{"resourceName":"people/c1","names":[{"displayName":"Jane Doe"}]}],"nextSyncToken":"sync-1","totalItems":1}"#,
    );
    let params = GpeopleConnectionListParams {
        request_sync_token: true,
        ..Default::default()
    };
    let fields = [
        GpeoplePersonField::Names,
        GpeoplePersonField::EmailAddresses,
    ];
    let (request, ret) = exchange(
        gpeople_connection_list(IO, &auth(), &fields, &params),
        &response,
    );
    let out = ret.unwrap();

    assert_eq!(out.connections.len(), 1);
    assert_eq!(out.connections[0].resource_name, "people/c1");
    assert_eq!(out.next_sync_token.as_deref(), Some("sync-1"));

    assert!(
        request.starts_with("GET /v1/people/me/connections?"),
        "got: {request}"
    );
    assert!(
        request.contains("personFields=names%2CemailAddresses"),
        "got: {request}"
    );
    assert!(request.contains("requestSyncToken=true"), "got: {request}");
}

#[test]
fn gets_person() {
    let response = json_response(
        "200 OK",
        r#"{"resourceName":"people/me","etag":"tag-1","names":[{"displayName":"Jane Doe","givenName":"Jane"}]}"#,
    );
    let fields = [GpeoplePersonField::Names];
    let (request, ret) = exchange(
        gpeople_person_get(IO, &auth(), "people/me", &fields, &[]),
        &response,
    );
    let out = ret.unwrap();

    assert_eq!(out.resource_name, "people/me");
    assert_eq!(out.names[0].given_name.as_deref(), Some("Jane"));

    assert!(
        request.starts_with("GET /v1/people/me?personFields=names"),
        "got: {request}"
    );
}

#[test]
fn rejects_empty_person_fields() {
    let output = refused(gpeople_person_get(IO, &auth(), "people/me", &[], &[]));
    assert!(is_invalid(output));
}

#[test]
fn creates_contact() {
    let response = json_response(
        "200 OK",
        r#"{"resourceName":"people/c1","etag":"tag-1","names":[{"givenName":"Jane"}]}"#,
    );
    let person = GpeoplePerson {
        names: vec![GpeopleName {
            given_name: Some("Jane".into()),
            family_name: Some("Doe".into()),
            ..Default::default()
        }],
        ..Default::default()
    };
    let fields = [GpeoplePersonField::Names];
    let (request, ret) = exchange(
        gpeople_contact_create(IO, &auth(), &person, &fields, &[]),
        &response,
    );

    assert_eq!(ret.unwrap().resource_name, "people/c1");

    assert!(
        request.starts_with("POST /v1/people:createContact?personFields=names"),
        "got: {request}"
    );
    assert!(request.contains(r#""givenName":"Jane""#), "got: {request}");
    assert!(
        !request.contains("resourceName"),
        "empty resource name should not be serialized, got: {request}"
    );
}

#[test]
fn updates_contact() {
    let response = json_response(
        "200 OK",
        r#"{"resourceName":"people/c1","etag":"tag-2","names":[{"givenName":"Janet"}]}"#,
    );
    let person = GpeoplePerson {
        resource_name: "people/c1".into(),
        etag: "tag-1".into(),
        names: vec![GpeopleName {
            given_name: Some("Janet".into()),
            ..Default::default()
        }],
        ..Default::default()
    };
    let fields = [GpeoplePersonField::Names];
    let (request, ret) = exchange(
        gpeople_contact_update(IO, &auth(), &person, &fields, &[], &[]),
        &response,
    );

    assert_eq!(ret.unwrap().etag, "tag-2");

    assert!(
        request.starts_with("PATCH /v1/people/c1:updateContact?updatePersonFields=names"),
        "got: {request}"
    );
    assert!(request.contains(r#""etag":"tag-1""#), "got: {request}");
}

#[test]
fn rejects_update_without_resource_name() {
    let person = GpeoplePerson::default();
    let fields = [GpeoplePersonField::Names];
    let output = refused(gpeople_contact_update(
        IO,
        &auth(),
        &person,
        &fields,
        &[],
        &[],
    ));
    assert!(is_invalid(output));
}

#[test]
fn deletes_contact() {
    let (request, ret) = exchange(
        gpeople_contact_delete(IO, &auth(), "people/c1"),
        &empty_response("200 OK"),
    );

    ret.unwrap();

    assert!(
        request.starts_with("DELETE /v1/people/c1:deleteContact"),
        "got: {request}"
    );
}

/// The photo travels in the standard base64 alphabet, padded, not in
/// base64url.
#[test]
fn updates_contact_photo() {
    let photo = [0xfb, 0xff];
    let (request, ret) = exchange(
        gpeople_contact_photo_update(IO, &auth(), "people/c1", &photo, &[], &[]),
        &json_response("200 OK", "{}"),
    );

    ret.unwrap();

    assert!(
        request.starts_with("PATCH /v1/people/c1:updateContactPhoto"),
        "got: {request}"
    );
    assert!(request.contains(r#""photoBytes":"+/8=""#), "got: {request}");
}

#[test]
fn searches_contacts() {
    let response = json_response(
        "200 OK",
        r#"{"results":[{"person":{"resourceName":"people/c1"}}]}"#,
    );
    let fields = [GpeoplePersonField::Names];
    let sources = [GpeopleReadSourceType::ReadSourceTypeContact];
    let (request, ret) = exchange(
        gpeople_contact_search(IO, &auth(), "jane", &fields, Some(10), &sources),
        &response,
    );
    let out = ret.unwrap();

    assert_eq!(out.results.len(), 1);

    assert!(
        request.starts_with("GET /v1/people:searchContacts?query=jane&readMask=names"),
        "got: {request}"
    );
    assert!(
        request.contains("sources=READ_SOURCE_TYPE_CONTACT"),
        "got: {request}"
    );
}

#[test]
fn lists_contact_groups() {
    let response = json_response(
        "200 OK",
        r#"{"contactGroups":[{"resourceName":"contactGroups/myContacts","groupType":"SYSTEM_CONTACT_GROUP","name":"myContacts"}],"totalItems":1}"#,
    );
    let params = GpeopleContactGroupListParams::default();
    let (_, ret) = exchange(
        gpeople_contact_group_list(IO, &auth(), &[], &params),
        &response,
    );
    let out = ret.unwrap();

    assert_eq!(out.contact_groups.len(), 1);
    assert_eq!(
        out.contact_groups[0].group_type,
        Some(GpeopleContactGroupType::SystemContactGroup)
    );
}

#[test]
fn creates_contact_group() {
    let response = json_response(
        "200 OK",
        r#"{"resourceName":"contactGroups/abc","etag":"tag-1","name":"todo"}"#,
    );
    let group = GpeopleContactGroup {
        name: Some("todo".into()),
        ..Default::default()
    };
    let fields = [GpeopleGroupField::Name];
    let (request, ret) = exchange(
        gpeople_contact_group_create(IO, &auth(), &group, &fields),
        &response,
    );

    assert_eq!(ret.unwrap().resource_name, "contactGroups/abc");

    assert!(
        request.starts_with("POST /v1/contactGroups"),
        "got: {request}"
    );
    assert!(
        request.contains(r#""contactGroup":{"name":"todo"}"#),
        "got: {request}"
    );
    assert!(
        request.contains(r#""readGroupFields":"name""#),
        "got: {request}"
    );
}

#[test]
fn rejects_empty_group_name() {
    let group = GpeopleContactGroup {
        name: Some("  ".into()),
        ..Default::default()
    };
    let output = refused(gpeople_contact_group_create(IO, &auth(), &group, &[]));
    assert!(is_invalid(output));
}

#[test]
fn deletes_contact_group_with_contacts() {
    let (request, ret) = exchange(
        gpeople_contact_group_delete(IO, &auth(), "contactGroups/abc", true),
        &empty_response("200 OK"),
    );

    ret.unwrap();

    assert!(
        request.starts_with("DELETE /v1/contactGroups/abc?deleteContacts=true"),
        "got: {request}"
    );
}

#[test]
fn modifies_contact_group_members() {
    let response = json_response("200 OK", r#"{"notFoundResourceNames":[]}"#);
    let add = ["people/c1".to_string()];
    let (request, ret) = exchange(
        gpeople_contact_group_member_modify(IO, &auth(), "contactGroups/abc", &add, &[]),
        &response,
    );

    ret.unwrap();

    assert!(
        request.starts_with("POST /v1/contactGroups/abc/members:modify"),
        "got: {request}"
    );
    assert!(
        request.contains(r#""resourceNamesToAdd":["people/c1"]"#),
        "got: {request}"
    );
    assert!(
        !request.contains("resourceNamesToRemove"),
        "empty removal list should not be serialized, got: {request}"
    );
}

#[test]
fn lists_other_contacts() {
    let response = json_response(
        "200 OK",
        r#"{"otherContacts":[{"resourceName":"otherContacts/o1","emailAddresses":[{"value":"jane@example.com"}]}],"nextSyncToken":"sync-1"}"#,
    );
    let fields = [GpeoplePersonField::EmailAddresses];
    let params = GpeopleOtherContactListParams {
        request_sync_token: true,
        ..Default::default()
    };
    let (request, ret) = exchange(
        gpeople_other_contact_list(IO, &auth(), &fields, &params),
        &response,
    );
    let out = ret.unwrap();

    assert_eq!(out.other_contacts.len(), 1);
    assert_eq!(
        out.other_contacts[0].email_addresses[0].value.as_deref(),
        Some("jane@example.com")
    );

    assert!(
        request.starts_with("GET /v1/otherContacts?readMask=emailAddresses"),
        "got: {request}"
    );
}

#[test]
fn copies_other_contact() {
    let response = json_response("200 OK", r#"{"resourceName":"people/c9","etag":"tag-1"}"#);
    let fields = [
        GpeoplePersonField::Names,
        GpeoplePersonField::EmailAddresses,
    ];
    let (request, ret) = exchange(
        gpeople_other_contact_copy(IO, &auth(), "otherContacts/o1", &fields, &[], &[]),
        &response,
    );

    assert_eq!(ret.unwrap().resource_name, "people/c9");

    assert!(
        request.starts_with("POST /v1/otherContacts/o1:copyOtherContactToMyContactsGroup"),
        "got: {request}"
    );
    assert!(
        request.contains(r#""copyMask":"names,emailAddresses""#),
        "got: {request}"
    );
}

#[test]
fn a_resource_name_adds_no_query() {
    let name = "contactGroups/abc?deleteContacts=true";
    let (request, _) = exchange(
        gpeople_contact_group_delete(IO, &auth(), name, false),
        &empty_response("200 OK"),
    );

    assert!(
        request.starts_with("DELETE /v1/contactGroups/abc%3FdeleteContacts=true HTTP/1.1\r\n"),
        "got: {request}"
    );
}

#[test]
fn a_resource_id_is_one_path_segment() {
    let auth = auth();
    let fields = [GpeoplePersonField::Names];
    let id = "x?a=1#b/../c\\d";
    let segment = "x%3Fa=1%23b%2F..%2Fc%5Cd";

    let person_name = format!("people/{id}");
    let person = GpeoplePerson {
        resource_name: person_name.clone(),
        ..Default::default()
    };
    let group_name = format!("contactGroups/{id}");
    let group = GpeopleContactGroup {
        resource_name: group_name.clone(),
        ..Default::default()
    };
    let other_name = format!("otherContacts/{id}");
    let members = ["people/c1".to_string()];

    let paths = [
        request_path(gpeople_person_get(IO, &auth, &person_name, &fields, &[])),
        request_path(gpeople_contact_update(
            IO,
            &auth,
            &person,
            &fields,
            &[],
            &[],
        )),
        request_path(gpeople_contact_delete(IO, &auth, &person_name)),
        request_path(gpeople_contact_photo_update(
            IO,
            &auth,
            &person_name,
            &[1],
            &[],
            &[],
        )),
        request_path(gpeople_contact_photo_delete(
            IO,
            &auth,
            &person_name,
            &[],
            &[],
        )),
        request_path(gpeople_contact_group_get(IO, &auth, &group_name, None, &[])),
        request_path(gpeople_contact_group_update(IO, &auth, &group, &[], &[])),
        request_path(gpeople_contact_group_delete(IO, &auth, &group_name, false)),
        request_path(gpeople_contact_group_member_modify(
            IO,
            &auth,
            &group_name,
            &members,
            &[],
        )),
        request_path(gpeople_other_contact_copy(
            IO,
            &auth,
            &other_name,
            &fields,
            &[],
            &[],
        )),
    ];

    assert_eq!(
        paths,
        [
            format!("GET /v1/people/{segment}"),
            format!("PATCH /v1/people/{segment}:updateContact"),
            format!("DELETE /v1/people/{segment}:deleteContact"),
            format!("PATCH /v1/people/{segment}:updateContactPhoto"),
            format!("DELETE /v1/people/{segment}:deleteContactPhoto"),
            format!("GET /v1/contactGroups/{segment}"),
            format!("PUT /v1/contactGroups/{segment}"),
            format!("DELETE /v1/contactGroups/{segment}"),
            format!("POST /v1/contactGroups/{segment}/members:modify"),
            format!("POST /v1/otherContacts/{segment}:copyOtherContactToMyContactsGroup"),
        ]
    );
}

#[test]
fn rejects_a_resource_name_outside_its_collection() {
    let names = [
        "c1",
        "people",
        "people/",
        "people/.",
        "people/..",
        "../people/c1",
        "/people/c1",
        "//evil.example/people/c1",
        "https://evil.example/v1/people/c1",
        "peoplex/c1",
        "contactGroups/abc",
    ];

    for name in names {
        let output = refused(gpeople_contact_delete(IO, &auth(), name));
        assert!(is_invalid(output), "accepted {name:?}");
    }

    let output = refused(gpeople_contact_group_delete(IO, &auth(), "people/c1", true));
    assert!(is_invalid(output));

    let fields = [GpeoplePersonField::Names];
    let output = refused(gpeople_other_contact_copy(
        IO,
        &auth(),
        "people/c1",
        &fields,
        &[],
        &[],
    ));
    assert!(is_invalid(output));
}

#[test]
fn rejects_a_resource_id_holding_a_tab_or_a_line_break() {
    let fields = [GpeoplePersonField::Names];

    for name in ["people/.\t.", "people/\n..", "people/c\r1", "people/c1\n"] {
        let output = refused(gpeople_person_get(IO, &auth(), name, &fields, &[]));
        assert!(is_invalid(output), "accepted {name:?}");
    }

    let output = refused(gpeople_contact_group_delete(
        IO,
        &auth(),
        "contactGroups/.\t.",
        true,
    ));
    assert!(is_invalid(output));
}

#[test]
fn an_unknown_group_type_does_not_fail_the_listing() {
    let response = json_response(
        "200 OK",
        r#"{"contactGroups":[{"resourceName":"contactGroups/abc","groupType":"FUTURE_GROUP","name":"Friends"}]}"#,
    );
    let params = GpeopleContactGroupListParams::default();
    let (_, ret) = exchange(
        gpeople_contact_group_list(IO, &auth(), &[], &params),
        &response,
    );

    let page = ret.unwrap();
    let group = &page.contact_groups[0];
    assert_eq!(group.name.as_deref(), Some("Friends"));
    assert_eq!(group.group_type, Some(GpeopleContactGroupType::Unknown));

    let (request, _) = exchange(
        gpeople_contact_group_update(IO, &auth(), group, &[], &[]),
        &empty_response("200 OK"),
    );
    assert!(!request.contains("groupType"), "got: {request}");
}

#[test]
fn an_unknown_enum_value_is_never_written_back() {
    let person: GpeoplePerson = from_str(FUTURE_PERSON).unwrap();
    let fields = [GpeoplePersonField::Nicknames];
    let (request, _) = exchange(
        gpeople_contact_update(IO, &auth(), &person, &fields, &[], &[]),
        &empty_response("200 OK"),
    );

    assert!(
        request.contains(r#""nicknames":[{"value":"Janie"}]"#),
        "got: {request}"
    );
    assert!(
        request.contains(r#""biographies":[{"value":"a note"}]"#),
        "got: {request}"
    );
    assert!(!request.contains("FUTURE"), "got: {request}");
    assert!(
        !request.to_lowercase().contains("unknown"),
        "got: {request}"
    );
}

#[test]
fn surfaces_api_errors() {
    let response = json_response(
        "403 Forbidden",
        r#"{"error":{"code":403,"message":"insufficient permissions"}}"#,
    );
    let fields = [GpeoplePersonField::Names];
    let params = GpeopleConnectionListParams::default();
    let (_, ret) = exchange(
        gpeople_connection_list(IO, &auth(), &fields, &params),
        &response,
    );

    match ret.unwrap_err() {
        GpeopleSendError::Api(err) => {
            assert_eq!(err.status, 403);
            assert_eq!(err.message, "insufficient permissions");
        }
        err => panic!("unexpected error: {err}"),
    }
}

/// A 5xx may follow a write that landed: only a safe method is worth
/// sending again on it, while a rate limit is worth it for any method.
#[test]
fn a_5xx_is_worth_sending_again_only_to_a_safe_method() {
    let unavailable = || {
        json_response(
            "503 Service Unavailable",
            r#"{"error":{"code":503,"message":"backend error"}}"#,
        )
    };
    let fields = [GpeoplePersonField::Names];

    let (_, ret) = exchange(
        gpeople_person_get(IO, &auth(), "people/me", &fields, &[]),
        &unavailable(),
    );
    let err = ret.unwrap_err();
    assert_eq!(err.api().unwrap().method, "GET");
    assert!(err.is_retryable());

    let (_, ret) = exchange(
        gpeople_contact_delete(IO, &auth(), "people/c1"),
        &unavailable(),
    );
    let err = ret.unwrap_err();
    assert_eq!(err.api().unwrap().method, "DELETE");
    assert!(!err.is_retryable());

    let throttled = json_response(
        "429 Too Many Requests",
        r#"{"error":{"code":429,"message":"slow down","status":"RESOURCE_EXHAUSTED"}}"#,
    );
    let (_, ret) = exchange(gpeople_contact_delete(IO, &auth(), "people/c1"), &throttled);
    assert!(ret.unwrap_err().is_retryable());

    let parsed = GpeopleApiError::parse(503, b"");
    assert!(parsed.method.is_empty());
    assert!(!parsed.is_retryable());
}

/// The whole request line of a listing: `None` and the false flag
/// vanish, the slice gives one repeated key per element, the keys come
/// from the serde renames. A listing with nothing set keeps its `?`.
#[test]
fn writes_the_whole_query_of_a_listing() {
    let params = GpeopleConnectionListParams {
        page_size: Some(10),
        page_token: None,
        request_sync_token: false,
        sync_token: Some("sync-1"),
        sort_order: None,
        sources: &[
            GpeopleReadSourceType::ReadSourceTypeContact,
            GpeopleReadSourceType::ReadSourceTypeProfile,
        ],
    };
    let fields = [
        GpeoplePersonField::Names,
        GpeoplePersonField::EmailAddresses,
    ];
    let (request, ret) = exchange(
        gpeople_connection_list(IO, &auth(), &fields, &params),
        &json_response("200 OK", "{}"),
    );

    ret.unwrap();

    assert_eq!(
        request_line(&request),
        "GET /v1/people/me/connections?personFields=names%2CemailAddresses&pageSize=10&syncToken=sync-1&sources=READ_SOURCE_TYPE_CONTACT&sources=READ_SOURCE_TYPE_PROFILE"
    );

    let (request, ret) = exchange(
        gpeople_contact_group_list(IO, &auth(), &[], &Default::default()),
        &json_response("200 OK", "{}"),
    );

    ret.unwrap();

    assert_eq!(request_line(&request), "GET /v1/contactGroups?");
}
