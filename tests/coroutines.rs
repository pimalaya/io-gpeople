//! # Coroutines
//!
//! Offline coverage of the coroutines: each one runs inside io-http's
//! real layer over a canned response, so that the assertions hold on the
//! exact bytes a host writes.

mod scripted;

use core::error::Error;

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
            GpeopleAgeRange, GpeopleContentType, GpeopleMiscKeywordType, GpeopleName,
            GpeopleNicknameType, GpeopleObjectType, GpeoplePerson, GpeoplePersonField,
            GpeopleReadSourceType, GpeopleSourceType,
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
    send::{GpeopleApiError, GpeopleSendError, gpeople_api_url, parse_api_error, to_field_mask},
};
use io_http::rfc3986::query::{
    HttpQuerySerializeError, http_query_field_serialize, http_query_serialize,
};
use secrecy::SecretString;
use serde::Serialize;
use url::Url;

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

/// The token is refused where the request is built: the coroutine asks
/// nothing, so no byte of it reaches a host, and the error names the
/// header, never its value.
#[test]
fn a_token_holding_a_line_break_never_reaches_the_wire() {
    let auth = SecretString::from("Bearer fake-token\r\nX-Injected: 1");
    let output = refused(gpeople_contact_delete(IO, &auth, "people/c1"));

    let Some(Err(GpeopleSendError::InvalidRequest(reason))) = output else {
        panic!("expected an invalid request, got {output:?}");
    };

    assert!(reason.contains("Authorization"), "{reason}");
    assert!(!reason.contains("fake-token"), "{reason}");
}

