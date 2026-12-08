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
The assembled doll and loader are on main. Keep one actor table and one motion input for dolls and mobs. The clip-map source remains an owner decision; source-independent derivation and transport-to-table wiring can advance without it. Work is inline in mork2; do not use the copied worktrees pointing at mork.


## Next
Input increment at 94f1b5c is reviewed inline and CI-green on task/avatar-motion-inline, not merged. Continue with gait/airborne/turn playback once the doll-clips source is settled; review sheet /home/agent1/.local/state/dert/shelf/-home-agent1-devel-mork2/avatar-inline/avatar.ask.json, question doll-clips-after-investigation. Do not close this task on the stateless motion test: it still needs playback-state replicas, scripted idle/walk/run/jump and owner shots. Integrating this branch would be merge 3 of 3, requiring the overarching review.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Source-independent increment: Motion::from_state preserves velocity, facing and ground contact; Table and Remotes now use it rather than reconstruct travel from speed/facing. Scripted crowd C ABI remains an adapter, with invalid input refused before mutation. Local shared-lock targeted tests: motion 5/5, actor_table 10/10, c_api 17/17 serial. Actor-table/C API inputs reused the pinned content/assets/fixtures under build/110e7de7b286 while compiling this branch in mork2's own target. Clippy all targets for core/capi passed before the final replica test; formatting/diff check clean. Inline self-review: finite values, widened speed magnitude, stale handles, unchanged-on-error, separate facing/travel and no allocations covered; no independent review claimed. This is input groundwork, not completed gait playback or multi-client visual evidence.
- Full CI at 94f1b5c passed: https://github.com/roobie/mork/actions/runs/48029928093 (Linux check/test/pinned-assets; Windows cross-build). Final core/capi all-target clippy passed, motion unit tests 5/5. These prove the input increment only; locomotion's full criteria remain open.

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
