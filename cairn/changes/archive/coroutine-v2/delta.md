---
cairn: delta
change: coroutine-v2
---

# Delta

Every requirement of cairn/spec naming a coroutine struct names its function after this change (`GpeopleContactDelete` gives `gpeople_contact_delete`, `GpeopleConnectionsList` gives `gpeople_connection_list`, `GpeopleContactGroupMembersModify` gives `gpeople_contact_group_member_modify`), and "built" reads "run", "before a request is built" reading "before any request is asked"; the blocks below rewrite each such requirement whole. cairn/spec/projection.md does not change. The client requirements open a new capability, client.

## ADDED Requirements

### Requirement: Every method is an async fn asking HttpSend (requests)
Every coroutine SHALL be a plain `async fn` on io-free taking `Io<V>`, the `Authorization` header value as a `&SecretString`, then the arguments of master's `new`, and SHALL bound its vocabulary by `Yields<HttpSend>` only, so that a host answers it with io-http's layer or with an HTTP stack of its own. Every call SHALL go through one exchange, `gpeople_send`, asking one `HttpSend` with the default `NetProfile`; a coroutine failing before its request (an argument refused, a resource name outside its collection, a body that does not serialise, a credential refused) SHALL ask nothing. No output SHALL carry `keep_alive`: connections are the host's.

#### Scenario: A platform HTTP stack
- GIVEN a host answering `HttpSend` with its own stack
- WHEN `gpeople_connection_list` runs
- THEN the host receives one `GET /v1/people/me/connections`, with the default profile, and the coroutine completes with the page it answered, no network request asked

### Requirement: Names take a singular target (requests)
Coroutines SHALL be named `gpeople_<target>_<verb>` with a singular target (`gpeople_connection_list`, `gpeople_contact_search`, `gpeople_other_contact_list`), a batch method keeping its REST batch verb after the target (`gpeople_contact_batch_create` for `people.batchCreateContacts`, `gpeople_person_batch_get` for `people.getBatchGet`), `contactGroups.members.modify` being `gpeople_contact_group_member_modify`, and the directory methods `gpeople_directory_list` and `gpeople_directory_search`. Their `Params` and `Response` companions SHALL take the name of their function (`GpeopleConnectionListParams`, `GpeopleContactBatchCreateResponse`). The resource types keep the names the reference gives them (`GpeoplePerson`, `GpeopleContactGroup`).