#[test]
fn an_unknown_enum_value_does_not_fail_the_page() {
    let body = format!(r#"{{"connections":[{FUTURE_PERSON}],"totalItems":1}}"#);
    let response = json_response("200 OK", &body);
    let fields = [GpeoplePersonField::Names];
    let params = GpeopleConnectionListParams::default();
    let (_, ret) = exchange(
        gpeople_connection_list(IO, &auth(), &fields, &params),
        &response,
    );

    let page = ret.unwrap();
    let person = &page.connections[0];
    assert_eq!(person.names[0].display_name.as_deref(), Some("Jane Doe"));
    assert_eq!(person.nicknames[0].value.as_deref(), Some("Janie"));
    assert_eq!(person.biographies[0].value.as_deref(), Some("a note"));
    assert_eq!(person.misc_keywords[0].value.as_deref(), Some("vip"));

    let metadata = person.metadata.as_ref().unwrap();
    assert_eq!(metadata.object_type, Some(GpeopleObjectType::Unknown));
    assert_eq!(
        metadata.sources[0].source_type,
        Some(GpeopleSourceType::Unknown)
    );

    let source = person.names[0].metadata.as_ref().unwrap().source.as_ref();
    let source = source.unwrap();
    assert_eq!(source.source_type, Some(GpeopleSourceType::Unknown));
    assert_eq!(
        source.profile_metadata.as_ref().unwrap().object_type,
        Some(GpeopleObjectType::Unknown)
    );

    assert_eq!(
        person.nicknames[0].nickname_type,
        Some(GpeopleNicknameType::Unknown)
    );
    assert_eq!(
        person.biographies[0].content_type,
        Some(GpeopleContentType::Unknown)
    );
    assert_eq!(
        person.misc_keywords[0].keyword_type,
        Some(GpeopleMiscKeywordType::Unknown)
    );
    assert_eq!(
        person.age_ranges[0].age_range,
        Some(GpeopleAgeRange::Unknown)
    );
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
fn a_negative_total_reads_as_unknown() {
    let response = json_response(
        "200 OK",
        r#"{"contactGroups":[{"resourceName":"contactGroups/abc","name":"Friends"}],"nextSyncToken":"sync-2","totalItems":-1}"#,
    );
    let params = GpeopleContactGroupListParams {
        sync_token: Some("sync-1"),
        ..Default::default()
    };
    let (_, ret) = exchange(
        gpeople_contact_group_list(IO, &auth(), &[], &params),
        &response,
    );
    let page = ret.unwrap();
    assert_eq!(page.contact_groups.len(), 1);
    assert_eq!(page.next_sync_token.as_deref(), Some("sync-2"));
    assert_eq!(page.total_items, None);

    let fields = [GpeoplePersonField::Names];
    let response = json_response(
        "200 OK",
        r#"{"connections":[{"resourceName":"people/c1"}],"nextSyncToken":"sync-2","totalItems":-1}"#,
    );
    let params = GpeopleConnectionListParams {
        sync_token: Some("sync-1"),
        ..Default::default()
    };
    let (_, ret) = exchange(
        gpeople_connection_list(IO, &auth(), &fields, &params),
        &response,
    );
    let page = ret.unwrap();
    assert_eq!(page.connections.len(), 1);
    assert_eq!(page.total_items, None);

    let response = json_response("200 OK", r#"{"connections":[],"totalItems":3}"#);
    let params = GpeopleConnectionListParams::default();
    let (_, ret) = exchange(
        gpeople_connection_list(IO, &auth(), &fields, &params),
        &response,
    );
    assert_eq!(ret.unwrap().total_items, Some(3));
}

#[test]
fn an_unknown_enum_value_is_never_written_back() {
    let person: GpeoplePerson = serde_json::from_str(FUTURE_PERSON).unwrap();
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
fn an_empty_success_body_reads_as_an_empty_object() {
    let (_, ret) = exchange(
        gpeople_contact_photo_delete(IO, &auth(), "people/c1", &[], &[]),
        &empty_response("200 OK"),
    );
    assert_eq!(ret.unwrap().person, None);

    let (_, ret) = exchange(
        gpeople_contact_delete(IO, &auth(), "people/c1"),
        &empty_response("204 No Content"),
    );
    ret.unwrap();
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

/// The answer People gives a sync token older than seven days, the older
/// answer (a bare 410), and another 400 that is no expired token,
/// whatever its text.
#[test]
fn an_expired_sync_token_is_told_by_its_code() {
    let response = json_response(
        "400 Bad Request",
        r#"{"error":{"code":400,"message":"Sync token is expired. Clear local cache and retry call without the sync token.","status":"FAILED_PRECONDITION","details":[{"@type":"type.googleapis.com/google.rpc.ErrorInfo","reason":"EXPIRED_SYNC_TOKEN","domain":"people.googleapis.com"}]}}"#,
    );
    let fields = [GpeoplePersonField::Names];
    let params = GpeopleConnectionListParams {
        sync_token: Some("old"),
        ..Default::default()
    };
    let (_, ret) = exchange(
        gpeople_connection_list(IO, &auth(), &fields, &params),
        &response,
    );
    let err = ret.unwrap_err();

    assert!(err.is_sync_token_expired());
    let api = err.api().unwrap();
    assert_eq!(api.status, 400);
    assert_eq!(api.google_status.as_deref(), Some("FAILED_PRECONDITION"));
    assert_eq!(api.detail_reasons, ["EXPIRED_SYNC_TOKEN"]);
    assert!(!err.is_retryable());

    let gone = GpeopleApiError::parse(410, br#"{"error":{"code":410,"message":"Gone"}}"#);
    assert!(gone.is_sync_token_expired());

    let other = GpeopleApiError::parse(
        400,
        br#"{"error":{"code":400,"message":"Sync token is expired","status":"INVALID_ARGUMENT"}}"#,
    );
    assert!(!other.is_sync_token_expired());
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

#[test]
fn rate_limits_are_told_by_their_codes() {
    let minute = GpeopleApiError::parse(
        403,
        br#"{"error":{"code":403,"message":"Quota exceeded for quota metric 'Read requests' and limit 'Read requests per minute per user'","errors":[{"reason":"rateLimitExceeded"}],"status":"PERMISSION_DENIED","details":[{"reason":"RATE_LIMIT_EXCEEDED"}]}}"#,
    );
    assert!(minute.is_rate_limited());
    assert!(minute.is_retryable());
    assert_eq!(minute.reasons, ["rateLimitExceeded"]);

    let exhausted = GpeopleApiError::parse(
        429,
        br#"{"error":{"code":429,"message":"slow down","status":"RESOURCE_EXHAUSTED"}}"#,
    );
    assert!(exhausted.is_rate_limited());

    let daily = GpeopleApiError::parse(
        403,
        br#"{"error":{"code":403,"message":"daily","errors":[{"reason":"dailyLimitExceeded"}]}}"#,
    );
    assert!(!daily.is_rate_limited());
    assert!(!daily.is_retryable());

    let gone = GpeopleApiError::parse(404, b"<title>Not Found</title>");
    assert!(gone.is_not_found());
    assert_eq!(gone.message, "Not Found");
}

#[test]
fn parses_error_envelope() {
    let (status, message) =
        parse_api_error(400, br#"{"error":{"code":401,"message":"bad token"}}"#);
    assert_eq!(status, 401);
    assert_eq!(message, "bad token");
}

#[test]
fn falls_back_when_message_missing() {
    let (status, message) = parse_api_error(403, br#"{"error":{"code":403}}"#);
    assert_eq!(status, 403);
    assert_eq!(message, "unknown People API error");
}

#[test]
fn handles_non_json_error_body() {
    let (status, message) = parse_api_error(502, b"upstream failure");
    assert_eq!(status, 502);
    assert_eq!(message, "upstream failure");
}

/// Google answers some 404s with a whole page: its title is the one part
/// worth showing. Without a title, the markup is stripped and collapsed.
#[test]
fn summarizes_an_html_error_body() {
    let html = b"<!DOCTYPE html>\n<html lang=en>\n  <title>Error 404 (Not Found)!!1</title>\n  <p>The requested URL was not found on this server.</p>\n</html>";
    let (status, message) = parse_api_error(404, html);
    assert_eq!(status, 404);
    assert_eq!(message, "Error 404 (Not Found)!!1");

    let (_, message) = parse_api_error(500, b"<div>\n  boom  </div>\n<p>twice</p>");
    assert_eq!(message, "boom twice");

    let (_, message) = parse_api_error(500, b"   \n  ");
    assert_eq!(message, "unknown People API error");
}

#[test]
fn joins_field_masks() {
    assert_eq!(
        to_field_mask(&[
            GpeoplePersonField::Names,
            GpeoplePersonField::EmailAddresses
        ])
        .unwrap(),
        "names,emailAddresses"
    );
    assert_eq!(to_field_mask::<GpeoplePersonField>(&[]).unwrap(), "");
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

/// The request carries the credential as given, and the host of the
/// API, which the host's serialiser writes from the URL.
#[test]
fn authorizes_every_request() {
    let fields = [GpeoplePersonField::Names];
    let (request, ret) = exchange(
        gpeople_person_get(IO, &auth(), "people/me", &fields, &[]),
        &json_response("200 OK", "{}"),
    );

    ret.unwrap();

    assert!(
        request.contains("Authorization: Bearer fake-token\r\n"),
        "got: {request}"
    );
    assert!(
        request.contains("Accept: application/json\r\n"),
        "got: {request}"
    );
    assert!(
        request.contains("host: people.googleapis.com\r\n"),
        "got: {request}"
    );
}

/// A redirect fails the method with the URL it names, the one request
/// written; the next one is never sent.
#[test]
fn refuses_to_follow_a_redirect() {
    let location = "https://evil.example/v1/people/me";
    let reply = http_response("302 Found", &[("Location", location)], "");
    let fields = [GpeoplePersonField::Names];
    let (output, written) = layered(
        gpeople_person_get(IO, &auth(), "people/me", &fields, &[]),
        &[&reply],
    );

    let written = String::from_utf8_lossy(&written);
    assert_eq!(written.matches("HTTP/1.1\r\n").count(), 1, "{written}");
    assert!(
        matches!(&output, Err(GpeopleSendError::UnexpectedRedirect(url)) if url.as_str() == location),
        "{output:?}"
    );
}

/// A method that is not a token never reaches the wire: the layer's
/// serialiser refuses it, and the exchange reads the refusal as an
/// invalid request.
#[test]
fn refuses_a_method_that_is_not_a_token() {
    use io_gpeople::v1::send::{gpeople_api_url, gpeople_request, gpeople_send};

    let url = gpeople_api_url(&["people", "me"]).unwrap();
    let request = gpeople_request(&auth(), "GE T", url).unwrap();
    let (output, written) = layered(
        gpeople_send::<_, serde_json::Value>(IO, request),
        &[&json_response("200 OK", "{}")],
    );

    assert!(written.is_empty(), "wrote {written:?}");
    assert!(
        matches!(output, Err(GpeopleSendError::InvalidRequest(_))),
        "{output:?}"
    );
}

/// No parameter of the crate holds a value the serializer refuses, so
/// the refusal is provoked on the lines every call taking parameters
/// builds its URL with: a struct of them, a single one, a field mask.
#[test]
fn refuses_a_parameter_the_query_cannot_carry() {
    #[derive(Serialize)]
    struct Params {
        pair: (u32, u32),
    }

    fn list_url(params: &Params) -> Result<Url, GpeopleSendError> {
        let mut url = gpeople_api_url(&["contactGroups"])?;
        url.query_pairs_mut()
            .extend_pairs(http_query_serialize(params)?);
        Ok(url)
    }

    fn field_url(sources: &[(u32, u32)]) -> Result<Url, GpeopleSendError> {
        let mut url = gpeople_api_url(&["people", "c1"])?;
        url.query_pairs_mut()
            .extend_pairs(http_query_field_serialize("sources", sources)?);
        Ok(url)
    }

    fn mask_url(person_fields: &[(u32, u32)]) -> Result<Url, GpeopleSendError> {
        let mut url = gpeople_api_url(&["people", "c1"])?;
        url.query_pairs_mut()
            .append_pair("personFields", &to_field_mask(person_fields)?);
        Ok(url)
    }

    let cause = HttpQuerySerializeError::UnsupportedShape;
    let refused = [
        list_url(&Params { pair: (1, 2) }),
        field_url(&[(1, 2)]),
        mask_url(&[(1, 2)]),
    ];

    for ret in refused {
        let err = ret.unwrap_err();

        assert!(
            matches!(&err, GpeopleSendError::InvalidRequest(_)),
            "got: {err:?}"
        );
        assert_eq!(err.to_string(), format!("Invalid People request: {cause}"));
        assert!(err.source().is_none());
    }
}
