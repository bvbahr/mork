---
date: 2026-12-07
read_if:
  - you measure latency or counts with scripted clients in a server test
refs:
  - server/tests/world.rs
---

# L-IR7E26O44WORR6HL Scripted clients must be pumped current before measuring

## Observation
Eight scripted builders read input-to-applied p99 of 565 ms and Unseen counts spreading 31-158 because the clients were up to 100 ticks stale; pumped current first, p99 is 39 ms with every build applied.

## Why it matters
A scripted client that is not pumped measures its own backlog, not the server.
