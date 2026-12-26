---
created: 2026-12-26
---

# B-NKV72PIWGGOKY3CR No test guards a far mob's footing where its way crosses a chunk's edge

## Why
A far mob's way is asked for ground under it where a piece of the way crosses a chunk's edge (`server/src/sim/reduced/walk.rs`). With that question taken out no test fails, so a far mob could come to walk over air there and nobody would know.

## Done-when
- A test fails once the question is taken out

## Notes
- Best done with whatever next changes that file: the faceted ground has its own way for far mobs.
