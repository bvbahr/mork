---
status: accepted
importance: structural
date: 2026-12-12
read_if:
  - you change the day cycle, clock transport or input timestamps
refs:
  - core/src/world/day.rs#game_ms
  - capi/src/sky.rs#Clock
  - core/src/content/time.rs#TimeContent
  - server/tests/night.rs#the_clients_sky_is_the_servers_at_every_tick
---

# D-GYSU6IRHWRKW2AAF The sky and inputs share the newest server tick heard

## Context
Sky light affects perception. A client-local day could hide what the server sees (D-DN5S2O3ILYK6OQWP).

## Decision
Keep one clock for the sky and input. Only the starting game time needs to travel besides the tick.

## Why
Sending time of day repeatedly would pay for a second source of truth. A closed integer expression in the tick avoids accumulated rounding, counts skipped periods and gives both peers the same level across platforms. Either tick-bearing stream can keep the clock current when the other stalls.

## Consequences
When both streams stall, a stale sky is preferable to extrapolating by wall time: the latter would put the sky ahead of the replica and leave a second clock to reconcile.
