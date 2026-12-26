---
cairn: log
change: contacts-on-io-pim
landed: 2026-12-21
---

# Contacts on io-pim

The feature `pim` adds `pim::GpeoplePimConfig`, the contact capabilities of io-pim over Google People, the search left out, taken from Cardamum's adapter: same requests, same texts and codes. No public item of the crate changed.

- `GpeoplePimConfig::error_code` gives the code of a request an application ran itself, without taking its error, so that its raw commands hold no table of their own.
- Spec: pim.md added; testing.md, the unit tests of the binding and its live case.
- Kept from Cardamum 1.0.0, and doubtful: an update changing nothing never compares the version given; the `UID` a vCard shows for a contact holding none is noted `Kept` by an update dropping it; an etag read from a listing is refused by an update (etags.md); a contact out of myContacts is read through it though its listing leaves it out.
- The live case was compiled and not run.
