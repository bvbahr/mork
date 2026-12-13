---
created: 2026-12-13
priority: '1'
---

# B-4VDZZNUIRAN3L36H Suite headroom: fold night partial-frame test

## Why
Overarching review 45 (finding 11): the counted suite on the measuring host is back to 149 s of its 151 s budget, measured before `each-way-100` was dropped (2 s / 1.3% headroom; `review-overarching-2026-12-13-suite-measured.md`). `night::a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit` (`server/tests/servers.txt:102`) adds a standalone server (~3.3 s) that no longer holds under `AGENTS.md` Adding a test.

## Done-when
- `night::a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit` (`server/tests/night.rs#a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit`) is folded into a `capi`/`core` unit test or `server/tests/night.rs#every_client_sees_the_glowstick_wielded_and_night_hunt`, and its entry in `server/tests/servers.txt` is removed (~3.3 s saved).
- Measured suite run on the measuring host (`mise run suite-measure`) confirms the headroom recovery.

## Notes
- predict-walk task 2 dropped `each-way-100` (d0e41cac, about 15 s of suite time); predict-build's PLAN and DESIGN name `rtt-100` alone since 43c1a7ac.
- `B-4SWJ5N2RWJ2GKI2X` (batching single-voxel `Way::lay`) further trims `scenarios::walk`.
- Remember `AGENTS.md` Adding a test item 5: enforce pre-merge `mise run suite-measure` when a unit lengthens non-Rust steps (which grew +2 s across `measurement glue`, `rust doc tests`, and `window play` in review 45's range).
