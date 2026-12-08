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
A doll moves by its gaits: the derived motion (actors::motion::Motion) replaces the table's Locomotion, with gaits, the airborne hold, the lower-body turn and reverse, fed by remotes

## Scope
In: replicated-state motion input, table/remotes integration, doll gaits, airborne hold, lower-body turn and reverse; deterministic replica tests and scripted multi-client evidence.
Out: pitch, action, first-person anchoring, and selecting the unresolved doll clip-map source.

## Context & constraints
The assembled doll and loader are on main. Keep one actor table and one motion input for dolls and mobs. The owner approved typed per-kind clip content on avatar-inline; its implementation belongs to doll-load, while source-independent mechanisms and transport-to-table tests advance here. Work is inline in mork2; do not use the copied worktrees pointing at mork.


## Next
Code criteria are in on task/locomotion, with the Fable review's fixes applied (merged with main first). Open: shots from a second client (needs a scripted walker driving a windowed watcher: no shot script drives a remote player today, see Harvest; task/ci-shots makes CI keep the shots it draws), and the overarching review before the main merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Source-independent increment: Motion::from_state preserves velocity, facing and ground contact; Table and Remotes now use it rather than reconstruct travel from speed/facing. Scripted crowd C ABI remains an adapter, with invalid input refused before mutation. Local shared-lock targeted tests: motion 5/5, actor_table 10/10, c_api 17/17 serial. Actor-table/C API inputs reused the pinned content/assets/fixtures under build/110e7de7b286 while compiling this branch in mork2's own target. Clippy all targets for core/capi passed before the final replica test; formatting/diff check clean. Inline self-review: finite values, widened speed magnitude, stale handles, unchanged-on-error, separate facing/travel and no allocations covered; no independent review claimed. This is input groundwork, not completed gait playback or multi-client visual evidence.
- Full CI at 94f1b5c passed: https://github.com/roobie/mork/actions/runs/48029928093 (Linux check/test/pinned-assets; Windows cross-build). Final core/capi all-target clippy passed, motion unit tests 5/5. These prove the input increment only; locomotion's full criteria remain open.
- Priority-1 independent progress: replaced the stateless same-datagram replica test with capi/src/remotes/tests.rs. Two separately allocated Remotes/Table replicas with different handle generations decode the same scripted idle/walk/run/rise/apex/fall/reverse/stop stream, advance through the real receive and pump order, and compare persistent positions, inputs and palettes per frame. A lifecycle test covers id reincarnation resetting motion, own-actor exclusion and removal by an empty snapshot. Shared-lock targeted remotes tests 2/2 pass; all-target core/capi clippy passes. Pinned test inputs reused from build/110e7de7b286, current code built in mork2 target. Still not multi-client visuals or finished doll gait proof.
- Full CI at 6897deb passed: https://github.com/roobie/mork/actions/runs/48122632829, Linux check/test/assets and Windows cross-build. Separate inline review checked the two-replica test against Actors::pump ordering, own-actor exclusion and local generational identity; no source-choice dependency or new runtime allocation. All locomotion visual/playback criteria remain open.
- First playback increment implemented: DollClips selects neighbouring speed-authored gaits, Doll::compose_pose samples one normalized phase and blends by speed (idle below the lowest gait's authored speed), and the table advances that phase by distance over the blended stride only while grounded. No content-name branches or extra render path. Added authored-speed/midpoint pose tests and table distance/airborne-phase checks. No tests run on-host for this increment; CI is the validator. Airborne blend/transitions, turn/reverse and multi-client screenshots remain pending.
- GH run 48134393265 caught manual_midpoint lint errors in the new gait tests before the Linux suite ran. Replaced arithmetic averages with f64::midpoint; no lint waiver and no on-host validation. Dispatching a fresh full CI run for the corrected source.
- Corrected gait source aaf9cdd passed full GH CI 48135091821 (Linux check/test/assets and Windows cross-build). No on-host tests/clippy were used for this increment; CI caught and verified the test midpoint correction. This proves first gait blending/pacing only, not the remaining airborne/turn/reverse or owner visual criteria.
- Airborne hold, lower-body turn and reverse, and the figure-state variant: content gains `airborne.fade_ms` and `lower_body {counter_bone, yaw_limit_degrees, turn_rate_degrees_per_second}` per figure, validated to bounds in content and against the rig at load (counter bone is the root's child, has a joint whose twist covers `yaw_limit_degrees`; airborne clips must not loop). ActorInput is reshaped (DESIGN section 2): shared motion fields plus `FigureInput::{Mob, Doll}`; the table holds `FigureState::{Mob, Doll}` per actor, so mob calls (attack, flinch, head yaw) act on mobs only and a doll ignores them. In the air the phase holds and one weight fades the pose to the support stage's clip (rising, falling, landing) at the content fade; the lower body turns at the root toward travel, eased at the content rate within `yaw_limit_degrees`, the counter bone turning the body above back onto the facing; past 90+10 degrees off the facing the gait runs backwards (hysteresis REVERSE_SLACK).
- Replicas: capi/src/remotes/tests.rs now compares the whole ActorInput (figure variant included) of two replicas per frame over a stream that strafes, jumps and backs away, and asserts the stream reaches a nonzero fade and turn.
- Scenario: server/tests/doll.rs (content set test-doll) has a walker client driven idle, walk, jump, run, strafe and back on a laid floor, while a second client derives the walker's doll each tick: idle speed 0 and held phase; walk 1.496 and run 5.000 m/s with the phase advancing on the ground; jump rises, falls and lands with the phase held and the fade reaching 1, back to 0 after landing; strafe turns the legs 1.047 rad (the 60-degree limit); back runs the phase backwards with the turn returning to 0. Local shared-lock targeted runs: scenario 1/1, core doll 20/20, doll_gaits 4/4, actor_table 13/13, manifest 3/3, capi remotes 2/2, content figures 2/2; workspace clippy all targets -D warnings clean. Local doll conformance fails only on locally stale fixtures without dolls.json; CI regenerates them.
- Full CI at f05d097 passed: https://github.com/roobie/mork/actions/runs/48152339073 (Linux check/test/pinned assets, Windows cross-build), including the doll conformance case on regenerated fixtures and the multi-client scenario. From here on the owner's rule holds: no local cargo test, clippy or builds; CI checks and tests.
- Fable review fixes, CI only (no local builds or tests): ActorInput is `CommonInput` plus `FigureInput`, the composers take the common part and their figure's own, and `FigureInput` has no default; `chasing` and the gait phase live in the mob's and the doll's input and state; the lower body's tuning is `yaw_limit`/`turn_rate` as the mob's look (`lower_body.yaw_limit_degrees`, `turn_rate_degrees_per_second`); the doll's fade is `AirborneFade` (`Airborne` is the role enum); one `blend`; one initial doll state (`DollState::default`); the phase wraps strictly below a turn; a stop forgets the reverse, and tests hold the flip back below 80 degrees and the stop; a gait of other than one cycle is refused at load; `Actors::input_at` sits behind capi's `test-inputs` feature; the C call is `mork_core_actor_set_motion` (API version 19); `support::fill` lays the scenario's floor and walk.rs's wall and ledge; the scenario holds every settled walk and run frame grounded on a level floor with headroom; DESIGN, PLAN and B-TMKXP2T44GQ4IJ27 name `actors::motion::Motion`; backlog B-2XDSNJ3ORJGDKK2S (real airborne clips) and B-KISFOVBG2CZ3RQO7 (downhill stutter) recorded.
- Full CI at 4fa540e (review fixes, merged with main) passed: https://github.com/roobie/mork/actions/runs/48156511525 (linux check and test, windows).
- Shots from a second client: not produced. The existing doll-close/crowd scripts draw the crowd's scripted actors, not a remote player, so they show gait blending but not the second-client path.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: source-independent motion is fixed-size and allocation-free; actor-table allocation test passes. Per-frame travel uses stored velocity instead of facing trigonometry; horizontal speed uses hypot. No judged CPU/GPU timings claimed for this increment. Remaining gait/turn/airborne layers and eight-player measurement stay open under this task and slice step 7.
- [ ] perf: gait selection is a slice search and uses existing scratch poses, with no new per-frame allocation or table. Interior speed blends add sampling/slerp work; endpoint gaits avoid the second sample. No timings claimed; allocation tests run in CI and the slice's eight-player rob1 measurements remain required (formal deploy currently blocked by localhost SSH authentication).
- [ ] backlog: a shot script where a scripted walker (the scenario's inputs) drives a player while a windowed client watches it and shoots viewpoints: the second-client visual evidence for this step and for slice step 7.
- [ ] perf: a doll in the air samples one more clip and blends once more (one slerp pass per bone); the lower-body turn is two matrix products per doll. No per-frame allocation; no timings claimed. Measure with the slice's eight-player run on rob1.
- [ ] decision: the lower-body turn checks its limit once, at load, against the counter bone's twist, so locomotion adds no runtime joint-limit layer to layers.rs and leaves the rig's `pronates` unread; whichever layer first clamps to joint limits at runtime handles pronation.

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 airborne hold, lower-body turn/reverse, figure-state variant, multi-client scenario
- 2026-12-08 Fable review fixes after merging main
