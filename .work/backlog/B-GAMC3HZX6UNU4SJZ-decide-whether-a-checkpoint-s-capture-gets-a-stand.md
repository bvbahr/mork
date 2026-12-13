---
created: 2026-12-13
---

# B-GAMC3HZX6UNU4SJZ Decide whether a checkpoint's capture gets a standing budget of its own

## Why
The capture runs on the sim thread after the tick is recorded, so no tick budget holds it; only the measured world run's `checkpoint.*` figures show it. At base capacity the fully dirty cut cost 2.3 ms on the reference machine (29 % of the 8 ms tick budget) and the tick after it was late by at most 0.3 ms, so nothing failed, but a larger `max_edited_chunks` would grow it unseen.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- From slice/persist (U-HKUYPFM3MGI22KKB), task 5. DESIGN's fallback if it misses: spread preparation over ticks with copy-before-next-mutation.
- Pull rule: before raising the edited-chunk capacity, or when the world run's capture figure grows.
