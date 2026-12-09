---
created: 2026-12-09
priority: '2'
---

# B-UTNSYI7UAKWH5JEE Name an invalid block at the boundary that knows its key

## Why
core/src/content/blocks.rs's validate turns the block table's numeric ids back into content keys by replacing "block {id} " in the table's English message. core/src/world/block.rs says both "block {id} is opaque" and "block {id}'s emission …", and only the first matches, so a block with too much emission is reported by its number, not the key the modder wrote. The caller owns the identifying prefix (D-P47MGYQK4IQPVQZO); parsing prose for it is the wrong shape.

## Notes
- From overarching review 7 (F3). The per-block check returns its own reason; the content caller adds the key and the table caller the id. Test the key for both emission faults (the test at core/src/content/blocks.rs checks only is_err() for excess emission).
