---
created: 2026-12-08
---

# B-5MJ655G37MPYXPNP Perf: the tick-full-of-edits test sits near its 8 ms bound on rob1

## Why
a_tick_full_of_edits_to_fresh_chunks_holds_the_budget (server/tests/world.rs) sits near its 8 ms limit on rob1: 2.5 to 8.1 ms over 40 ticks, and one run failed at 8.13 ms. A test that close to its bound flakes, and a real regression hides among the flakes.

## Notes
perf. Seen during slice identity, on a path identity does not touch. Find what the worst tick spends (generation of fresh chunks under edits) before moving the bound.
