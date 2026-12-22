---
created: 2026-12-22
priority: '1'
---

# B-TVEDJCOUU4DRGMKL How often a mob looks for players is content, not a constant of the server

## Why
Overarching review 76, finding 1 (medium). `LOOK_EVERY_TICKS` in `server/src/mobs.rs` fixes it at 4, and the sim's tests and the shared world hold fours of their own. How long a player may cross a sight line unseen follows from it, so by PILLARS.md it is tuning, and tuning is content. The owner's four (2026-12-22, how-often) stays the base value.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
A validated key of the server's content beside `nav_work_per_tick`, with bounds that keep the phases and the wrapping count right; the schedule and the workload's expected counts read it; one test still holds the base set to four. A review-fix of slice/tiers. The slice's unmerged branch touches the same files (sim.rs, looks.rs), so it takes main in after.
