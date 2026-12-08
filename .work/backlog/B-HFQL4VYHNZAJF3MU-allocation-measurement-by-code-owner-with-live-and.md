---
created: 2026-12-04
---

# B-HFQL4VYHNZAJF3MU Allocation measurement by code owner, with live and peak bytes

## Why
The allocation tests count by thread group (test-support's Group), so mork's own code on the network runtime counts with tokio's and quinn's heap, and nothing records a peak. B-7YKVF46JR7RUJEPJ's bound on the third-party heap can be set and held only once the two are told apart.

## Notes
Attribute by the owner of the code, not the thread; keep live and peak bytes per owner and per core instance.
