---
cairn: change
id: family-rulings-2026-12-07
status: landed
created: 2026-12-07
---

# The family rulings of 2026-12-07

## Why

The owner's review of io-smtp on 2026-12-07 ruled for the whole family (io-free cairn/changes/family-migration, "Owner rulings, 2026-12-07"), io-smtp being the reference. Four of them apply to io-gpeople: where the tests live, the name of the client options, the split of src/v1/client.rs, and the layout guard.

## What

- Ruling 1: src/ keeps only the unit tests of private items. The scripted host (src/script.rs) moves to tests/scripted/mod.rs, merged with the offline host of tests/common/mod.rs; the public-API tests of src/v1/client.rs join tests/client.rs (now on the `client` feature, its std tests behind `#[cfg(feature = "std")]`), those of src/v1/send.rs a new tests/send.rs, those of src/v1/rest/people/vcard.rs a new tests/vcard.rs. The vCard tests reading the private `stash_lines` stay in src/.
- Ruling 2: `GpeopleClientStdOptions` becomes `GpeopleClientOptions`: it holds pimalaya-stream's `Tls` and `Proxy`, no blocking runtime.
- Ruling 3: src/v1/client.rs mixed the traits, the error, the options and the std client. The traits and `IO` stay in client.rs; client/error.rs holds `GpeopleClientError`, client/std.rs `GpeopleClientStd`, client/connect.rs `GpeopleClientOptions` and `GPEOPLE_READ_TIMEOUT` behind a new `connect` feature (pimalaya-stream with `std`, without `net`), which `std` implies. No re-export.
- Ruling 5: every module opens with a `//! # Title` header, imports and items follow GUIDELINES crate-004 and crate-010, checked by .github/scripts/check-rust-layout.sh.

## Not done

- No `prepare` in client/connect.rs: io-smtp's prepares a session-open coroutine, while the People client opens its connections lazily inside io-http's layer, so nothing runtime-free is left to prepare beyond the options themselves.
