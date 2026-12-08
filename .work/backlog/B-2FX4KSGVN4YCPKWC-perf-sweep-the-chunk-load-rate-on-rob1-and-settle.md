---
created: 2026-12-05
---

# B-2FX4KSGVN4YCPKWC Perf: sweep the chunk load rate on rob1 and settle the walk's memory and wait costs

## Why
Performance work. Only one chunk load rate has been measured on rob1, and the walk's choices cost memory and turn a slow generation pool into skipped ticks.

## Notes
- Sweep `chunk_loads_per_tick` 1, 2, 4, 6 and 8 with the 8-walker scenario and `world.sim_reach.vertical_m` 16 (content/local/server.libsonnet), after `residency_settled`; record held steps, load overruns, tick busy p99 and missed ticks.
- The sim waits without a bound for a load due this tick (D-EPAZAW7B2F6GAWUE); if a run shows missed ticks, choose between a lower load rate and a larger `load_ticks`.
- `world.sim_reach.vertical_m` 16 grows the residency pool from 600 to 1000 places (about 4.9 to 8.2 MiB) and each crossing needs 25 loads; revisit when the player count grows.
- task/tick-cpu (merged 2b8620b): 'tick busy p99' here means busy_cpu, the sim thread's CPU; the sim's waits are bounded by load_overruns (task/tick-waits).
- perf: the server's on-stop report (`ServerStats`' Display, server/src/stats.rs) prints missed ticks but neither `load_overruns` nor `steps_held`, so the demo's evidence, read from that report, cannot show these waits; print both (task/tick-waits review). task/keys-stop (cbba58d) prints them; this bullet goes when it merges, and the printed line takes the stall's word (B-ZKWRP2FZLCXJGR5U).
