---
phase: execute
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - The check passes on every sky and glow shot of CI's scenarios, drawn in software, and of the same check runs on the reference machine's GPU, by day and by night, with and without the glowstick, each set judging the lit, carried and actor pixels it is made to show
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
- At merge, the lead reads CI's Scenarios check lines (sky, glow, darkened; drawn in software, as the local runs are) from main's push CI into Evidence for criterion 1, as dispatch is refused from this host
- Criterion 5's "standing frame run unchanged" holds for the CPU but not to the letter for the GPU: the standing run pays about 0.13 ms of terrain GPU time against the merge base, outside run-to-run spread and far inside the budgets (Evidence). Whether that cost is accepted as the check's standing price (a decision, the criterion read as "no check work outside check runs"), or the shader keeps its fused curve when the check is off, is the lead's call at merge, the owner's if it touches the budget's reading
- Then finalize: Harvest promoted or dropped, the perf line carried to slice/night

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Under llvmpipe (MORK_SOFTWARE_RENDER=1), every viewpoint of sky day, night, day-enclosed, night-enclosed and glow, glow-unlit, glow-cave, glow-cave-unlit, glow-hand passes: 0 darker, 0 outside, at most 5.0 % skipped, each shot's `check:` line with its counts; the glowstick sets judged carried pixels (glow corner 10814, glow-cave above 340367), the watched sets actor pixels (glow corner 9878); CI's software scenarios pending (Next)
- Criterion 1's GPU half, on the reference machine (AMD VERDE, radeonsi, Mesa 25.0.7), branch tip 13a3d9a2, `mise run deploy U-FBJNSHRLHO5E46EF <run>`, every run exit 0 (judged, outside, darker per viewpoint):
  - sky-day: near 44362, 0, 0; far 22035, 0, 0; horizon 5314, 0, 0; cave 868065, 0, 0. sky-night the same viewpoints: 44366, 22033, 5314, 868065 judged, 0 outside, 0 darker
  - sky-day-enclosed and sky-night-enclosed: enclosed 875429, 0, 0 (0 lit, by design)
  - glow: corner 887118, 0, 0 (10826 carried, 9883 actors); side 887222, 0, 0. glow-unlit: corner 887117, side 887222, 0 outside, 0 darker (0 carried)
  - glow-cave: above 885947, 0, 0 (207894 carried); behind 886048, 0, 0 (628931 carried). glow-cave-unlit: above 885947, behind 886046, 0 outside, 0 darker
  - glow-hand: corner 887117, 0, 0 (3973 carried); side 887221, 0, 0
  - darkened-terrain: every viewpoint failed for darker pixels (cave 868065 of 868065, worst 7.5 levels); darkened-actors: corner 10165, side 3734 darker, worst 4 levels; both runs pass as the check's own test
  - At most 5.0 % skipped; judging takes 31–58 ms a shot for open views and 133–231 ms for full ones there. Logs: $MORK_BUILD/324797ea12d6/deploy/U-FBJNSHRLHO5E46EF-13a3d9a281/
