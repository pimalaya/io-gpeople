//! # Commands
//!
//! The commands of `GpeopleRun` and `GpeopleRunAsync` on test catalogues
//! over a canned net module: what they write, the session lent from
//! command to command, and how their errors read.

mod scripted;

use core::{
    error::Error,
    future::Future,
    pin::pin,
    task::{Context, Poll, Waker},
};

use io_free::{
    net::{NetError, connect::NetProfile},
    run::Run,
};
use io_gpeople::v1::{
    client::{GpeopleRun, GpeopleRunAsync, GpeopleSession},
    rest::{
        contact_groups::{get::gpeople_contact_group_get, list::gpeople_contact_group_list},
        other_contacts::search::gpeople_other_contact_search,
        people::{
            GpeoplePersonField, delete_contact::gpeople_contact_delete, get::gpeople_person_get,
        },
    },
    send::{GpeopleSendError, gpeople_api_url, gpeople_request, gpeople_send},
};
use io_http::{coroutine::HttpSendError, rfc9112::send::Http11SendError};

use crate::scripted::*;

const NAMES: &[GpeoplePersonField] = &[GpeoplePersonField::Names];

const PERSON: &str = r#"{"resourceName":"people/c1"}"#;

fn session() -> GpeopleSession {
    let mut session = GpeopleSession::new(auth());
    session.layer.probe = false;
    session
}

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut cx = Context::from_waker(Waker::noop());

    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut cx) {
            return output;
        }
    }
}

fn assert_send<T: Send>(_: T) {}

/// A command runs its coroutine on the catalogue, with the credential of
/// the session.
#[test]
fn a_command_writes_the_session_credential() {
    let mut app = blocking::App::new(&());
    app.modules
        .net
        .responses
        .push_back(json_response("200 OK", PERSON));
    let mut session = session();

    let person = app
        .gpeople_person_get(&mut session, "people/c1", NAMES, &[])
        .unwrap();
    assert_eq!(person.resource_name, "people/c1");

    let written = String::from_utf8(app.modules.net.written).unwrap();
    let head = "GET /v1/people/c1?personFields=names HTTP/1.1\r\n";
    assert!(written.starts_with(head), "{written}");
    assert!(
        written.contains("Authorization: Bearer fake-token\r\n"),
        "{written}"
    );
}

/// The session keeps its connection alive from command to command.
#[test]
fn commands_lent_one_session_share_its_connection() {
    let mut app = blocking::App::new(&());
    app.modules.net.responses.extend([
        json_response("200 OK", PERSON),
        json_response("200 OK", PERSON),
    ]);
    let mut session = session();

    app.gpeople_person_get(&mut session, "people/c1", NAMES, &[])
        .unwrap();
    app.gpeople_person_get(&mut session, "people/c1", NAMES, &[])
        .unwrap();

    assert_eq!(app.modules.net.connects.len(), 1);
    assert_eq!(split_requests(&app.modules.net.written).len(), 2);
}

/// Every request connects with the session's profile, whatever profile
/// its coroutine asked.
#[test]
fn a_command_connects_with_the_session_profile() {
    let mut app = blocking::App::new(&());
    app.modules
        .net
        .responses
        .push_back(json_response("200 OK", PERSON));
    let mut session = session();
    session.profile = NetProfile(3);

    app.gpeople_person_get(&mut session, "people/c1", NAMES, &[])
        .unwrap();

    let [connect] = app.modules.net.connects.try_into().unwrap();
    assert_eq!(connect.profile, NetProfile(3));
}

/// An argument refused before the request fails the command without
/// opening anything.
#[test]
fn a_refused_argument_opens_nothing() {
    let mut app = blocking::App::new(&());
    let mut session = session();

    let err = app.gpeople_contact_delete(&mut session, "c1").unwrap_err();

    assert!(
        matches!(err, GpeopleSendError::InvalidRequest(_)),
        "{err:?}"
    );
    assert!(app.modules.net.connects.is_empty());
}

/// A network failing under a command reads as an exchange failure, which
/// a caller tells from a refusal of the API.
#[test]
fn surfaces_a_stream_failure() {
    let mut app = blocking::App::new(&());
    app.modules.net.failing = true;
    let mut session = session();

    let err = app
        .gpeople_person_get(&mut session, "people/me", NAMES, &[])
        .unwrap_err();

    assert!(
        matches!(err.http_send_error(), Some(HttpSendError::Net(_))),
        "got: {err:?}"
    );
}

