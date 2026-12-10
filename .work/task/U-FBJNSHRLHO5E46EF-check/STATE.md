---
phase: execute
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - The check passes on every shot of CI's GPU job, by day and by night, with and without the glowstick
  - A shader darkened on purpose fails it, for terrain and for actors
  - An edit and a carrier's move between drawing and readback give unsettled, never passed
  - 'Each shot''s log carries the check''s counts: samples, lit, skipped, worst'
  - 'Perf: the check runs only in check runs, the standing frame run unchanged; its time per shot stated'
---

# task/check

## Purpose
Slice/night step 5 (PLAN.md §5): the never-darker check on the GPU, every terrain and actor pixel of every shot a check run takes judged against the core's own light, fresh from the replica.

## Scope
In: the core's settle epoch and `settled` in the view; `mork_core_check_light` and its oracle, flooded afresh from
the replica; the check's second target in the terrain and actor shaders, read back in check runs only; the shot
suite judging every viewpoint of the sky and glow runs, with counts in each shot's log.
Out: D-DN5S2O3ILYK6OQWP's consequence update (the lead's, on main); the flashlight (task 6), whose beams the oracle
walks once they exist; the night frame run (task 7).

## Context & constraints
The design is slice/night DESIGN part 5 and its Storage and API; the plan PLAN.md §5. The rule is the core's
(D-WAITJHUJJGGWCIPM), storage frozen at process init (D-PSG42SGCEEZ762OS), the sky judged by its floor
(D-XYRAJCMSOPZD7246).

### Origin
Promoted from backlog: B-3KNEWSGNVUHM32VD Bring back a GPU never-darker check

### Why
D-DN5S2O3ILYK6OQWP promises that the picture is never darker than the sim, checked in every scene, because perception and stealth are judged on the sim's light: a player who sees darker than the server thinks they do is cheated. Only a CPU test stands in today, which a driver or a shader that darkens passes.

### Notes
D-DN5S2O3ILYK6OQWP asks for a check on every GPU that the picture is never darker than the sim; the spike read back pixels (commit 06f11ca). The core test of corner levels stands in, but does not catch a driver or shader that darkens.


## Next
capi: mork_core_check_light, the check's storage at init, settle_epoch and settled in the view; then the client's second target and the shot suite

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-11 the core's half: the settle epoch, settled, and the check's oracle over the replica (core/src/replica/check.rs), with module tests
