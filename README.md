# I/O Google People [![Documentation](https://img.shields.io/docsrs/io-gpeople?style=flat&logo=docs.rs&logoColor=white)](https://docs.rs/io-gpeople/latest/io_gpeople) [![Matrix](https://img.shields.io/badge/chat-%23pimalaya-blue?style=flat&logo=matrix&logoColor=white)](https://matrix.to/#/#pimalaya:matrix.org) [![Mastodon](https://img.shields.io/badge/news-%40pimalaya-blue?style=flat&logo=mastodon&logoColor=white)](https://fosstodon.org/@pimalaya) [![Sponsor](https://img.shields.io/badge/sponsor-pink?style=flat&logo=github-sponsors&logoColor=white)](https://pimalaya.org/sponsor/)

Google People API client library for Rust

This library is composed of 2 layers, all no_std, behind the `client` feature (enabled by default):

- Low-level **I/O-free** coroutines on [io-free](https://github.com/pimalaya/io-free): `async fn`s containing the whole People API logic, each asking [io-http](https://github.com/pimalaya/io-http)'s `HttpSend` of its host, usable anywhere
- High-level **commands**: `GpeopleRun` and `GpeopleRunAsync`, io-free's runners extended with one command per method, called on the application's `app!` catalogue with a `GpeopleSession` lent from command to command; the sockets, TLS and proxy belong to its net module ([io-net-std](https://github.com/pimalaya/io-net-std) ships one)

## Table of contents

- [Features](#features)
- [API coverage](#api-coverage)
- [Usage](#usage)
- [Examples](#examples)
- [AI policy](https://github.com/pimalaya/.github/blob/master/AI_POLICY.md)
- [License](#license)
- [Social](#social)
- [Contributing](./CONTRIBUTING.md)
- [Sponsoring](#sponsoring)

## Features

- **I/O-free coroutines**: plain `async fn`s with no socket, no async runtime and no forced I/O model; a host answers their HTTP requests with io-http's layer or an HTTP stack of its own (requires `client` feature, enabled by default).
- **Contacts**: create, read, update and delete personal contacts, one at a time or in batches.
- **Contact groups**: create, read, update and delete groups, and move contacts in and out of them.
- **Other contacts**: list and search the contacts Google collects automatically, and copy one into your personal contacts.
- **Directory**: list and search the people shared across a Google Workspace organisation.
- **Contact photos**: upload and delete a contact's photo.
- **Incremental sync**: enumerate once, then pull only what changed with a sync token.
- **vCard** (`vcard` feature): turn a person into a vCard and a vCard back into a person, keeping what People has no field for.
- **io-pim backend** (requires `pim` feature): `pim::GpeoplePimConfig` serves the contact groups and contacts of an account through the contact capabilities of [io-pim](https://github.com/pimalaya/io-pim), on the `GpeopleSession` its caller lends.
- **Bearer-token authentication**: requests carry the `Authorization: Bearer` value you provide; minting and refreshing it stays under your control.
- **Commands** (requires `client` feature): `GpeopleRun` and `GpeopleRunAsync`, every People REST method as a command of the application's catalogue, the connections of a session kept alive from command to command. The crate ships no client and picks no TLS provider: the catalogue's net module connects.

> [!TIP]
> I/O Google People is written in [Rust](https://www.rust-lang.org/) and uses [cargo features](https://doc.rust-lang.org/cargo/reference/features.html) to gate the client layers. The default feature set is declared in [Cargo.toml](./Cargo.toml) or on [docs.rs](https://docs.rs/crate/io-gpeople/latest/features).

## API coverage

The crate targets version 1 of the [Google People API](https://developers.google.com/people/api/rest). Deprecated fields the reference marks as returning no data are omitted.

| Resource         | What is covered                                                                                                        |
|------------------|-----------------------------------------------------------------------------------------------------------------------|
| [people]         | Get, create, update and delete contacts; batch create, update and delete; search contacts; list and search directory people; upload and delete contact photos |
| [connections]    | List a user's contacts, with full enumeration and incremental sync via a sync token                                   |
| [contactGroups]  | List, get, batch get, create, update and delete contact groups                                                        |
| [members]        | Add contacts to and remove contacts from a group                                                                      |
| [otherContacts]  | List and search the automatically collected contacts, and copy one into the personal contacts group                  |

[people]: https://developers.google.com/people/api/rest/v1/people
[connections]: https://developers.google.com/people/api/rest/v1/people.connections/list
[contactGroups]: https://developers.google.com/people/api/rest/v1/contactGroups
[members]: https://developers.google.com/people/api/rest/v1/contactGroups.members/modify
[otherContacts]: https://developers.google.com/people/api/rest/v1/otherContacts

## Usage

An application declares its catalogue once with io-free's `app!`, then calls the commands of `GpeopleRun` on it, lending each a `GpeopleSession` that holds the credential and the connections kept from command to command:

```rust,ignore
use io_gpeople::v1::{
    client::{GpeopleRun, GpeopleSession},
    rest::people::GpeoplePersonField,
};
use secrecy::SecretString;

io_free::app! {
    net: io_net_std;
    env: io_env_std;
}

let mut app = App::new(&config);
let mut session = GpeopleSession::new(SecretString::from("Bearer token"));

let fields = [GpeoplePersonField::Names];
let page = app.gpeople_connection_list(&mut session, &fields, &Default::default())?;
```

An async catalogue (`app_async!`) runs the same commands through `GpeopleRunAsync`, each a `Send` future. A request no command covers runs `gpeople_send` through `GpeopleSession::run` inside `app.run`.

See documentation at [docs.rs](https://docs.rs/io-gpeople/latest/io_gpeople).

## Examples

See complete examples at [./examples](./examples).

## License

This project is licensed under either of:

- [MIT license](LICENSE-MIT)
- [Apache License, Version 2.0](LICENSE-APACHE)

## Social

- Chat on [Matrix](https://matrix.to/#/#pimalaya:matrix.org)
- News on [Mastodon](https://fosstodon.org/@pimalaya) or [RSS](https://fosstodon.org/@pimalaya.rss)
- Mail at [pimalaya.org@posteo.net](mailto:pimalaya.org@posteo.net)

## Sponsoring

[![nlnet](https://nlnet.nl/logo/banner-160x60.png)](https://nlnet.nl/)

Special thanks to the [NLnet foundation](https://nlnet.nl/) and the [European Commission](https://www.ngi.eu/) that have been financially supporting the project for years:

- 2022 → 2023: [NGI Assure](https://nlnet.nl/project/Himalaya/)
- 2023 → 2024: [NGI Zero Entrust](https://nlnet.nl/project/Pimalaya/)
- 2024 → 2026: [NGI Zero Core](https://nlnet.nl/project/Pimalaya-PIM/)
- 2026 → 2027: [NGI Zero Commons Fund](https://nlnet.nl/project/Pimalaya-pimdir/)

This program is part of Pimalaya, free software funded entirely by grants and donations. If you find it useful, consider [sponsoring](https://pimalaya.org/sponsor/) its development:

[![GitHub](https://img.shields.io/badge/-GitHub%20Sponsors-fafbfc?logo=GitHub%20Sponsors)](https://github.com/sponsors/soywod)
[![Ko-fi](https://img.shields.io/badge/-Ko--fi-ff5e5a?logo=Ko-fi&logoColor=ffffff)](https://ko-fi.com/pimalaya)
[![Buy Me a Coffee](https://img.shields.io/badge/-Buy%20Me%20a%20Coffee-ffdd00?logo=Buy%20Me%20A%20Coffee&logoColor=000000)](https://www.buymeacoffee.com/pimalaya)
[![Liberapay](https://img.shields.io/badge/-Liberapay-f6c915?logo=Liberapay&logoColor=222222)](https://liberapay.com/pimalaya)
[![thanks.dev](https://img.shields.io/badge/-thanks.dev-000000?logo=data:image/svg+xml;base64,PHN2ZyB3aWR0aD0iMjQuMDk3IiBoZWlnaHQ9IjE3LjU5NyIgY2xhc3M9InctMzYgbWwtMiBsZzpteC0wIHByaW50Om14LTAgcHJpbnQ6aW52ZXJ0IiB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciPjxwYXRoIGQ9Ik05Ljc4MyAxNy41OTdINy4zOThjLTEuMTY4IDAtMi4wOTItLjI5Ny0yLjc3My0uODktLjY4LS41OTMtMS4wMi0xLjQ2Mi0xLjAyLTIuNjA2di0xLjM0NmMwLTEuMDE4LS4yMjctMS43NS0uNjc4LTIuMTk1LS40NTItLjQ0Ni0xLjIzMi0uNjY5LTIuMzQtLjY2OUgwVjcuNzA1aC41ODdjMS4xMDggMCAxLjg4OC0uMjIyIDIuMzQtLjY2OC40NTEtLjQ0Ni42NzctMS4xNzcuNjc3LTIuMTk1VjMuNDk2YzAtMS4xNDQuMzQtMi4wMTMgMS4wMjEtMi42MDZDNS4zMDUuMjk3IDYuMjMgMCA3LjM5OCAwaDIuMzg1djEuOTg3aC0uOTg1Yy0uMzYxIDAtLjY4OC4wMjctLjk4LjA4MmExLjcxOSAxLjcxOSAwIDAgMC0uNzM2LjMwN2MtLjIwNS4xNTYtLjM1OC4zODQtLjQ2LjY4Mi0uMTAzLjI5OC0uMTU0LjY4Mi0uMTU0IDEuMTUxVjUuMjNjMCAuODY3LS4yNDkgMS41ODYtLjc0NSAyLjE1NS0uNDk3LjU2OS0xLjE1OCAxLjAwNC0xLjk4MyAxLjMwNXYuMjE3Yy44MjUuMyAxLjQ4Ni43MzYgMS45ODMgMS4zMDUuNDk2LjU3Ljc0NSAxLjI4Ny43NDUgMi4xNTR2MS4wMjFjMCAuNDcuMDUxLjg1NC4xNTMgMS4xNTIuMTAzLjI5OC4yNTYuNTI1LjQ2MS42ODIuMTkzLjE1Ny40MzcuMjYuNzMyLjMxMi4yOTUuMDUuNjIzLjA3Ni45ODQuMDc2aC45ODVabTE0LjMxNC03LjcwNmgtLjU4OGMtMS4xMDggMC0xLjg4OC4yMjMtMi4zNC42NjktLjQ1LjQ0NS0uNjc3IDEuMTc3LS42NzcgMi4xOTVWMTQuMWMwIDEuMTQ0LS4zNCAyLjAxMy0xLjAyIDIuNjA2LS42OC41OTMtMS42MDUuODktMi43NzQuODloLTIuMzg0di0xLjk4OGguOTg0Yy4zNjIgMCAuNjg4LS4wMjcuOTgtLjA4LjI5Mi0uMDU1LjUzOC0uMTU3LjczNy0uMzA4LjIwNC0uMTU3LjM1OC0uMzg0LjQ2LS42ODIuMTAzLS4yOTguMTU0LS42ODIuMTU0LTEuMTUydi0xLjAyYzAtLjg2OC4yNDgtMS41ODYuNzQ1LTIuMTU1LjQ5Ny0uNTcgMS4xNTgtMS4wMDQgMS45ODMtMS4zMDV2LS4yMTdjLS44MjUtLjMwMS0xLjQ4Ni0uNzM2LTEuOTgzLTEuMzA1LS40OTctLjU3LS43NDUtMS4yODgtLjc0NS0yLjE1NXYtMS4wMmMwLS40Ny0uMDUxLS44NTQtLjE1NC0xLjE1Mi0uMTAyLS4yOTgtLjI1Ni0uNTI2LS40Ni0uNjgyYTEuNzE5IDEuNzE5IDAgMCAwLS43MzctLjMwNyA1LjM5NSA1LjM5NSAwIDAgMC0uOTgtLjA4MmgtLjk4NFYwaDIuMzg0YzEuMTY5IDAgMi4wOTMuMjk3IDIuNzc0Ljg5LjY4LjU5MyAxLjAyIDEuNDYyIDEuMDIgMi42MDZ2MS4zNDZjMCAxLjAxOC4yMjYgMS43NS42NzggMi4xOTUuNDUxLjQ0NiAxLjIzMS42NjggMi4zNC42NjhoLjU4N3oiIGZpbGw9IiNmZmYiLz48L3N2Zz4=)](https://thanks.dev/u/gh/soywod)
[![PayPal](https://img.shields.io/badge/-PayPal-0079c1?logo=PayPal&logoColor=ffffff)](https://www.paypal.com/paypalme/soywod)
