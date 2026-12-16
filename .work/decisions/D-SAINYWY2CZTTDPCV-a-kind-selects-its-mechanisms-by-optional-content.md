---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - you add a mechanism a kind can select, or change sight, hunt or wander
  - you change which content changes the structural identity
refs:
  - core/src/content/actors.rs#KindContent
  - core/src/content/actors.rs#WanderContent
  - core/src/content/actors/validate.rs
---

# D-SAINYWY2CZTTDPCV A kind selects its mechanisms by optional content entries; the selection is structural, their values tuning

## Context
D-JVZKFAZKHJMQBQBJ keeps mechanisms in fixed tables selected by kind, and PILLARS has content hold every value. The zombie brought the first mob mechanisms: sight, hunt and idle wander.

## Decision
A kind selects a mechanism by carrying its optional entry (`sight`, `hunt`, `wander`). Hunt requires sight. The player kind selects none. Which entries a kind carries is structural; their values are tuning. Test hunters omit `wander`.

## Why
Worlds and saves must agree on which kinds see, hunt and roam, so the selection belongs in the structural identity; values only change feel, so retuning them must not invalidate saves. Players are pilot-driven, so a player mechanism of this kind would be a second driver. Omitting wander from the test hunters keeps the sight-and-light scenarios isolated from roaming.

## Consequences
A kind that wanders without hunting validates but cannot yet be spawned (B-IVCEKS322SZIR4NZ).
