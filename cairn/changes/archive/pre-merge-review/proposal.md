---
cairn: change
id: pre-merge-review
status: landed
created: 2026-12-06
---

# Pre-merge review fixes

## Why

The coherence review of 2026-12-06, run before `coroutine-v2` is squashed into master, named io-gpeople several times. Its errors derived thiserror (GUIDELINES crate-008), and `GpeopleSendError::Send`, `SerializeRequest`, `ParseResponse` and `ParseUrl` printed the cause they also returned as `source()` (crate-009), so a walked chain said "People HTTP request failed: HTTP send failed: ..." above "HTTP send failed: ...". `GpeopleApiError::is_retryable` called any 5xx worth sending again, a write included, when a write answered by a 5xx may have landed (owner ruling of 2026-12-06: a 5xx only for a safe method, a 429 for any). The crate defined its own 60 s `GPEOPLE_READ_TIMEOUT` beside io-http's `HTTP_READ_TIMEOUT`. The scripted host kept an unused `decide` under `#[allow(dead_code)]`. CONTRIBUTING.md named features that no longer exist, the CHANGELOG said "master" and opened items with noun phrases, requests.md said every response companion takes the name of its function although `GpeopleSearchResponse` answers two. The crate did not pin io-proxy, which pimalaya-stream's `net` needs from its branch.

## What

- Every error written by hand, thiserror removed; no `Display` prints the error it wraps, transparent variants forwarding as thiserror's `transparent` did.
- `GpeopleApiError::method`, filled by the exchange; `is_retryable` keys a 5xx on it. `GpeopleSendError::Api` boxes the error, as io-msgraph's does, the field making it too large otherwise.
- `GPEOPLE_READ_TIMEOUT` removed: the std client defaults to io-http's `HTTP_READ_TIMEOUT`, 60 s as before.
- The unused `decide` helper removed from src/script.rs.
- CONTRIBUTING.md feature matrix rewritten; CHANGELOG items in the past tense, "master" replaced by 0.9.1.
- io-proxy pinned on `coroutine-v2`; the lock re-locked on the family's pushed heads.
- The minimum supported Rust version rises from 1.89 to 1.92, one MSRV for the whole family (owner ruling of 2026-12-06).

Capabilities: responses, client, requests.