/// A request no command covers runs through the session, its
/// credential the one the caller put in it.
#[test]
fn a_raw_request_runs_through_the_session() {
    let mut app = blocking::App::new(&());
    app.modules
        .net
        .responses
        .push_back(json_response("200 OK", r#"{"resourceName":"people/me"}"#));
    let mut session = session();
    let url = gpeople_api_url(&["people", "me"]).unwrap();

    let me = app.run(|io| {
        session.run(io, async move |http, auth| {
            let request = gpeople_request(auth, "GET", url)?;
            gpeople_send::<_, serde_json::Value>(http, request).await
        })
    });

    let me = me.unwrap();
    assert_eq!(me, serde_json::json!({ "resourceName": "people/me" }));

    let written = String::from_utf8(app.modules.net.written).unwrap();
    assert!(
        written.starts_with("GET /v1/people/me HTTP/1.1\r\n"),
        "{written}"
    );
}

#[test]
fn a_command_runs_on_an_async_catalogue() {
    let mut app = futures::App::new(&());
    app.modules
        .net
        .responses
        .push_back(json_response("200 OK", PERSON));
    let mut session = session();

    let person = app.gpeople_person_get(&mut session, "people/c1", NAMES, &[]);
    let person = block_on(person).unwrap();

    assert_eq!(person.resource_name, "people/c1");
}

/// The futures of the async commands move onto a spawned task.
#[test]
fn async_commands_are_send() {
    let mut app = futures::App::new(&());
    let mut session = session();
    let person = Default::default();
    let names = vec![String::from("people/c1")];

    assert_send(app.gpeople_connection_list(&mut session, NAMES, &Default::default()));
    assert_send(app.gpeople_contact_update(&mut session, &person, NAMES, NAMES, &[]));
    assert_send(app.gpeople_contact_photo_update(&mut session, "people/c1", &[1], NAMES, &[]));
    assert_send(app.gpeople_contact_group_member_modify(
        &mut session,
        "contactGroups/a",
        &names,
        &[],
    ));
    assert_send(app.gpeople_directory_search(&mut session, "a", NAMES, &[], &Default::default()));
}

/// The `Debug` of a session shows no credential.
#[test]
fn session_debug_hides_its_credential() {
    let debug = format!("{:?}", session());

    assert!(debug.contains("GpeopleSession"), "got: {debug}");
    assert!(!debug.contains("fake-token"), "got: {debug}");
}

/// The same network failure reads the same whatever the coroutine, and a
/// failure of the People API's own reads as none.
#[test]
fn http_send_error_tells_the_network_from_a_refusal() {
    let auth = auth();

    let connect = fail(HttpSendError::Connect(NetError::TimedOut));
    let params = Default::default();
    let list = gpeople_contact_group_list(IO, &auth, &[], &params);
    let err = script(list, vec![connect]).output.unwrap_err();
    assert!(
        matches!(err.http_send_error(), Some(HttpSendError::Connect(_))),
        "{err:?}"
    );

    let lost = fail(HttpSendError::Net(NetError::Eof));
    let delete = gpeople_contact_delete(IO, &auth, "people/c1");
    let err = script(delete, vec![lost]).output.unwrap_err();
    assert!(
        matches!(err.http_send_error(), Some(HttpSendError::Net(_))),
        "{err:?}"
    );

    let cut = fail(HttpSendError::Send(Http11SendError::Eof));
    let search = gpeople_other_contact_search(IO, &auth, "jane", NAMES, None);
    let err = script(search, vec![cut]).output.unwrap_err();
    assert!(
        matches!(err.http_send_error(), Some(HttpSendError::Send(_))),
        "{err:?}"
    );

    let refused = fail(HttpSendError::UrlMissingHost);
    let get = gpeople_person_get(IO, &auth, "people/me", NAMES, &[]);
    let err = script(get, vec![refused]).output.unwrap_err();
    assert!(err.http_send_error().is_none(), "{err:?}");

    let get = gpeople_contact_group_get(IO, &auth, "contactGroups/a", None, &[]);
    let err = script(get, vec![send(403, b"")]).output.unwrap_err();
    assert!(err.http_send_error().is_none(), "{err:?}");
    assert_eq!(err.status(), Some(403), "{err:?}");
}

/// Each message of an error's chain says its own level only: none
/// repeats the message of a source below it, which a caller prints
/// by walking `source()`.
#[test]
fn no_error_message_repeats_its_source() {
    let json = || serde_json::from_str::<u8>("x").unwrap_err();
    let lost = || HttpSendError::Connect(NetError::Eof);
    let url = || url::Url::parse("no scheme").unwrap_err();

    let errors: Vec<Box<dyn Error>> = vec![
        Box::new(GpeopleSendError::Send(lost())),
        Box::new(GpeopleSendError::SerializeRequest(json())),
        Box::new(GpeopleSendError::ParseResponse(json())),
        Box::new(GpeopleSendError::ParseUrl(url())),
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
