---
status: accepted
date: 2026-12-15
read_if:
  - you add a mob kind or a variant of one
refs:
  - content/packs/mork.bestiary.ts
---

# D-6RS3WXI5DUBCNRS2 A mob kind's key names its variant

## Context
Kinds are numbered by sorted key (D-KXNRJ3JUHPPXMNEZ), and the first zombie needed a name.

## Decision
The zombie's key is `mork.bestiary:zombie_1`, and later variants sit beside it as `zombie_2` and on (owner, 2026-12-11).

## Why
A bare `zombie` would confuse once variants are added, and renaming it then would renumber kinds and change the content's structural identity.

## Consequences
A new zombie variant is a content entry beside `zombie_1`, with no rename of what exists.
