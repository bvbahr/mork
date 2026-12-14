---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - '`night::a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit` (`server/tests/night.rs#a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit`) is folded into a `capi`/`core` unit test or `server/tests/night.rs#every_client_sees_the_glowstick_wielded_and_night_hunt`, and its entry in `server/tests/servers.txt` is removed (~3.3 s saved).'
  - Measured suite run on the measuring host (`mise run suite-measure`) confirms the headroom recovery.
  - night's partial-frame test runs without a server of its own, and its servers.txt entry is gone
  - the counted suite on the measuring host has at least 10 s of headroom under its 151 s budget, from folds that keep every guarantee
---

# task/suite-headroom

## Purpose
Win back suite headroom before predict-build's tests land: the counted suite is at 147 s of 151 (review 46)

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-4VDZZNUIRAN3L36H Suite headroom: fold night partial-frame test

### Why
Overarching review 45 (finding 11): the counted suite on the measuring host is back to 149 s of its 151 s budget, measured before `each-way-100` was dropped (2 s / 1.3% headroom; `review-overarching-2026-12-13-suite-measured.md`). `night::a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit` (`server/tests/servers.txt:102`) adds a standalone server (~3.3 s) that no longer holds under `AGENTS.md` Adding a test.

### Done-when
- `night::a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit` (`server/tests/night.rs#a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit`) is folded into a `capi`/`core` unit test or `server/tests/night.rs#every_client_sees_the_glowstick_wielded_and_night_hunt`, and its entry in `server/tests/servers.txt` is removed (~3.3 s saved).
- Measured suite run on the measuring host (`mise run suite-measure`) confirms the headroom recovery.

### Notes
- predict-walk task 2 dropped `each-way-100` (d0e41cac, about 15 s of suite time); predict-build's PLAN and DESIGN name `rtt-100` alone since 43c1a7ac.
- `B-4SWJ5N2RWJ2GKI2X` (batching single-voxel `Way::lay`) further trims `scenarios::walk`.
- Remember `AGENTS.md` Adding a test item 5: enforce pre-merge `mise run suite-measure` when a unit lengthens non-Rust steps (which grew +2 s across `measurement glue`, `rust doc tests`, and `window play` in review 45's range).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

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
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
