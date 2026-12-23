---
created: 2026-12-23
---

# B-XGQA6JIOWFUQD2EQ The allocation test says what to run when the assets are not unpacked

## Why
Run on its own after a fresh checkout, `server/tests/allocation.rs` aborts with "is not unpacked". Whoever meets it has to find out that `mise run assets` comes first.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- server/tests/allocation.rs
- Found while the column graphs were built (slice/tiers step 5), 2026-12-23.
