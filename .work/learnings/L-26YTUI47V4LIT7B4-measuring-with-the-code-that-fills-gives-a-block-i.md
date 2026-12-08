---
date: 2026-12-04
read_if:
  - you size a block a later pass fills
refs:
  - core/src/actors/arena.rs
---

# L-26YTUI47V4LIT7B4 Measuring with the code that fills gives a block its exact size

## Observation
The composer lays out its content and session blocks by running the same placement code twice: once in a measuring mode that makes each piece a transient heap allocation and lays it out with the same arithmetic, then against the lent block. The sizes agree to the byte, and a block 64 bytes short is an error.

## Why it matters
A footprint worked out by hand beside the filling code drifts from it; one path for both makes the footprint the fill's own answer, which D-VJ4AJBXXRDPTBKNA's freeze relies on.
