---
created: 2026-12-10
---

# B-OJRN6UC4H47BCUOS Cache task 5's declines carry their detail, made apart from the client's paths

## Why
TODO: the need or problem, and who has it.

## Notes
Cache task 5 (content-fetch) sends `AssetPackMissing` and `ContentUnusable` through `mork_core_decline_join`, which then needs a detail of the failure (D-WKXBE4UQWRSC7MZS). The content calls' `why` holds the client's own paths (`capi/src/actors.rs#kind_files`), which the server's log should not get, so the detail sent is made apart from the `why`; `ContentMismatch` gives the announced and the sent identities as `announcement.rs#digests` does. From task/decline-detail (U-AOFUG2QT6VNTECGN).
