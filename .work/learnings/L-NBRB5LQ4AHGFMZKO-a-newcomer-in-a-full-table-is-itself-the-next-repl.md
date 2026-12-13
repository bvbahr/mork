---
date: 2026-12-13
read_if:
  - you test the full character table, replacement or removal
refs:
  - server/src/characters.rs#replaceable
---

# L-NBRB5LQ4AHGFMZKO A newcomer in a full table is itself the next replaceable character until a seat takes it up

## Observation
A newcomer placed in a full table has no play and no seat, so it is the least played character no seat plays: the next stranger replaces it rather than any older row.

## Why it matters
A test that fills a table again after a removal, or expects a full table to decline, must seat the newcomer first, or the newcomer is quietly replaced and the test proves nothing about the kept rows.
