---
created: 2026-12-21
---

# B-Z3CN6LXDRQVYOHLL A slow machine's join is given up while its view still loads

## Why
A client opened to play fails its visit with "timed out" when the whole view has not settled within `visit.timeout_ms` (30 s, content/local/client.ts) of the join, although the player is joined and chunks still arrive. Seen on 2026-12-21 at c006e6b0 with a software renderer on a loaded host: 20121 of 23680 chunks held when it gave up. A weak laptop, or a larger view distance, would meet the same limit.

## Done-when
- A joined client opened to play keeps loading for as long as chunks still arrive, and still gives up on a server that has gone silent
- A scripted run keeps its bounded wait

## Notes
- `client/src/visit.c#visit_step` holds the limit; the wait ends once the visit has heard its ticks, which it counts from the settle.
