---
date: 2026-12-07
read_if:
  - you measure latency or counts with scripted clients in a server test
  - a server test waits for its scripted clients to reach the current tick
refs:
  - server/tests/support/world.rs#pump_current
  - server/src/stats.rs#last_tick
---

# L-IR7E26O44WORR6HL Scripted clients must be pumped current, to the server's tick, before measuring

## Observation
Eight scripted builders read input-to-applied p99 of 565 ms and Unseen counts spreading 31-158 because the clients were up to 100 ticks stale; pumped current first, p99 is 39 ms with every build applied. Pumping until a client's own `last_server_tick` stops moving is not current: a client that waits unpumped fills its event ring, and its last tick stops at the tick the ring filled at.

## Why it matters
A scripted client that is not pumped measures its own backlog, not the server. Only the server knows the current tick, so a test pumps its clients until each has heard the tick the server reports, read after whatever it waited on.
