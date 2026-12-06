---
cairn: log
change: pre-merge-review
landed: 2026-12-06
---

# Pre-merge review fixes

The coherence review of 2026-12-06 found io-gpeople deriving its errors with thiserror and four `GpeopleSendError` variants printing the cause they also returned as `source()`. Every error is now written by hand (GUIDELINES crate-008) and says its own level only (crate-009); `GpeopleSendError::Api` and both `GpeopleClientError` variants stay transparent, as `GpeopleClientError::http_send_error` relies on.

`GpeopleApiError` now carries the method of the refused request, which `gpeople_send` fills in (`GpeopleSendError::Api` boxing it from now on, to keep the error small), and `is_retryable` calls a 5xx worth sending again only for a safe method (owner ruling of 2026-12-06: a write answered by a 5xx may have landed); a rate limit stays worth it for any method. The crate's own `GPEOPLE_READ_TIMEOUT` is gone for io-http's `HTTP_READ_TIMEOUT`, 60 s as before. The scripted host lost its unused `decide`. CONTRIBUTING.md names the features that exist, the CHANGELOG items open in the past tense and name 0.9.1 where they said "master". io-proxy is pinned on `coroutine-v2`, the lock re-locked on the family's pushed heads, and the MSRV rose to 1.92, the family's single one.

Capabilities moved: responses ("An error message says its own level once" and "Only a safe method is worth sending again on a 5xx" added), client (the std client's read timeout is io-http's constant), requests (a response companion shared by two functions takes the name of what they do, correcting a false sentence).

Verified by tests: `no_error_message_repeats_its_source`, seen failing on the code before; `a_5xx_is_worth_sending_again_only_to_a_safe_method`, new (its DELETE case reads true under the old `is_retryable`, which knew no method); every other test passes unchanged, none renamed or removed.
