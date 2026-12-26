---
cairn: log
change: two-level-tests
landed: 2026-12-14
---

# Two-level tests

io-gpeople tests on the two levels of GUIDELINES tests-002 (owner rulings of 2026-12-14, io-free cairn/changes/family-two-level-tests). The canned net module (tests/scripted/net.rs, 98 lines), the `blocking` and `futures` catalogues and io-http's layer over canned bytes (`layered`, `split_requests`, the wire byte builders; 104 lines of tests/scripted/mod.rs) are gone. tests/scripted/mod.rs keeps the hand driver; its `exchange` now drives a coroutine by hand and gives the request it asks as io-http's serialiser writes it, so the by-hand rewrites of the F rows kept their assertions. No production code changed beyond the closing test modules and `run_traits!` named through a `use`.

- Unit tests in src/: 49 (4 before): the vCard bridge's 31 moved into src/v1/rest/people/vcard/tests.rs beside its 4, src/v1/send.rs 11, src/v1/rest/mod.rs 1, src/v1/rest/people.rs 1, src/v1/client.rs 1.
- tests/ drives the coroutines by hand: tests/coroutines.rs 25, tests/send.rs 6, tests/client.rs 3 (`GpeopleSession::run` driven over io-net's vocabulary up to its first read, the `Send` check over any `GpeopleRunAsync` runner).
- Deleted, with their covers listed in the change's tasks.md: the 11 D rows.
- The live suite (tests/people.rs) gained, not run locally: a sync token asked at the baseline and listed on after the contact delete, and a get of the deleted contact reading as not found.

Counts per binary, all features: before lib 4, client 11, coroutines 40, people 2 ignored, send 8, vcard 31 (96); after lib 49, client 3, coroutines 25, people 2 ignored, send 6 (85). Defaults: lib 0 then 14, people 1 ignored, the rest as with all features. Doc tests unchanged (1 run, 4 ignored).

Left for the owner: Q3, Q5 and the level of the two `resource_url` refusals (see the change, left active).

Capabilities moved: testing (rewritten), client (scenarios re-pointed).
