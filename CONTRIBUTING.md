# Contributing guide

Thank you for investing your time in contributing to I/O Google People.

Whether you are a human or an AI agent, read these in order before touching the code:

1. the [Pimalaya README](https://github.com/pimalaya) for what the project is and how its repositories stack;
2. the [Pimalaya CONTRIBUTING](https://github.com/pimalaya/.github/blob/master/CONTRIBUTING.md) guide, which chains to the shared architecture and guidelines;
3. the inline header documentation, starting with src/lib.rs: it is the architecture document of this crate;
4. the [cairn/](./cairn) folder for the development history and living plans (the Cairn convention: spec/, changes/, log/).

Everything below documents only what differs from the Pimalaya standards.

## Cairn

This repository follows [Cairn](https://github.com/pimalaya/cairn): a living spec, reviewable change proposals and a dated log, kept next to the code. Non-trivial work starts with a change folder under cairn/changes, and nothing behavioural is done until its delta is folded into cairn/spec and an entry is appended to cairn/log. The activation stanza is [AGENTS.md](./AGENTS.md).

## Feature matrix

io-gpeople follows the standard layered split: no_std resource types, the I/O-free coroutines and the client trait pair behind the `client` feature, then the std client behind the `std` feature, implying `client`, plus `vcard` for the vCard projection. The crate picks no TLS provider: an application enables one on pimalaya-stream (`rustls-ring`, `rustls-aws` or `native-tls`).

```sh
cargo build --no-default-features                    # resource types only, no std leak
cargo build --no-default-features --features client  # coroutines and client traits, still no_std
cargo build                                          # std client (client + std)
cargo build --features vcard                         # plus the vCard projection
```

## Tests

The default suite is fully offline: every coroutine runs against a scripted host or inside io-http's real layer over a canned HTTP response, so no network access nor OAuth token is required.

```sh
cargo test --all-features
```

tests/people.rs is an ignored end-to-end test walking the whole CRUD surface against the live People API. It needs a `GPEOPLE_ACCESS_TOKEN` environment variable (or a service account key, see its header), and it deletes everything it creates:

```sh
GPEOPLE_ACCESS_TOKEN=<token> cargo test --features vcard --test people -- --include-ignored
```