### Requirement: One method, one exchange (requests)
Each method SHALL be one coroutine asking one `HttpSend` to `https://people.googleapis.com/v1/`, authorized by the `Authorization` value it is given and accepting JSON, and completing with the parsed 2xx JSON body, the error envelope as `GpeopleSendError::Api`, or `UnexpectedRedirect` carrying the URL a 301, 302, 303, 307 or 308 names, which is never followed. Any other 3xx SHALL fail as its status, `Api`, none of them redirecting (io-http's `HttpRedirect`). A 3xx without a usable location already failed as `Api(status)` on master; the one change is a 300, 304, 305 or 306 carrying a location, which master failed with a bare `UnexpectedRedirect`. A message and a `Debug` of `UnexpectedRedirect` SHALL print the URL through io-http's `HttpUrlLog`.

#### Scenario: A redirect carrying a token
- GIVEN a server answering 302 to `https://alice:hunter2@other.example.com/v1/?token=s3cr3t`
- WHEN `gpeople_send` reads it
- THEN it fails with `UnexpectedRedirect` holding that URL, asks the host no decision, and its message and its `Debug` show `https://[REDACTED]@other.example.com/v1/?token=[REDACTED]`

### Requirement: The trace log leaves the query values out (requests)
The exchange SHALL log the request URL through io-http's `HttpUrlLog`: its userinfo marked `[REDACTED]@`, each query value redacted behind its key, no fragment. Master logged the whole URL. The list and search coroutines SHALL still trace their params and queries at start, page and sync tokens included, as master did: the URL redaction does not cover them.

### Requirement: Request bodies are never logged (requests)
No coroutine SHALL log the person, the persons, the contact group or the photo it sends, at any level; it MAY log their resource names and the masks. The person, the persons or the contact group the server returns SHALL be traced with the parsed response on completion, as master did.

### Requirement: The client trait pair runs coroutines over Http (client)
`GpeopleClient` and `GpeopleClientAsync`, `GpeopleClientError` and `IO` SHALL build under the `client` feature with no std, pulling neither pimalaya-stream nor `rand`. Each trait SHALL require `run`, running a coroutine over io-http's `Http` vocabulary, and `http_auth` (the whole `Authorization` header value, a `SecretString`), and SHALL give every one of the 24 methods as a default over them, from one list expanded twice, named Target_Verb after its coroutine (`person_get`, `connection_list`, `contact_batch_create`, `contact_group_member_modify`), plus `raw`, which sends a request the caller built through `gpeople_send`; the async twin's futures SHALL be `Send`. `GpeopleClientError::http_send_error` SHALL give the `HttpSendError` an exchange failed with, walking the source chain with io-http's `http_send_error`, `None` for a failure of the People API's own and for a request refused before any byte of it was sent.

#### Scenario: A connection lost under a method
- GIVEN a client whose host fails the request with `Net(Eof)`
- WHEN `contact_delete` runs
- THEN it fails with `Send(Send(Net(Eof)))` and `http_send_error` gives `Net(Eof)`

### Requirement: A host never follows a redirect (client)
A host answering the requests of `Http` SHALL hand a 3xx response back unchanged and SHALL NOT follow it itself: every request carries the `Authorization` of `http_auth`, which following would send to an origin the coroutine never chose. A coroutine for which a redirect belongs to the protocol asks io-http's `HttpRedirectDecide` first; no People coroutine does. The docs of `GpeopleClient` and `GpeopleClientAsync` SHALL say so, with the profile the host stamps (`HttpYield::set_profile`) and the read deadline `run` owes the coroutines, which read with none of their own.

### Requirement: The std client keeps one connection per origin (client)
`GpeopleClientStd` (`std` feature) SHALL answer the requests of `Http` with io-http's `HttpClientStd`, its `HttpLayer` keeping one connection per origin over pimalaya-stream's `NetHost`, a read waiting `read_timeout`, 60 s by default (`GPEOPLE_READ_TIMEOUT`), which bounds the connect, the TLS handshake and each write too; master's `connect` set 30 s. It SHALL offer `http/1.1` through ALPN unless `tls.rustls.alpn` names protocols, which then replace it. `GpeopleClientStd::new` SHALL take the header value as a `SecretString` and `GpeopleClientStdOptions`, and SHALL send nothing. Its `Debug` SHALL NOT show the credential. The crate SHALL pick no TLS provider. The layer resends an idempotent request (GET, PUT, DELETE) once on a new connection when a reused one fails before any byte of the response, io-http's family policy; master never resent. A `people.deleteContact` whose first attempt landed then fails with 404, and a `contactGroups.update` resent with the etag its first attempt moved may fail as an etag mismatch: a caller seeing either after a lost connection reads the resource again before deciding it lost a race. The docs of `GpeopleClientStd`, `GpeopleClient`, `GpeopleClientAsync`, `gpeople_contact_delete` and `gpeople_contact_group_update` SHALL say so.

## MODIFIED Requirements

### Requirement: A resource name stays in its collection (requests)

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

### Requirement: A resource id is one path segment (requests)

The id of a resource name SHALL be percent-encoded as a single path segment under `GPEOPLE_API_BASE`, the method suffix (`:deleteContact`, `/members:modify`) following it. An id holding `/`, `?`, `#` or `\` SHALL reach the resource it names verbatim, never another path, a query or a fragment.

#### Scenario: A group name carrying a query

- **WHEN** `gpeople_contact_group_delete` runs for `contactGroups/abc?deleteContacts=true` with `delete_contacts` false
- **THEN** its request line is `DELETE /v1/contactGroups/abc%3FdeleteContacts=true HTTP/1.1`

#### Scenario: A person name carrying a fragment

- **WHEN** `gpeople_contact_delete` runs for `people/c1#x`
- **THEN** its request path is `/v1/people/c1%23x:deleteContact`

### Requirement: A request that would split is never written (requests)

An `Authorization` value holding a control character (CR, LF, NUL, tab and DEL included) SHALL be refused with `GpeopleSendError::InvalidRequest` where the request is built, before anything is asked; the error SHALL name the header and never its value. A method, a content type or a header name that would split the request, refused by the host's serialiser (io-http's `Http11SendError::InvalidRequest`), SHALL fail with `GpeopleSendError::InvalidRequest` too, io-http's layer writing no byte of it. Master failed the first resume with `GpeopleSendError::Send` carrying `Http11SendError::InvalidRequest`, and refused only CR, LF and NUL in a header value.

#### Scenario: A token holding a line break

- **WHEN** `gpeople_contact_delete` runs with the `Authorization` value `Bearer fake-token`, CR, LF, `X-Injected: 1`
- **THEN** it completes with `InvalidRequest` naming `Authorization`, without quoting the token, having asked nothing

#### Scenario: A method that is not a token

- **WHEN** `gpeople_send` runs inside io-http's layer with a request whose method is `GE T`
- **THEN** it completes with `InvalidRequest` and the layer wrote no byte

### Requirement: An empty success body reads as an empty object (responses)

A 2xx response without a body SHALL be read as `{}`: `GpeopleNoResponse` ignores it, and a struct response takes the default of each of its fields.

#### Scenario: A photo deletion answered without a body

- **WHEN** `gpeople_contact_photo_delete` receives a 200 with an empty body
- **THEN** it completes with a response whose `person` is `None`

### Requirement: An unknown listing total reads as none (responses)

`total_items` on `GpeopleContactGroupListResponse` and `GpeopleConnectionListResponse` SHALL read a value outside `u32` (the `-1` People answers on a sync-token listing) as `None` rather than fail the page. The field stays `Option<u32>`.

#### Scenario: A sync-token listing

- **WHEN** a contact-groups or connections listing page holds `"totalItems": -1`
- **THEN** the page parses, its groups or connections are read, and `total_items` is `None`

### Requirement: No built-in etag retry (etags)

`gpeople_contact_update` SHALL send the etag the person carries and SHALL surface an etag mismatch to its caller as the API error, without re-reading the person or retrying. The coroutines are I/O-free and the refetch-and-retry above trades safety for convenience, so each consumer implements it where it can see its own concurrency guard. The `std` feature could grow an opt-in helper for it later.

#### Scenario: Update guarded by a list etag

- GIVEN a person whose etag came from `people.connections.list`
- WHEN `gpeople_contact_update` sends it and the server answers the etag-mismatch `400`
- THEN the coroutine completes with `GpeopleSendError::Api`, and no `people.get` nor second update is sent

## REMOVED Requirements

None.
