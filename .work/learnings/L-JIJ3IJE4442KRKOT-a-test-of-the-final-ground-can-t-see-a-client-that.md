---
date: 2026-12-29
read_if:
  - you test that clients hold the server's ground after edits
  - you change how a client applies edits
refs:
  - server/tests/scenarios/dig_together.rs#three_players_dig_and_build_where_chunks_meet_and_it_lasts
---

# L-JIJ3IJE4442KRKOT A test of the final ground can't see a client that repairs itself by fetching

## Observation
A client that skips an edit it was told of, and still reports success, passes a test that compares its ground with the server's at the end: its next check of the chunk's hash finds the difference, and it fetches the chunk whole. Seen on 2026-12-29 with that fault planted in the scenario of three players digging together, which turned red only once it also held the count of fetched chunks (`refetches`) to what it was before the builds.

## Why it matters
The repair is meant for a lost or damaged chunk. Where it covers for a fault in how edits are applied, every build costs a whole chunk's traffic and shows the old ground until the chunk is there, and no comparison of final states says so.
