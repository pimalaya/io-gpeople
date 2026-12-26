---
cairn: log
change: safe-resend
landed: 2026-12-06
---

# A write lost with a reused connection is not sent again

io-gpeople follows io-http's change of the same name (io-http `coroutine-v2` a9cc39d, its cairn/log/2026-12-06-safe-resend.md): the layer of `GpeopleClientStd` sends a request lost with a reused connection again only when its method is safe (GET for this crate). A PUT or a DELETE lost that way is now written once and fails with the network error that lost it, which `GpeopleClientError::http_send_error` finds, where it used to be resent and, its first attempt landed, to read a 404 (`people.deleteContact`) or an etag mismatch (`contactGroups.update`). The caller reads the resource again before sending the write again. The lock moved to io-http a9cc39d.

**Spec.** client.md, the std client requirement: the resend covers the safe methods only, and a lost write fails with its network error, written once.

**Docs.** `GpeopleClient`, `GpeopleClientAsync`, `GpeopleClientStd`, `gpeople_contact_delete` and `gpeople_contact_group_update`. The CHANGELOG `[Unreleased]` entry of the resend is amended in place. No test asserted a resend.

The owner question of the coroutine-v2 change (whether the layer resends a PUT or a DELETE) is answered and ticked in its archived tasks.md.
