---
cairn: change
id: contacts-on-io-pim
status: landed
created: 2026-12-21
---

# Contacts on io-pim

## Why

Cardamum moves onto io-pim's endpoints (its cairn, changes/on-endpoints), Google People last. The model is io-webdav's CardDAV binding and, for an HTTP API, io-gmail's.

## What

A feature `pim` and `pim::GpeoplePimConfig`, which does what Cardamum 1.0.0 does on People: the same requests in the same order, the same texts and codes.

## Decisions

- **One configuration, no `contact` feature.** The library serves contacts alone, so `pim` pulls `vcard`.
- **An id given to a creation is refused**, where Cardamum's adapter dropped it, its capability check refusing it before.
- **Notes in place of warnings.** The properties too long for the stash, which Cardamum logged, are `TooLong`; a creation whose membership fails carries them in its error.
- **The search is left out** of the declaration, as in io-webdav: the application matches the cards it lists.
