---
cairn: delta
change: contacts-on-io-pim
---

# Delta

Into cairn/spec/pim.md, a new file.

## ADDED Requirements

### Requirement: The binding is the configuration
With the `pim` feature, which implies `client` and `vcard`, `pim::GpeoplePimConfig` (the ALPN protocols, a `NetProfile`) SHALL implement io-pim's `PimBackend` with `type Session = GpeopleSession`, `PimSessionOpen`, `PimCapabilities` and the nine contact capabilities People serves, in their `Send` variant. It SHALL hold no session and no secret, and build with no std. `session_open` SHALL send nothing: the session carries `Bearer` and the token given in clear, the profile and the ALPN protocols. `session_keep` SHALL do nothing and `session_close` close the connections. `card_search` SHALL keep the refusal of the contract and be left out of the declaration, the caller matching the cards it lists.

#### Scenario: A search
- GIVEN a session opened by the binding
- WHEN `card_search` runs
- THEN it fails coded `unsupported` and no request is sent

### Requirement: Contact groups are the address books
`addressbook_list` SHALL read every page of the contact groups and give myContacts first, named `Contacts` and the default one, then the groups the user made in the order of People, each under its `name`, else its `formattedName`, else its id. A deleted group, one naming no id and any other system group SHALL be left out. `addressbook_create` SHALL answer the id People gives. `addressbook_update` SHALL read the group, then rename it under the etag read, and send nothing without a name. `addressbook_delete` SHALL delete the group alone (`deleteContacts=false`), its contacts staying in myContacts.

An id, a description or a colour given to a creation, and a description or a colour given to an update, SHALL be refused coded `unsupported` before any request; renaming or deleting myContacts too, coded `backend`.

#### Scenario: myContacts on the last page
- GIVEN an account whose listing gives the group `Work`, then myContacts on the next page
- WHEN `addressbook_list` runs
- THEN it gives Contacts, the default one, then Work

### Requirement: A card is acted on through a group holding it
Every card capability SHALL first read the contact group it names (`contactGroups.get`, no members), myContacts excepted, which every account holds: an unknown one fails after that one request, nothing created. `card_get` and `card_update` SHALL then read the person, and `card_delete` its memberships, a person the group does not hold being not found, nothing written. In myContacts no membership is checked and a deletion reads nothing first. `card_delete` SHALL delete the person, so every other group loses the card too, and SHALL refuse a version, coded `unsupported`, before any request.

#### Scenario: A card in two groups
- GIVEN a contact in the groups `g1` and `g2`
- WHEN `card_delete` names it in `g1`
- THEN the contact is deleted, and `card_get` in `g2` finds it no more

#### Scenario: A card of another group
- GIVEN a contact in the group `g2` alone
- WHEN `card_update` names it in `g1`
- THEN the group then the person are read, and it fails coded `card-not-found`

### Requirement: A page of cards counts the contacts of its group
`card_list` SHALL read the connections in pages of 1000, the vCard fields of each person with it, keep those the group holds, and stop reading once it holds the places before the page, the page and one more, which tells `more`. No person takes a request of its own. A page People refuses SHALL fail the whole listing.

#### Scenario: The first page of a large account
- GIVEN 3000 contacts, the first 1000 of which hold 30 of the group `g1`
- WHEN `card_list` runs on `g1` with a `take` of 25
- THEN it sends the read of the group and one page of connections, and gives 25 cards and `more`

### Requirement: A card added joins its group after its creation
`card_add` SHALL create the contact, which lands in myContacts, then add it to the group named when it is another one. A membership refused SHALL fail with the code of the refusal, saying that the card was created in Contacts and not added, its error carrying the notes of the creation. The etag SHALL be given for a card added to myContacts alone, joining a group moving it.

#### Scenario: A membership refused
- GIVEN a group People refuses a new contact in, and a card whose `PHOTO` is too long for the stash
- WHEN `card_add` runs
- THEN it fails naming the id of the contact left in Contacts, and its notes give `TooLong("PHOTO")`

### Requirement: An update writes the fields that differ
`card_update` SHALL compare the vCard with that of the person read, and send the fields that differ alone, what a vCard cannot show merged back into each, under the version given, else the etag read. When none differs it SHALL write nothing and answer the etag read, a version given then being compared with nothing.

#### Scenario: A stale version
- GIVEN a contact changed since it was read
- WHEN `card_update` runs with another vCard and the version read
- THEN People refuses it with a 400 `FAILED_PRECONDITION`, coded `precondition-failed`

### Requirement: What the stash cannot do is noted
A property too long for the stash SHALL be noted `TooLong` by its name, by an addition and by an update. A property stashed that an update drops while leaving the stash empty, which People never empties, SHALL be noted `Kept` by its name.

#### Scenario: A stash emptied
- GIVEN a contact whose stash holds `UID` and `CATEGORIES`
- WHEN `card_update` runs with a vCard holding no line to stash
- THEN it succeeds and notes `Kept("UID")` and `Kept("CATEGORIES")`

### Requirement: The failures of the binding
A failure SHALL read as the `GpeopleSendError` it is under the code of the contract, its text then its sources, that error kept as its origin. The code SHALL be: `secret` for a 401; `rate-limited` for a 429 and for a 403 naming a rate limit or a quota, by reason or by message, the daily limit of unauthenticated requests aside; `permission-denied` for any other 403; `precondition-failed` for a 412, and for a `FAILED_PRECONDITION` naming no expired sync token; else `backend`. Over it, a 404 or a 410 SHALL be ``Addressbook `<id>` not found``, coded `addressbook-not-found`, on the read or the deletion of a group, and ``Card `<id>` not found in address book `<id>` ``, coded `card-not-found`, on the read or the deletion of a person; the 409 of a creation of a group SHALL be ``Cannot create address book `<name>`: it exists already``, coded `addressbook-duplicate`. Contents that are not UTF-8 or no vCard SHALL be coded `backend`, nothing written.

`GpeoplePimConfig::error` SHALL give the same for a command the caller ran itself on the session, `GpeoplePimConfig::error_code` its code without taking the error.

#### Scenario: A burst
- GIVEN People answering 403 with the reason `userRateLimitExceeded`
- WHEN any capability runs
- THEN it fails coded `rate-limited`

## MODIFIED Requirements

In cairn/spec/testing.md:

- **Two levels**: the unit tests of the binding live in src/pim/tests.rs, driven by hand over io-net's vocabulary; with the `pim` feature the live suite runs the binding through an endpoint, on a catalogue with io-process-std beside.
