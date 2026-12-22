---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - The world scenario, which holds the busiest player's steady downlink to 500 kbit/s (done by slice/told), also measures steady per-player uplink (receive deltas per player) over the same phases, join excluded, names the busiest player, and holds it to 64 kbit/s.
  - Burst rates (joins) are reported separately from the steady figures.
---

# task/link-budgets

## Purpose
A player on the connection the owner named, 1 Mbit/s with half of it for the game, can play among a horde and builders: what they send and what an edit burst costs them is measured per player and held to a limit, as their steady downlink already is.

## Scope
In: the busiest player's steady uplink against 64 kbit/s, over the same settled phases as the downlink; the joins' rates
reported apart.
Out: the edit burst, its measurement and its fix (split off to task/edit-burst, U-ERP4JCLODBGSZ55N, 2026-12-22); the steady downlink (held since slice/told), any change of a limit (the owner's), what a join may take.

## Context & constraints
- The limits are the owner's (2026-12-13, link-1m). Steady downlink is held at 500 as `world.steady` in tools/harness/trials.json, the one place budgets are written; `world.burst`, 8,000, is a join's.
- slice/told-close (9c8fa4d8) tells close mobs more often, and the acknowledgements a client sends are part of its uplink.
- Rates are counted bytes, but a rate over wall time leans on the host: D-XZPKTZAKR3B25SHE says what the suite may judge and what the measured run does. A shared scenario is extended before a test is added.

### Origin
Promoted from backlog: B-2A7BOWBMRMBGMAOP Set the per-player downlink and uplink budgets from a stated target connection, and hold them in a test

### Why
D-CBCY4M2MH23FPM7A's 256 kbit/s down (64 up) in steady play was an estimate when the budgets were set (2026-12-04), never derived from a target connection. The world scenario checks the 256 placeholder at reduced view, leaving steady play at full view unverified. With the datagram ceiling from QUIC (1150 B), a full actors datagram at 30 Hz (`MAX_ACTORS` of `ACTOR_BYTES` records, core/src/protocol.rs) is about 276 kbit/s on its own, reachable once mobs come near players, and no test holds that load to a target.

### Done-when
- The world scenario, which holds the busiest player's steady downlink to 500 kbit/s (done by slice/told), also measures steady per-player uplink (receive deltas per player) over the same phases, join excluded, names the busiest player, and holds it to 64 kbit/s.
- Burst rates (edit bursts, joins) are reported separately from the steady figures.
- Edit bursts are measured separately against 500 kbit/s with a build pattern denser than the harness dig's, and sky deltas are batched per column if a measured burst exceeds it.

### Notes
Perf: measure steady per-player downlink at 128/48 m for eight players. U-25AUAKLX5ZM3LGZ3 measured 40/24 m only: seven walking or standing at 142 or 132 kbit/s, eight standing at 151. Full-view viewer burst does not establish steady downlink.

Owner, 2026-12-08: the 256 is a placeholder; set it from a stated target (e.g. weak home DSL or a mobile hotspot), then a test measures the steady downlink against it and the activity tiers (D-JVZKFAZKHJMQBQBJ) or a per-tick actor cap keep it there. Amend D-CBCY4M2MH23FPM7A when set. Before mobs (B-AKJYSKDQR6PKSYQO).
- Asked on sheet `drive-calls/2026-12-13-owner-calls/2026-12-13-owner-calls.ask.json` on the mork shelf (2026-12-13).
- Owner, 2026-12-13 (link-1m): the target is a 1 Mbit/s connection, half for the game: steady downlink 500 kbit/s per player, replacing the 256 placeholder of D-CBCY4M2MH23FPM7A (amend at the item's start). It also sets the pending limit on edit bursts. Uplink stays 64.
- One full actors datagram at 30 Hz (~276 kbit/s) does not exceed 500 by itself; the risk is its sum with terrain, sky and edit traffic as mobs crowd.
- Absorbed B-ZE4HUINVRC2FSWMX (uplink): the server received 1,222,780 B over 20.007 s in U-25AUAKLX5ZM3LGZ3, but that includes joining; the resulting 489 kbit/s cannot judge the 64 kbit/s budget. Measure per-player receive deltas over the same settled phases as downlink, excluding join and identifying the busiest player; keep burst rates separate.
- Absorbed the batching half of B-JSYFN2YQEJG2PN7A: sky deltas go one datagram per changed top, about 57 bytes each. The 1.4 Mbit/s burst was measured before the desk was capped (D-6SOY4R5SXJMLFWWL, 24 a tick: about 330 kbit/s at most by arithmetic). Batch sky deltas per column only if a measured edit burst exceeds the 500 kbit/s budget; measure with a build pattern denser than the harness dig's.
- 2026-12-15: slice/told (U-O6ZRFZEWIYDI3LLB) takes the steady downlink criterion (the busiest of eight full-view players, held in world.steady) and D-CBCY4M2MH23FPM7A's amendment; the steady uplink and the edit-burst criteria stay here, and so the owner's edit-burst limit is applied from this item.


## Next
Ready: main in, check, CI, counted merge in its turn, then the harvest and close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- task/steady-uplink at 2946744c. Reference machine: the busiest player's steady uplink is 22 to 32 kbit/s over the thirteen phases, against 64; open.join 420 down and 176 up, viewer.join 1335 and 606; the run breaks only the ten world.tick lines main breaks. Players trial, eight players: 28 kbit/s, a walker. Suite 1993 passed.
- Review and its one verification (briefs/steady-uplink-*-result.md of the shelf): the five findings are closed; two mediums are new in the fixes: the busiest is chosen after rounding, so near ties name the wrong player, and rounding twice reads a rate a hair under 64 as 65.
- The owner (sheet uplink-rounding, 2026-12-23): one-more-fix = mend-and-merge. Mended at d71e225e: rates are compared as exact fractions and rounded once for the figure; the six unit tests and the check pass.
- astra's last look at d71e225e: MERGE, both findings closed and nothing new (briefs/steady-uplink-verify2-result.md on the shelf).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
