---
phase: finalize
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
- Merged to main at 82180da1; finalizing: the lead reads CI run 48766476312's Scenarios check lines (sky, glow, darkened; drawn in software) for criterion 1 once it ends, then closes the unit
- Criterion 5: the lead accepted the GPU half (the standing frame run's GPU is the merge base's) and filed the CPU half, the frame thread's mean about 0.04 ms over the base's, as a performance backlog item

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Under llvmpipe (MORK_SOFTWARE_RENDER=1), every viewpoint of sky day, night, day-enclosed, night-enclosed and glow, glow-unlit, glow-cave, glow-cave-unlit, glow-hand passes: 0 darker, 0 outside, at most 5.0 % skipped, each shot's `check:` line with its counts; the glowstick sets judged carried pixels (glow corner 10814, glow-cave above 340367), the watched sets actor pixels (glow corner 9878)
- CI: none on the branch, as dispatch is refused from this host; the lead waived the branch's run for main's at the merge push. The first CI run on bvbahr/mork main at or after the merge 82180da1 is run 48766476312, on 82180da1 itself, pending when finalized (2026-12-11)
- Criterion 1's GPU half, on the reference machine, at the tip's shader (98326b7f, its stages as e3e439c3's; glow-cave at e3e439c3), `mise run deploy U-FBJNSHRLHO5E46EF <run>` as check runs, not measured, every run exit 0 (judged, outside, darker per viewpoint):
  - sky-day: near 44363, 0, 0; far 22035, 0, 0; horizon 5314, 0, 0; cave 868065, 0, 0. sky-day-enclosed: enclosed 875429, 0, 0 (0 lit, by design)
  - glow: corner 887118, 0, 0 (10824 carried, 9881 actors); side 887222, 0, 0. glow-unlit: corner 887116, side 887221, 0 outside, 0 darker (0 carried)
  - glow-cave: behind 886046, 0, 0 (628925 carried, 16914 actors); above 885947, 0, 0 (207890 carried). glow-cave-unlit: behind 886048, above 885947, 0 outside, 0 darker
  - glow-hand: corner 887115, 0, 0 (3961 carried); side 887220, 0, 0
  - darkened-terrain: every viewpoint failed for darker pixels (cave 868065 of 868065, worst 7.5 levels); darkened-actors: corner 10163, side 3721 darker, worst 4 levels; both runs pass as the check's own test
  - At most 5.0 % skipped. Logs: $MORK_BUILD/U-FBJNSHRLHO5E46EF-checks/ (glow-cave: -runs/glow-cave/)
  - At the merge of main, 90629217, the night half and the two runs whose seating the merge changed: sky-night: near 44354, 0, 0; far 22136, 0, 0; horizon 5314, 0, 0; cave 868065, 0, 0. sky-night-enclosed: enclosed 875429, 0, 0. glow: corner 887116, 0, 0 (10814 carried, 9869 actors); side 887221, 0, 0. darkened-actors: corner 10159, side 3723 darker, worst 4 levels, failing as it should. Every run exit 0. Logs: $MORK_BUILD/U-FBJNSHRLHO5E46EF-checks/ (98326b7f's glow and darkened-actors under at-98326b7f/)
- Actors' standing product is main's in value, not in text (`bright * 1.0 * shade` for main's `bright * shade`, the 1.0 exact), and rests on that arithmetic and the timing: no shot compares actor pixels' light with the base's, as the crowd run's actors stand in other poses from run to run (its shot differs from the base's on their outlines, by up to 232 levels, and by one level speckled over the terrain). The crowd run at 98326b7f against the merge base, one each: actors' GPU p99 3.74 on both (the histogram bucket's lower bound, which the mean is above), mean 3.758 on both; terrain mean 2.805 against 2.813; the GPU p99 8.00 on both. Logs: $MORK_BUILD/U-FBJNSHRLHO5E46EF-checks/{base,branch}-crowd-try1/
- Core tests: an edit, a carrier's step, or a new epoch between drawing and readback leaves the frame unjudged; a side seen edge-on is skipped; a side on a chunk's face is judged in the chunk in front of it; the capi footprint test asserts the check's storage in the process block (LightCheck::bytes over a full picture)
- Time per shot, judging included: 3.8–17 ms for open views, 78–122 ms for a full 1280x720 shot, on llvmpipe; check runs only
- The same on the reference machine at the tip's shader and the merge (each `check:` line's ms, the judging at that viewpoint, readback included, summed over the frames it waited, of which only the settled one is read back): 20–58 ms for open views (sky's near, far and horizon), 143–218 ms for a full 1280x720 shot (sky's cave and enclosed, every glow and darkened viewpoint); check runs only. Logs: $MORK_BUILD/U-FBJNSHRLHO5E46EF-checks/ (with at-98326b7f/) and -runs/glow-cave/
- Criterion 5, the standing frame run on the reference machine (powersave; display :0 with the compositor off; the run lock held; both checkouts clean), the merge base 8efc4998 against the branch at e3e439c3, interleaved base, branch for five rounds; every run exit 0, none void, others 0.6 to 1.2 % of the CPU during each. p99 (the histogram bucket's lower bound) / mean, in ms:

  | round | side | GPU | terrain | actors | frame thread CPU |
  |---|---|---|---|---|---|
  | 1 | base | 6.72 / 5.41 | 4.10 / 3.36 | 0.68 / 0.62 | 3.49 / 1.53 |
  | 1 | branch | 6.72 / 5.41 | 4.10 / 3.36 | 0.69 / 0.62 | 3.55 / 1.64 |
  | 2 | base | 6.85 / 5.42 | 4.10 / 3.37 | 0.69 / 0.62 | 3.58 / 1.59 |
  | 2 | branch | 6.72 / 5.44 | 4.10 / 3.38 | 0.69 / 0.62 | 3.33 / 1.58 |
  | 3 | base | 6.72 / 5.39 | 4.10 / 3.34 | 0.69 / 0.62 | 3.87 / 1.61 |
  | 3 | branch | 6.78 / 5.28 | 4.10 / 3.25 | 0.68 / 0.62 | 3.55 / 1.60 |
  | 4 | base | 6.66 / 5.37 | 4.10 / 3.33 | 0.69 / 0.62 | 3.87 / 1.58 |
  | 4 | branch | 6.72 / 5.43 | 4.10 / 3.37 | 0.69 / 0.62 | 3.68 / 1.63 |
  | 5 | base | 6.78 / 5.42 | 4.10 / 3.37 | 0.68 / 0.62 | 3.49 / 1.58 |
  | 5 | branch | 6.72 / 5.40 | 4.10 / 3.36 | 0.69 / 0.62 | 3.74 / 1.66 |

  The GPU is unchanged: terrain p99 4.10 on both sides in every round, its mean 3.25 to 3.38 against 3.33 to 3.37, the GPU's 5.28 to 5.44 against 5.37 to 5.42, actors 0.62 on both. The frame thread's CPU p99 is within spread (3.33 to 3.74 against 3.49 to 3.87); its mean is 1.58 to 1.66 against 1.53 to 1.61, the ranges overlapping, but higher by about 0.04 ms on average, as in every sequence against this base since c69b693a (the draw system's mean 173 to 182 us against 166 to 170); not pinned down, filed (Harvest). The pictures are the base's: the frame run's horizon and cave shots, which show no actor, differ from the base's in 0.5 to 0.9 % of their pixels by one level of 255, as two runs of the base differ in 0.3 to 0.4 %. Every p99 is inside D-CBCY4M2MH23FPM7A's budgets, by the buckets' upper bounds: GPU 6.85 at most of 14, terrain 4.16 of 7, actors 0.70 of 4, the frame thread 3.78 of 8; frame interval p99 17.2 to 17.7 ms, mean 16.56 to 16.65 on the 60 Hz screen. Logs: $MORK_BUILD/U-FBJNSHRLHO5E46EF-runs/
  - How the cost went: at d5154be4 terrain cost the branch 0.13 ms at p99 and in the mean (4.22 against 4.10 in five rounds of five), as at 0218c999 (the power fused when the check is off) and 8da6eeea (main's order), five rounds each. Bisected on the same machine, two rounds a build against the base: 33e84185 (the core's half) at the base's 4.10 / 3.34 to 3.35, c69b693a (the client's) at 4.22 / 3.47 to 3.50; 8da6eeea with the terrain stage's text exactly main's at 4.10 / 3.36 to 3.38, with `layout(location = 0)` added still 4.10, with only the product grouped as `bright * (open * face)` 4.22 / 3.49 twice. So the grouping alone cost it, and `lit_surface` now builds main's `albedo * (bright * open * face)` when the check is off. Logs: $MORK_BUILD/U-FBJNSHRLHO5E46EF-runs-d5154be4/, -runs-0218c999/, -runs-8da6eeea/, -bisect/
- The check's GPU variant at e3e439c3, on the reference machine: glow-cave passes, behind 886046 judged (628925 carried, 16914 actors), above 885947 (207890 carried, 6823 actors), 0 outside, 0 darker, exit 0. Logs: $MORK_BUILD/U-FBJNSHRLHO5E46EF-runs/glow-cave/
- At e3e439c3's code, under llvmpipe: sky day, night, day-enclosed, night-enclosed and glow, glow-unlit, glow-cave, glow-cave-unlit, glow-hand pass, 0 outside, 0 darker in every viewpoint; darkened.sh terrain fails every viewpoint (cave 868111 darker, worst 7.5 levels) and darkened.sh actors corner 10138, side 3728 darker, worst 4, as they should
- At 90629217, main merged in: `mise run test` 819 passed; `env -u MORK_OUT mise run check` passes (32 s of 60)
- CI run 48766476312 on 82180da1 passed (linux, windows): in software every sky and glow viewpoint 0 outside, 0 darker; darkened terrain and actors fail as they should

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision (→ D-YFHP4XFISQ2KNXGW): the check judges the light factor a pixel's colour is built from, before the albedo, the shading by facing and occlusion and the fog, as linear brightness inverted to a level; a side by the dimmer of its open voxels; a point within 0.01 voxel of two sides, or on a side seen edge-on, is skipped. What is built from the factor after it, and the driver's colour path, is not judged; --check-darken proves the readback and the judging, not that. Nor is the standing run's product: a check run builds the colour from the light factor apart, a standing run from one fused product with no such factor, so the check costs the standing frame nothing, and a fault in the standing `lit_surface` alone passes every check
- [x] backlog (→ B-SNPNB7R6DVM4DI5W): a standing guard for the check's limit above: a check run's colour shot held against a standing run's at the same viewpoint, so a fault in the standing `lit_surface` alone fails
- [x] decision (→ D-XDQ52J3CWCCNGQVL): a check run holds the camera at each viewpoint until a settled frame is judged (content's camera.check_settle_frames, 120), and shoots that frame; a viewpoint never judged, a frame judging no pixel, skipping over 10 % of them or reaching outside what is held, fails the run, as does a set judging none of the lit, carried or actor pixels it is made to show
- [x] decision (→ D-SGIRYXJVJZWNP2F5): the core takes the light curve's exponent for the check from MorkConfig at init, which the client fills from the same content its shaders read, never from the frame judged. The view content is client-local and the core keeps none of it (mork_core_load_settings hands it to the client), so the exponent remains the client's word, given once; holding it to content the core reads itself would need the core to load view.json at init, a call for the lead
- [x] perf (→ slice/night's Evidence, task/check's line): a standing run draws with main's light product, the check's split only in the check variant (light_check.h's `lit_surface`, `lit_hue`, `lit_checked`), so the standing frame run's GPU on the reference machine is the merge base's (terrain p99 4.10 against 4.10 in five interleaved rounds); the pump's settled() costs a counter, not a scan of the columns; the frame thread's CPU mean is about 0.04 ms over the base's, inside its p99 spread (backlog below); a check run's judging takes 3.8–17 ms a shot for open views and 78–122 ms for a full 1280x720 one on llvmpipe, 20–58 and 143–218 ms on the reference machine, outside any measured run
- [x] backlog (→ B-XOSUYHHCYGKILRNI): (perf) with the check, the standing frame run's frame thread costs about 0.04 ms more in the mean on the reference machine, inside its p99 spread: the draw system's mean 173–182 µs against the merge base's 166–170 in five interleaved rounds, as in every sequence against that base since the client's half; not pinned down
- [x] learning (→ L-PVU7ITZVPDPI4CKO): on the reference machine the terrain stage's light product grouped as `albedo * (bright * (open * face))` cost 0.13 ms of terrain GPU time at p99 and in the mean over `albedo * (bright * open * face)`, the same picture: the fragment stage's cost there moves with how its arithmetic is written, so a change to a world stage, even one that computes the same, is measured there before it is called free (client/src/light_check.h#lit_surface)
- [x] backlog (→ B-H6XZJUZCOXHGH222): deploy.sh refused a valid run once (`deploy: usage`, exit 2, "frame" among the runs it listed), nothing having run: its name check `printf … | grep -qx` under pipefail fails when grep quits on the match before printf has written the rest of the list; a rerun went through
- [x] learning (→ L-AGHWREHTL34TKUEY): a face whose plane passes through the eye still gets fragments under llvmpipe, with its corners' point and light extrapolated anywhere along its line: glow-cave's "above" viewpoint (eye at x -156.0 m) gave two pixels drawn 0 on open air lit 2
- [x] learning (→ L-PQ2UN7CDNJBJLQHO): a side on a chunk's face at the edge of what is held has its rasterized point a hair past the face as often as not, in the chunk behind it; the check sorts a sample within EDGE_MARGIN of a chunk's face into the chunk on the eye's side of it, by the sign of the view along that axis, the one whose open voxel it shows, at any angle (sky's horizon viewpoint had one such pixel)
- [x] backlog (→ B-HK3OLOIETZ2RL25M): an actor's surface is lit by its body's voxel; a fragment outside it may read darker than the sim there, which no shot shows yet
- [x] backlog (→ B-6XZFVQURLEJKCXY5): no check shot sits between the sky's phases, where a mixed sky hue below full value would test the hue path; add a dusk viewpoint to a sky set
- [x] process (→ L-7AXGZLQWRJYLKZRV, the practice recorded; no process change): a deploy from a checkout must not overlap a local test or a commit in that checkout: they share its build folder and the stamp, so a commit during a deploy's build has its stamp refuse the bundle, and a test during it finds the client binary half rebuilt (two check runs and a test failed so here, none for the code)

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-11 the core's half: the settle epoch, settled, and the check's oracle over the replica (core/src/replica/check.rs), with module tests
- 2026-12-11 the client's half: mork_core_check_light, the check's second target in the terrain and actor shaders, the camera held at a viewpoint until a settled frame is judged, sky.sh and glow.sh as check runs, darkened.sh, and the glow and darkened runs in CI
- 2026-12-11 review-step5.md's fixes: the check's storage in the process block, counted in the footprint; the curve's exponent from the core's config; a frame or set that proves too little fails; the epoch raised where the change is; the pending columns counted; the frame run on the reference machine pending its compositor
- 2026-12-11 review-step5-verify.md's fixes: a side on a chunk's face sorted by the near axis, grazing views tested; the check's size counted without filling its order; the check a named struct; criterion 1 says CI draws in software and the GPU half is the reference machine's
- 2026-12-11 the sky, glow and darkened check runs on the reference machine's GPU, at 13a3d9a2: all pass, the darkened ones failing as they should
- 2026-12-11 the standing frame run on the reference machine, its compositor now off: the merge base against the tip in five interleaved rounds, none void; terrain 0.13 ms dearer, every budget held
- 2026-12-11 the world stages draw main's light product outside check runs: the cost bisected to the product's grouping, and at e3e439c3 the standing frame run's GPU is the merge base's in five interleaved rounds; glow-cave's check passes on the reference machine's GPU
- 2026-12-11 review round 3's fixes: the sky-day, glow and darkened check runs again on the reference machine at the tip's shader, all as before; the standing product stated as the check's limit; the actors' product resting on its arithmetic and the crowd run's timing; the CPU mean filed, the branch's CI waived by the lead
- 2026-12-11 main merged in (task/avatar-measure, suite-stamp, task/shot-out, digest-gate): the tests' config shared in capi/tests/common with the check's fields; is_at_rest and has_tasks_out left ungated, as settled() needs them outside tests; the darkened runs kept in main's run lists; glow.sh and darkened.sh seat their watched player by main's frames_seats
- 2026-12-11 sky-night, sky-night-enclosed, glow and darkened-actors on the reference machine at the merge: all as they should
- 2026-12-11 merged to main: check and test passed on the merge (/scratch/agent1/mork/merge-check-check.log, merge-check-test.log; the suite took 82 s of 151 on the build host)
- 2026-12-11 phase execute → finalize
- 2026-12-11 finalize: Harvest recorded as D-YFHP4XFISQ2KNXGW, D-XDQ52J3CWCCNGQVL, D-SGIRYXJVJZWNP2F5, L-PVU7ITZVPDPI4CKO, L-AGHWREHTL34TKUEY, L-PQ2UN7CDNJBJLQHO, L-7AXGZLQWRJYLKZRV and five backlog items; the perf line carried to slice/night; CI run 48766476312 on 82180da1 pending
- 2026-12-11 finalize review's fixes: the reference machine's judging time in Evidence, D-YFHP4XFISQ2KNXGW and D-XDQ52J3CWCCNGQVL structural, D-DN5S2O3ILYK6OQWP pointing at the GPU check, the deploy rule in AGENTS.md
