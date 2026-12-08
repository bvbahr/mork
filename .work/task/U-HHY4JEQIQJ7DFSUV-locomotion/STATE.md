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
Continue generic doll playback against resolved DollClips while doll-load supplies the approved typed content. The validated motion-input increment is integrated with the overarching review; this does not close locomotion. Still open: speed-paced gait blending, airborne transitions/hold, lower-body turn/reverse, scripted multi-client evidence and owner visual judgement.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Source-independent increment: Motion::from_state preserves velocity, facing and ground contact; Table and Remotes now use it rather than reconstruct travel from speed/facing. Scripted crowd C ABI remains an adapter, with invalid input refused before mutation. Local shared-lock targeted tests: motion 5/5, actor_table 10/10, c_api 17/17 serial. Actor-table/C API inputs reused the pinned content/assets/fixtures under build/110e7de7b286 while compiling this branch in mork2's own target. Clippy all targets for core/capi passed before the final replica test; formatting/diff check clean. Inline self-review: finite values, widened speed magnitude, stale handles, unchanged-on-error, separate facing/travel and no allocations covered; no independent review claimed. This is input groundwork, not completed gait playback or multi-client visual evidence.
- Full CI at 94f1b5c passed: https://github.com/roobie/mork/actions/runs/48029928093 (Linux check/test/pinned-assets; Windows cross-build). Final core/capi all-target clippy passed, motion unit tests 5/5. These prove the input increment only; locomotion's full criteria remain open.
- Priority-1 independent progress: replaced the stateless same-datagram replica test with capi/src/remotes/tests.rs. Two separately allocated Remotes/Table replicas with different handle generations decode the same scripted idle/walk/run/rise/apex/fall/reverse/stop stream, advance through the real receive and pump order, and compare persistent positions, inputs and palettes per frame. A lifecycle test covers id reincarnation resetting motion, own-actor exclusion and removal by an empty snapshot. Shared-lock targeted remotes tests 2/2 pass; all-target core/capi clippy passes. Pinned test inputs reused from build/110e7de7b286, current code built in mork2 target. Still not multi-client visuals or finished doll gait proof.
- Full CI at 6897deb passed: https://github.com/roobie/mork/actions/runs/48122632829, Linux check/test/assets and Windows cross-build. Separate inline review checked the two-replica test against Actors::pump ordering, own-actor exclusion and local generational identity; no source-choice dependency or new runtime allocation. All locomotion visual/playback criteria remain open.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: source-independent motion is fixed-size and allocation-free; actor-table allocation test passes. Per-frame travel uses stored velocity instead of facing trigonometry; horizontal speed uses hypot. No judged CPU/GPU timings claimed for this increment. Remaining gait/turn/airborne layers and eight-player measurement stay open under this task and slice step 7.

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
