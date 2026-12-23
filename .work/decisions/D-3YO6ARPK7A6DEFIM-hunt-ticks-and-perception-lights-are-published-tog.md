---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - you change perception's counters or a test that proves every player was lit
refs:
  - server/src/stats.rs#HuntWord
  - server/src/stats.rs#publish_hunt
  - server/src/sim.rs#step_mobs
---

# D-3YO6ARPK7A6DEFIM Hunt ticks and perception lights are published together in one atomic word

## Context
The measured hunt has to prove that every look of a window lit every eligible player, not merely that lights happened.

## Decision
The count of successful light evaluations and the count of completed ticks with a mob that has sight in the table are published together, so a reader always samples both from the same tick. Unavailable attempts are counted apart.

## Why
Read separately, the two could be torn across a tick and the ratio would lie. With at most one light per player in `world.look_every_ticks` ticks (D-4OTYUR435IV4DNRU), lights equal to players times ticks over that interval, in a window of a positive multiple of it, prove that every look lit every player when the hunter sees all round, and never pass vacuously. That each player is looked at in its own turn, the sim module's schedule test proves. Publishing them must cost the sim no wait and no allocation.

## Consequences
A judged window must state its minimum of ticks, and reads `perception_unavailable` at bounds that enclose the whole window, before the hunter is spawned and after it is removed.
