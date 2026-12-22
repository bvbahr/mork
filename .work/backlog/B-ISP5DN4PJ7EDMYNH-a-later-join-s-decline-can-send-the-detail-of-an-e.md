---
created: 2026-12-23
---

# B-ISP5DN4PJ7EDMYNH A later join's decline can send the detail of an earlier one

## Why
`kept_detail` in capi/src/state.rs is not cleared on a new connection; only a content footprint, a load or a too-many-actors decline replaces it. A decline made without one of those first, after a failed content seed for instance, would tell the server the previous join's reason. Read from the code (task/view-told, 2026-12-23), not reproduced.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
TODO
