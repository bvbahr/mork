---
phase: execute
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - 'slice/avatar PLAN.md step 3''s done-when criteria hold: two replicas fed the same snapshot stream derive identical states per tick; a scenario takes a scripted player through idle, walk, run and jump; shots from a second client'
  - CI green on the branch
---

# task/locomotion

## Purpose
A doll moves by its gaits: the derived motion replaces table::Locomotion, with gaits, the airborne hold, the lower-body turn and reverse, fed by remotes

## Scope
In: replicated-state motion input, table/remotes integration, doll gaits, airborne hold, lower-body turn and reverse; deterministic replica tests and scripted multi-client evidence.
Out: pitch, action, first-person anchoring, and selecting the unresolved doll clip-map source.

## Context & constraints
The assembled doll and loader are on main. Keep one actor table and one motion input for dolls and mobs. The owner approved typed per-kind clip content on avatar-inline; its implementation belongs to doll-load, while source-independent mechanisms and transport-to-table tests advance here. Work is inline in mork2; do not use the copied worktrees pointing at mork.


## Next
Continue on task/avatar-gaits-inline from CI-green aaf9cdd: complete airborne hold/landing blends and lower-body turn/reverse with content-owned tuning, then the scripted multi-client proof. Review and integrate independently useful increments under normal gates; next main merge is 3 of 3 since eed9da3 and requires overarching review. The standing-shot owner judgement and localhost SSH issue do not block this code work.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Source-independent increment: Motion::from_state preserves velocity, facing and ground contact; Table and Remotes now use it rather than reconstruct travel from speed/facing. Scripted crowd C ABI remains an adapter, with invalid input refused before mutation. Local shared-lock targeted tests: motion 5/5, actor_table 10/10, c_api 17/17 serial. Actor-table/C API inputs reused the pinned content/assets/fixtures under build/110e7de7b286 while compiling this branch in mork2's own target. Clippy all targets for core/capi passed before the final replica test; formatting/diff check clean. Inline self-review: finite values, widened speed magnitude, stale handles, unchanged-on-error, separate facing/travel and no allocations covered; no independent review claimed. This is input groundwork, not completed gait playback or multi-client visual evidence.
- Full CI at 94f1b5c passed: https://github.com/roobie/mork/actions/runs/48029928093 (Linux check/test/pinned-assets; Windows cross-build). Final core/capi all-target clippy passed, motion unit tests 5/5. These prove the input increment only; locomotion's full criteria remain open.
- Priority-1 independent progress: replaced the stateless same-datagram replica test with capi/src/remotes/tests.rs. Two separately allocated Remotes/Table replicas with different handle generations decode the same scripted idle/walk/run/rise/apex/fall/reverse/stop stream, advance through the real receive and pump order, and compare persistent positions, inputs and palettes per frame. A lifecycle test covers id reincarnation resetting motion, own-actor exclusion and removal by an empty snapshot. Shared-lock targeted remotes tests 2/2 pass; all-target core/capi clippy passes. Pinned test inputs reused from build/110e7de7b286, current code built in mork2 target. Still not multi-client visuals or finished doll gait proof.
- Full CI at 6897deb passed: https://github.com/roobie/mork/actions/runs/48122632829, Linux check/test/assets and Windows cross-build. Separate inline review checked the two-replica test against Actors::pump ordering, own-actor exclusion and local generational identity; no source-choice dependency or new runtime allocation. All locomotion visual/playback criteria remain open.
- First playback increment implemented: DollClips selects neighbouring speed-authored gaits, Doll::compose_pose samples one normalized phase and blends by speed (idle below the lowest gait's authored speed), and the table advances that phase by distance over the blended stride only while grounded. No content-name branches or extra render path. Added authored-speed/midpoint pose tests and table distance/airborne-phase checks. No tests run on-host for this increment; CI is the validator. Airborne blend/transitions, turn/reverse and multi-client screenshots remain pending.
- GH run 48134393265 caught manual_midpoint lint errors in the new gait tests before the Linux suite ran. Replaced arithmetic averages with f64::midpoint; no lint waiver and no on-host validation. Dispatching a fresh full CI run for the corrected source.
- Corrected gait source aaf9cdd passed full GH CI 48135091821 (Linux check/test/assets and Windows cross-build). No on-host tests/clippy were used for this increment; CI caught and verified the test midpoint correction. This proves first gait blending/pacing only, not the remaining airborne/turn/reverse or owner visual criteria.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: source-independent motion is fixed-size and allocation-free; actor-table allocation test passes. Per-frame travel uses stored velocity instead of facing trigonometry; horizontal speed uses hypot. No judged CPU/GPU timings claimed for this increment. Remaining gait/turn/airborne layers and eight-player measurement stay open under this task and slice step 7.
- [ ] perf: gait selection is a slice search and uses existing scratch poses, with no new per-frame allocation or table. Interior speed blends add sampling/slerp work; endpoint gaits avoid the second sample. No timings claimed; allocation tests run in CI and the slice's eight-player rob1 measurements remain required (formal deploy currently blocked by localhost SSH authentication).

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
