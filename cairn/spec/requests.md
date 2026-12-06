---
cairn: spec
capability: requests
status: current
---

# Requests

How the coroutines build the People REST requests they send.

### Requirement: A resource name stays in its collection

A coroutine addressing one person, contact group or other contact SHALL accept only a resource name `<collection>/<id>`, the collection being the one its method serves (`people`, `contactGroups` or `otherContacts`) and the id being neither empty, `.` nor `..`, and holding no tab and no line break. Any other name SHALL fail with `GpeopleSendError::InvalidRequest` before any request is asked.

#### Scenario: A bare id

- **WHEN** `gpeople_contact_delete` runs for `c1`
- **THEN** it fails with `InvalidRequest`, having asked nothing

#### Scenario: Another collection

- **WHEN** `gpeople_contact_group_delete` runs for `people/c1`
- **THEN** it fails with `InvalidRequest`, having asked nothing

#### Scenario: A dot segment hidden by a tab

- **WHEN** `gpeople_person_get` runs for `people/.`, a tab, `.`
- **THEN** it fails with `InvalidRequest`, having asked nothing

### Requirement: A resource id is one path segment

The id of a resource name SHALL be percent-encoded as a single path segment under `GPEOPLE_API_BASE`, the method suffix (`:deleteContact`, `/members:modify`) following it. An id holding `/`, `?`, `#` or `\` SHALL reach the resource it names verbatim, never another path, a query or a fragment.

#### Scenario: A group name carrying a query

- **WHEN** `gpeople_contact_group_delete` runs for `contactGroups/abc?deleteContacts=true` with `delete_contacts` false
- **THEN** its request line is `DELETE /v1/contactGroups/abc%3FdeleteContacts=true HTTP/1.1`

#### Scenario: A person name carrying a fragment

- **WHEN** `gpeople_contact_delete` runs for `people/c1#x`
- **THEN** its request path is `/v1/people/c1%23x:deleteContact`

### Requirement: A request that would split is never written

An `Authorization` value holding a control character (CR, LF, NUL, tab and DEL included) SHALL be refused with `GpeopleSendError::InvalidRequest` where the request is built, before anything is asked; the error SHALL name the header and never its value. A method, a content type or a header name that would split the request, refused by the host's serialiser (io-http's `Http11SendError::InvalidRequest`), SHALL fail with `GpeopleSendError::InvalidRequest` too, io-http's layer writing no byte of it.

#### Scenario: A token holding a line break

- **WHEN** `gpeople_contact_delete` runs with the `Authorization` value `Bearer fake-token`, CR, LF, `X-Injected: 1`
- **THEN** it completes with `InvalidRequest` naming `Authorization`, without quoting the token, having asked nothing

#### Scenario: A method that is not a token

- **WHEN** `gpeople_send` runs inside io-http's layer with a request whose method is `GE T`
- **THEN** it completes with `InvalidRequest` and the layer wrote no byte

### Requirement: Every method is an async fn asking HttpSend

Every coroutine SHALL be a plain `async fn` on io-free taking `Io<V>`, the `Authorization` header value as a `&SecretString`, then the method's own arguments, and SHALL bound its vocabulary by `Yields<HttpSend>` only, so that a host answers it with io-http's layer or with an HTTP stack of its own. Every call SHALL go through one exchange, `gpeople_send`, asking one `HttpSend` with the default `NetProfile`; a coroutine failing before its request (an argument refused, a resource name outside its collection, a body that does not serialise, a credential refused) SHALL ask nothing. No output SHALL carry `keep_alive`: connections are the host's.

#### Scenario: A platform HTTP stack

- GIVEN a host answering `HttpSend` with its own stack
- WHEN `gpeople_connection_list` runs
- THEN the host receives one `GET /v1/people/me/connections`, with the default profile, and the coroutine completes with the page it answered, no network request asked

### Requirement: Names take a singular target

Coroutines SHALL be named `gpeople_<target>_<verb>` with a singular target (`gpeople_connection_list`, `gpeople_contact_search`, `gpeople_other_contact_list`), a batch method keeping its REST batch verb after the target (`gpeople_contact_batch_create` for `people.batchCreateContacts`, `gpeople_person_batch_get` for `people.getBatchGet`), `contactGroups.members.modify` being `gpeople_contact_group_member_modify`, and the directory methods `gpeople_directory_list` and `gpeople_directory_search`. Their `Params` and `Response` companions SHALL take the name of their function (`GpeopleConnectionListParams`, `GpeopleContactBatchCreateResponse`), a response several functions share taking the name of what they do (`GpeopleSearchResponse`, answering `gpeople_contact_search` and `gpeople_other_contact_search`). The resource types keep the names the reference gives them (`GpeoplePerson`, `GpeopleContactGroup`).

### Requirement: One method, one exchange

Each method SHALL be one coroutine asking one `HttpSend` to `https://people.googleapis.com/v1/`, authorized by the `Authorization` value it is given and accepting JSON, and completing with the parsed 2xx JSON body, the error envelope as `GpeopleSendError::Api`, or `UnexpectedRedirect` carrying the URL a 301, 302, 303, 307 or 308 names, which is never followed. Any other 3xx, one without a usable location included, SHALL fail as its status, `Api`, none of them redirecting (io-http's `HttpRedirect`). The message and the `Debug` of `UnexpectedRedirect` SHALL print the URL through io-http's `HttpUrlLog`.

#### Scenario: A redirect carrying a token

- GIVEN a server answering 302 to `https://alice:hunter2@other.example.com/v1/?token=s3cr3t`
- WHEN `gpeople_send` reads it
- THEN it fails with `UnexpectedRedirect` holding that URL, asks the host no decision, and its message and its `Debug` show `https://[REDACTED]@other.example.com/v1/?token=[REDACTED]`

### Requirement: The trace log redacts the URL

The exchange SHALL log the request URL through io-http's `HttpUrlLog`: its userinfo marked `[REDACTED]@`, each query value redacted behind its key, no fragment. The list and search coroutines SHALL trace their params and queries at start, page and sync tokens included: the URL redaction does not cover them.

### Requirement: Request bodies are never logged

No coroutine SHALL log the person, the persons, the contact group or the photo it sends, at any level; it MAY log their resource names and the masks. The person, the persons or the contact group the server returns SHALL be traced with the parsed response at completion.
