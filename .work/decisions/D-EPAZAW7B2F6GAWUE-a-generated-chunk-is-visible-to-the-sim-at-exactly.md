---
status: accepted
importance: structural
date: 2026-12-05
read_if:
  - you change chunk loading, generation or residency
  - you rely on the sim being a function of its inputs
refs:
  - server/src/residency.rs#take_in
  - server/src/generation.rs
---

# D-EPAZAW7B2F6GAWUE A generated chunk is visible to the sim at exactly load_ticks after it is sent, and the sim waits for it

## Context
When a generated chunk reached the sim depended on how fast a generation thread ran, so the same inputs gave different actor states on a fast host and a slow one.

## Decision
A chunk the sim sends to be generated at tick T becomes visible to it at exactly T plus `load_ticks`, a content value. Loads run in the order sent, ahead of answers. If one is not done by its tick, the sim waits for it without a bound and counts an overrun.

## Why
A server-authoritative world, its digests and later prediction need the sim to be a function of its inputs (D-NQZOY45L24TQMRQ7). A bounded wait would let a slow pool change the world. A spinning wait took a core from the thread it waited for.

## Consequences
- A slow pool shows as a long tick: periods are skipped (`missed_ticks`) and no actor steps in a skipped one, so determinism holds per tick that runs.
- The lever against overruns is `chunk_loads_per_tick`, not a cap on the wait.
