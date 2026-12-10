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
Read the GPU job's check lines into Evidence, from a dispatched run or, if dispatch is refused, main's push CI at merge

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Under llvmpipe (MORK_SOFTWARE_RENDER=1), every viewpoint of sky day, night, day-enclosed, night-enclosed and glow, glow-unlit, glow-cave, glow-cave-unlit, glow-hand: 0 darker, each shot's `check:` line with its counts; CI's GPU job not yet run
- darkened.sh terrain: 868111 of 868111 judged darker in the cave shot, worst 7.5 levels; darkened.sh actors: 10167 darker, worst 4 levels; both runs fail, as they should
- Core tests: an edit, a carrier's step, or a new epoch between drawing and readback leaves the frame unjudged; a side seen edge-on is skipped
- Time per shot, judging included: 4–14 ms for open views, 60–143 ms for a full 1280x720 shot, on llvmpipe; check runs only. A standing run pays one scalar pow per terrain and actor fragment, unmeasured here (no display)
- `env -u MORK_OUT mise run check` passes; `mise run test`: 800 passed

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: the check judges the light a pixel's colour is built from, before the shading by facing and occlusion and before fog, as linear brightness inverted to a level; a side by the dimmer of its open voxels; a point within 0.01 voxel of two sides, or on a side seen edge-on, is skipped
- [ ] decision: a check run holds the camera at each viewpoint until a settled frame is judged (content's camera.check_settle_frames, 120), and shoots that frame; a viewpoint never settled fails the run
- [ ] decision: the oracle's storage is heap-allocated once at init, sized by MorkConfig.check_pixels, not in the process block: only check runs pay for it
- [ ] learning: a face whose plane passes through the eye still gets fragments under llvmpipe, with its corners' point and light extrapolated anywhere along its line: glow-cave's "above" viewpoint (eye at x -156.0 m) gave two pixels drawn 0 on open air lit 2
- [ ] backlog: an actor's surface is lit by its body's voxel; a fragment outside it may read darker than the sim there, which no shot shows yet

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-11 the core's half: the settle epoch, settled, and the check's oracle over the replica (core/src/replica/check.rs), with module tests
- 2026-12-11 the client's half: mork_core_check_light, the check's second target in the terrain and actor shaders, the camera held at a viewpoint until a settled frame is judged, sky.sh and glow.sh as check runs, darkened.sh, and the glow and darkened runs in CI
