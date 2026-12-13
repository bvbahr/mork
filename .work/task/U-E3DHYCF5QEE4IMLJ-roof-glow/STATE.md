---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-13
success_criteria:
  - The cause of the bright spot the owner saw on a flat roof from afar (gone up close) is found and named, with a reproduction
  - The spot no longer appears at any distance, shown by before/after shots from the same far and near viewpoints
  - check and test pass
---

# task/roof-glow

## Purpose
The owner saw a bright, blurred spot on a flat grey roof from afar that is gone up close (shots `/opt/coding/share/mork/roof-glow/`): a far-view render defect the shared world's demo shows.

## Scope
In: finding the cause and fixing it where it lives.
Out: other far-view looks no one has reported.

## Context & constraints
Seen on the demo (main 6aba8deb, one-zombie content) at dusk or night. Candidates the records name: carried light blended across voxel corners (D-POPK6KKQKG2YHS3Z), coarse terrain meshes by distance (D-ZNEPML7YU2PGJMU4), fog by sky light (L-5GIKIV5HAOJP4F54), light rendered never darker than the sim (D-DN5S2O3ILYK6OQWP).


## Next
Review follow-ups applied on `task/roof-glow`; ready to merge.

## Evidence
- **Cause:** `Mesher::mesh_coarse` (`core/src/world/mesh.rs`) pooled every non-opaque voxel in a coarse cell into one `Cell::light` and lit every exposed face of the cell with `brighter(own.light, front.light)`. When a 1-voxel-thick opaque roof slab (e.g. `plot(1, 0)` in the demo world, `terrain_seed = 1618033988749`, 2-storey brick building centred at `(90.2, 26.5, 29.5)` m, `roof = 53`) shares a coarse cell (`y ∈ {52, 53}` at level 1, `y ∈ {52..=55}` at level 2) with the lit indoor air and ceiling lamp directly underneath (`y = 52`), `own.light` carried the indoor block light (up to emission 14) through the opaque roof onto its exterior `+y` face. At night/dusk, white block light outshone dim moonlight, showing as a bright whitish spot on the grey roof; walking closer switched the chunk to fine meshing (level 0), where the roof's `+y` face reads only the air above it, making the spot disappear.
- **Proof & fix:** Changed only `Mesher::coarse_slice` (`core/src/world/mesh.rs`) to compute `face_light` per exposed face by walking inward along `-normal` in each `(u, v)` column of the cell and stopping at the first opaque voxel (fast-pathed when `own.full` or `brighter(own.light, front.light) == front.light`). Every open voxel against the coarse face and every unoccluded fine face it stands for stays at least as bright as the sim (`LightCheck` passed with 0 darker pixels across all viewpoints), while solid roofs and walls no longer leak light across them.
- **Before/after shots** (night, `start_hour = 0`, `plot(1, 0)` centred at `[90.2, 26.5, 29.5]`, `--check-light` 0 darker on all viewpoints; folder http://10.11.1.21:8765/_/s/mfkqvdwgia):
  - `far` (`[60.0, 50.0, 82.0]` → `[90.2, 26.5, 29.5]`, coarse level 1): before `/opt/coding/share/mork/roof-glow/before/far.png` (bright spot on roof, 5001 runs), after `/opt/coding/share/mork/roof-glow/after/far.png` (uniform grey roof, 4990 runs).
  - `far-wide` (`[42.0, 56.0, 114.0]` → `[90.2, 26.5, 29.5]`, coarse level 1): before `/opt/coding/share/mork/roof-glow/before/far-wide.png` (bright spot on roof, 3764 runs), after `/opt/coding/share/mork/roof-glow/after/far-wide.png` (uniform grey roof, 3756 runs).
  - `near` (`[76.0, 38.0, 50.0]` → `[90.2, 26.5, 29.5]`, fine level 0): before `/opt/coding/share/mork/roof-glow/before/near.png` (no spot), after `/opt/coding/share/mork/roof-glow/after/near.png` (no spot, identical).
- **Tests & checks:**
  - Updated `core/src/world/mesh.rs#a_coarse_face_is_no_darker_than_the_voxels_it_stands_for_are_lit_from` to exclude open voxels hidden behind an opaque barrier inside the cell, and added `core/src/world/mesh.rs#a_coarse_face_does_not_leak_light_across_an_opaque_barrier` covering roof (+y), ceiling (-y), on-roof lamp (+y), and vertical wall (+x) at levels 1 and 2.
  - `mise run check`: passed in 24 s (of 60 s budget).
  - `mise run test`: passed in 137 s unmeasured (971 Rust tests, 9 doc tests, C unit/UI/client/window/ASan tests all green).
- Merged at d3bf1596; merged check 20 s, suite 106 s; astra review: merge (mork.roof-glow-review.01M9R1EHK05AX72CJ143MSZMYX.5.md)

## Harvest
- [x] learning (L-G56MHJOWLCUEHUWH): coarse terrain cells pooled without checking opaque barriers leak light across 1-voxel roofs and walls whenever a barrier shares a coarse cell with a lit interior, because whole-cell light pooling carries indoor light onto the exterior coarse face (core/src/world/mesh.rs#face_light)
- [x] backlog (B-2UCBQM7BGHF5YQMI): assess the visible impact of carried-light leaks through a 1-voxel opaque roof or wall when a carrier stands directly behind it at coarse distance; whole-cell pooling of carried light is confirmed at `core/src/world/light.rs#pool` (814–834) and `client/src/terrain.c#carried_light` (216–229)
- [x] perf (closing commit; the review judged the bounded extra reads not to need a measured run): kept `Cell` unchanged and gated `face_light` behind `!own.full && brighter(own.light, lit) != lit` so full cells and outdoor cells where `front.light` already dominates do zero extra reads, and uniform roofs now greedy-merge into slightly fewer coarse runs (5001→4990, 3764→3756); no reference-machine measured run or `mesh_job::bench` run was taken on this branch (left to the lead if warranted).

## Log
- 2026-12-13 initialized
- 2026-12-13 owner (drop 20261213-152319): weird 'light' spot on a flat grey roof that disappears when approaching; shots /opt/coding/share/mork/roof-glow/
- 2026-12-13 phase initialize → execute
- 2026-12-13 reproduced on demo `plot(1, 0)` roof at night, proved coarse `Cell::light` leaked ceiling lamp block light through the 1-voxel opaque roof slab, fixed with per-face opaque-occluded sampling (`face_light`), verified before/after shots and full check/test suite
- 2026-12-13 applied review follow-ups: published shot paths and folder link in Evidence, updated coarse-face lighting comments in `core/src/replica/check.rs`, trimmed Harvest learning to cause/why, noted confirmed carried-light whole-cell pooling in Harvest backlog
- 2026-12-13 phase execute → finalize