- darkened.sh terrain: 868111 of 868111 judged darker in the cave shot, worst 7.5 levels; darkened.sh actors: 10174 darker, worst 4 levels; both runs fail for a darker pixel, as they should
- Core tests: an edit, a carrier's step, or a new epoch between drawing and readback leaves the frame unjudged; a side seen edge-on is skipped; a side on a chunk's face is judged in the chunk in front of it; the capi footprint test asserts the check's storage in the process block (LightCheck::bytes over a full picture)
- Time per shot, judging included: 3.8–17 ms for open views, 78–122 ms for a full 1280x720 shot, on llvmpipe; check runs only
- `env -u MORK_OUT mise run check` passes; `mise run test`: 802 passed
- Criterion 5, the standing frame run on the reference machine (i7-6820HQ, powersave; AMD VERDE, radeonsi, Mesa 25.0.7; display :0 with the compositor off; the run lock held; both checkouts clean), the merge base 8efc4998 against the branch tip d5154be4, interleaved base, branch for five rounds; every run exit 0, none void, others 0.7 to 1.3 % of the CPU during each. p99 (the histogram bucket's lower bound) / mean, in ms:

  | round | side | GPU | terrain | actors | frame thread CPU |
  |---|---|---|---|---|---|
  | 1 | base | 6.78 / 5.42 | 4.10 / 3.37 | 0.69 / 0.62 | 3.42 / 1.53 |
  | 1 | branch | 6.91 / 5.54 | 4.22 / 3.49 | 0.69 / 0.62 | 3.65 / 1.62 |
  | 2 | base | 6.78 / 5.40 | 4.10 / 3.36 | 0.69 / 0.62 | 3.62 / 1.55 |
  | 2 | branch | 6.91 / 5.56 | 4.22 / 3.51 | 0.69 / 0.62 | 3.52 / 1.57 |
  | 3 | base | 6.72 / 5.41 | 4.10 / 3.36 | 0.69 / 0.62 | 3.71 / 1.59 |
  | 3 | branch | 6.85 / 5.56 | 4.22 / 3.51 | 0.69 / 0.62 | 3.71 / 1.62 |
  | 4 | base | 6.78 / 5.43 | 4.10 / 3.38 | 0.69 / 0.62 | 3.30 / 1.58 |
  | 4 | branch | 6.91 / 5.52 | 4.22 / 3.47 | 0.69 / 0.62 | 3.52 / 1.57 |
  | 5 | base | 6.78 / 5.37 | 4.10 / 3.32 | 0.69 / 0.62 | 3.20 / 1.58 |
  | 5 | branch | 6.91 / 5.54 | 4.22 / 3.49 | 0.69 / 0.62 | 3.26 / 1.62 |

  Terrain costs the branch one bucket at p99 in every round (4.22 against 4.10) and 0.13 ms in the mean (3.47 to 3.51 against 3.32 to 3.38), the GPU likewise (5.52 to 5.56 against 5.37 to 5.43): outside the spread of either side, the scalar pow of the light factor the terrain shader now takes apart from the albedo's. Actors' GPU time is unchanged; the frame thread's CPU is within spread (p99 3.20 to 3.71 against 3.26 to 3.71, mean 1.53 to 1.59 against 1.57 to 1.62). Every p99 is inside D-CBCY4M2MH23FPM7A's budgets, by the buckets' upper bounds: GPU 6.97 at most of 14, terrain 4.29 of 7, actors 0.70 of 4, the frame thread 3.74 of 8; frame interval p99 17.2 to 18.2 ms, mean 16.58 to 16.66 on the 60 Hz screen. Logs: $MORK_BUILD/U-FBJNSHRLHO5E46EF-runs/

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: the check judges the light factor a pixel's colour is built from, before the albedo, the shading by facing and occlusion and the fog, as linear brightness inverted to a level; a side by the dimmer of its open voxels; a point within 0.01 voxel of two sides, or on a side seen edge-on, is skipped. What is built from the factor after it, and the driver's colour path, is not judged; --check-darken proves the readback and the judging, not that
- [ ] decision: a check run holds the camera at each viewpoint until a settled frame is judged (content's camera.check_settle_frames, 120), and shoots that frame; a viewpoint never judged, a frame judging no pixel, skipping over 10 % of them or reaching outside what is held, fails the run, as does a set judging none of the lit, carried or actor pixels it is made to show
- [ ] decision: the core takes the light curve's exponent for the check from MorkConfig at init, which the client fills from the same content its shaders read, never from the frame judged. The view content is client-local and the core keeps none of it (mork_core_load_settings hands it to the client), so the exponent remains the client's word, given once; holding it to content the core reads itself would need the core to load view.json at init, a call for the lead
- [ ] perf: a standing run pays one scalar pow per terrain and actor fragment, the light factor encoded apart from the albedo so a check run can read it; the pump's settled() costs a counter, not a scan of the columns; a check run's judging takes 4–17 ms a shot for open views and 78–122 ms for a full 1280x720 one on llvmpipe, outside any measured run; on the reference machine the pow costs the standing frame run 0.13 ms of terrain GPU time (p99 4.22 against 4.10, mean 3.47 to 3.51 against 3.32 to 3.38, five interleaved rounds against the merge base), actors and the frame thread unchanged, every p99 inside its budget. Gap: the cost could be dropped from runs that do not check by keeping the fused curve (pow of albedo and light together, the same picture) when the check is off, at the price of two shader forms (Next)
- [ ] learning: a face whose plane passes through the eye still gets fragments under llvmpipe, with its corners' point and light extrapolated anywhere along its line: glow-cave's "above" viewpoint (eye at x -156.0 m) gave two pixels drawn 0 on open air lit 2
- [ ] learning: a side on a chunk's face at the edge of what is held has its rasterized point a hair past the face as often as not, in the chunk behind it; the check sorts a sample within EDGE_MARGIN of a chunk's face into the chunk on the eye's side of it, by the sign of the view along that axis, the one whose open voxel it shows, at any angle (sky's horizon viewpoint had one such pixel)
- [ ] backlog: an actor's surface is lit by its body's voxel; a fragment outside it may read darker than the sim there, which no shot shows yet
- [ ] backlog: no check shot sits between the sky's phases, where a mixed sky hue below full value would test the hue path; add a dusk viewpoint to a sky set

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-11 the core's half: the settle epoch, settled, and the check's oracle over the replica (core/src/replica/check.rs), with module tests
- 2026-12-11 the client's half: mork_core_check_light, the check's second target in the terrain and actor shaders, the camera held at a viewpoint until a settled frame is judged, sky.sh and glow.sh as check runs, darkened.sh, and the glow and darkened runs in CI
- 2026-12-11 review-step5.md's fixes: the check's storage in the process block, counted in the footprint; the curve's exponent from the core's config; a frame or set that proves too little fails; the epoch raised where the change is; the pending columns counted; the frame run on the reference machine pending its compositor
- 2026-12-11 review-step5-verify.md's fixes: a side on a chunk's face sorted by the near axis, grazing views tested; the check's size counted without filling its order; the check a named struct; criterion 1 says CI draws in software and the GPU half is the reference machine's
- 2026-12-11 the sky, glow and darkened check runs on the reference machine's GPU, at 13a3d9a2: all pass, the darkened ones failing as they should
- 2026-12-11 the standing frame run on the reference machine, its compositor now off: the merge base against the tip in five interleaved rounds, none void; terrain 0.13 ms dearer, every budget held
