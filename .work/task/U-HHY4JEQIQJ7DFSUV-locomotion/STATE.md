---
phase: finalize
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
Out: pitch, action, first-person anchoring.

## Context & constraints
One table, one motion input; clip selection is dolls.json; work is in mork.


## Next
Closing: the owner accepted the gaits (locomotion sheet).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Source-independent increment: Motion::from_state preserves velocity, facing and ground contact; Table and Remotes now use it rather than reconstruct travel from speed/facing. Scripted crowd C ABI remains an adapter, with invalid input refused before mutation. Local shared-lock targeted tests: motion 5/5, actor_table 10/10, c_api 17/17 serial. Actor-table/C API inputs reused the pinned content/assets/fixtures under build/110e7de7b286 while compiling this branch in mork2's own target. Clippy all targets for core/capi passed before the final replica test; formatting/diff check clean. Inline self-review: finite values, widened speed magnitude, stale handles, unchanged-on-error, separate facing/travel and no allocations covered; no independent review claimed. This is input groundwork, not completed gait playback or multi-client visual evidence.
- Full CI at 94f1b5c passed: CI run 48029928093 (roobie/mork, before the move) (Linux check/test/pinned-assets; Windows cross-build). Final core/capi all-target clippy passed, motion unit tests 5/5. These prove the input increment only; locomotion's full criteria remain open.
- Priority-1 independent progress: replaced the stateless same-datagram replica test with capi/src/remotes/tests.rs. Two separately allocated Remotes/Table replicas with different handle generations decode the same scripted idle/walk/run/rise/apex/fall/reverse/stop stream, advance through the real receive and pump order, and compare persistent positions, inputs and palettes per frame. A lifecycle test covers id reincarnation resetting motion, own-actor exclusion and removal by an empty snapshot. Shared-lock targeted remotes tests 2/2 pass; all-target core/capi clippy passes. Pinned test inputs reused from build/110e7de7b286, current code built in mork2 target. Still not multi-client visuals or finished doll gait proof.
- Full CI at 6897deb passed: CI run 48122632829 (roobie/mork, before the move), Linux check/test/assets and Windows cross-build. Separate inline review checked the two-replica test against Actors::pump ordering, own-actor exclusion and local generational identity; no source-choice dependency or new runtime allocation. All locomotion visual/playback criteria remain open.
- First playback increment implemented: DollClips selects neighbouring speed-authored gaits, Doll::compose_pose samples one normalized phase and blends by speed (idle below the lowest gait's authored speed), and the table advances that phase by distance over the blended stride only while grounded. No content-name branches or extra render path. Added authored-speed/midpoint pose tests and table distance/airborne-phase checks. No tests run on-host for this increment; CI is the validator. Airborne blend/transitions, turn/reverse and multi-client screenshots remain pending.
- GH run 48134393265 caught manual_midpoint lint errors in the new gait tests before the Linux suite ran. Replaced arithmetic averages with f64::midpoint; no lint waiver and no on-host validation. Dispatching a fresh full CI run for the corrected source.
- Corrected gait source aaf9cdd passed full GH CI 48135091821 (Linux check/test/assets and Windows cross-build). No on-host tests/clippy were used for this increment; CI caught and verified the test midpoint correction. This proves first gait blending/pacing only, not the remaining airborne/turn/reverse or owner visual criteria.
- Airborne hold, lower-body turn and reverse, and the figure-state variant: content gains `airborne.fade_ms` and `lower_body {counter_bone, yaw_limit_degrees, turn_rate_degrees_per_second}` per figure, validated to bounds in content and against the rig at load (counter bone is the root's child, has a joint whose twist covers `yaw_limit_degrees`; airborne clips must not loop). ActorInput is reshaped (DESIGN section 2): shared motion fields plus `FigureInput::{Mob, Doll}`; the table holds `FigureState::{Mob, Doll}` per actor, so mob calls (attack, flinch, head yaw) act on mobs only and a doll ignores them. In the air the phase holds and one weight fades the pose to the support stage's clip (rising, falling, landing) at the content fade; the lower body turns at the root toward travel, eased at the content rate within `yaw_limit_degrees`, the counter bone turning the body above back onto the facing; past 90+10 degrees off the facing the gait runs backwards (hysteresis REVERSE_SLACK).
- Replicas: capi/src/remotes/tests.rs now compares the whole ActorInput (figure variant included) of two replicas per frame over a stream that strafes, jumps and backs away, and asserts the stream reaches a nonzero fade and turn.
- Scenario: server/tests/doll.rs (content set test-doll) has a walker client driven idle, walk, jump, run, strafe and back on a laid floor, while a second client derives the walker's doll each tick: idle speed 0 and held phase; walk 1.496 and run 5.000 m/s with the phase advancing on the ground; jump rises, falls and lands with the phase held and the fade reaching 1, back to 0 after landing; strafe turns the legs 1.047 rad (the 60-degree limit); back runs the phase backwards with the turn returning to 0. Local shared-lock targeted runs: scenario 1/1, core doll 20/20, doll_gaits 4/4, actor_table 13/13, manifest 3/3, capi remotes 2/2, content figures 2/2; workspace clippy all targets -D warnings clean. Local doll conformance fails only on locally stale fixtures without dolls.json; CI regenerates them.
- Full CI at f05d097 passed: CI run 48152339073 (roobie/mork, before the move) (Linux check/test/pinned assets, Windows cross-build), including the doll conformance case on regenerated fixtures and the multi-client scenario. From here on the owner's rule holds: no local cargo test, clippy or builds; CI checks and tests.
- Fable review fixes, CI only (no local builds or tests): ActorInput is `CommonInput` plus `FigureInput`, the composers take the common part and their figure's own, and `FigureInput` has no default; `chasing` and the gait phase live in the mob's and the doll's input and state; the lower body's tuning is `yaw_limit`/`turn_rate` as the mob's look (`lower_body.yaw_limit_degrees`, `turn_rate_degrees_per_second`); the doll's fade is `AirborneFade` (`Airborne` is the role enum); one `blend`; one initial doll state (`DollState::default`); the phase wraps strictly below a turn; a stop forgets the reverse, and tests hold the flip back below 80 degrees and the stop; a gait of other than one cycle is refused at load; `Actors::input_at` sits behind capi's `test-inputs` feature; the C call is `mork_core_actor_set_motion` (API version 19); `support::fill` lays the scenario's floor and walk.rs's wall and ledge; the scenario holds every settled walk and run frame grounded on a level floor with headroom; DESIGN, PLAN and B-TMKXP2T44GQ4IJ27 name `actors::motion::Motion`; backlog B-2XDSNJ3ORJGDKK2S (real airborne clips) and B-KISFOVBG2CZ3RQO7 (downhill stutter) recorded.
- Full CI at 4fa540e (review fixes, merged with main) passed: CI run 48156511525 (roobie/mork, before the move) (linux check and test, windows).
- Shots from a second client: scripts/walkers.sh (content set walkers) seats six headless players on a building's flat roof, each holding one way of moving from once it lands (`--hold KEY,...`, `--pace SHARE`, headless only; Walk's pace scales the movement axes, 1 at the keyboard): idle; strafe, walk and back at 0.3 of the way (1.5 m/s) and run at full, each with a turn key so it circles inside its viewpoint; jump held in place. A windowed watcher flies seven viewpoints (row, idle, strafe, walk, back, jump, run) and shoots them; frames_seat/frames_seats_held (frames.sh) seat the players and fail the run if one left before the shots, now shared by pitch.sh. Local software runs (`MORK_SOFTWARE_RENDER=1 mise exec -- scripts/walkers.sh`) exit 0 with all seven shot with the session held. The last one's seven shots, its output (walkers.log) and every process's log: http://10.11.1.15:8765/_/s/vxqnx6gnks. In them (generated evidence; the owner's judgement of the gait is pending): idle stands; strafe steps sideways; walk and back in mid-stride; run in a running pose; jump with terrain showing between its feet and the roof's edge while its neighbours stand on it (http://10.11.1.15:8765/_/s/dmh7srvxnm).
- Full CI at f742ed90 passed: CI run 48475235607 (linux check, test and Scenarios with walkers.sh; windows). Its walkers shots (shots-linux, fetched with scripts/ci-shots.sh): http://10.11.1.15:8765/_/s/ak4hrxgnpz, the run's every shot: http://10.11.1.15:8765/_/s/hkgqwli3v2. Row, idle, strafe, walk, back and run show what the local run showed, the jump doll in the air in the row shot; the jump close-up caught it at its landing, its feet level with its neighbours', so whether a close-up shows it in the air depends on when the viewpoint comes up in its 0.67 s jumps. The owner's judgement of the gait is pending. It is in CI's Scenarios step and bundle-run.sh's runs as evidence (walkers), not a measurement.
- doll-close.sh and its content set retired: walkers gives the gait close up as a player, grounded; doll-grounded stands in for it as the example evidence run in measure-test.sh, budget.sh and the harness's tests.
- Merged to main b4b992f3 (CI 48480478195 green on the branch merged with the reconciled main); bundle-run.sh's lists read whole (fe34accd), a pipefail race main had too.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf: source-independent motion is fixed-size and allocation-free; actor-table allocation test passes. Per-frame travel uses stored velocity instead of facing trigonometry; horizontal speed uses hypot. No judged CPU/GPU timings claimed for this increment. Remaining gait/turn/airborne layers and eight-player measurement stay open under this task and slice step 7.
- [x] perf: gait selection is a slice search and uses existing scratch poses, with no new per-frame allocation or table. Interior speed blends add sampling/slerp work; endpoint gaits avoid the second sample. No timings claimed; allocation tests run in CI and the slice's eight-player measurements on the reference machine remain required (formal deploy was then blocked by localhost SSH authentication; it now ships to the reference machine over ssh, MORK_DEPLOY_HOST).
- [x] backlog: a shot script where a scripted walker (the scenario's inputs) drives a player while a windowed client watches it and shoots viewpoints: the second-client visual evidence for this step and for slice step 7 → a note on B-CIRWSNYZCCMJIJB7
- [x] perf: a doll in the air samples one more clip and blends once more (one slerp pass per bone); the lower-body turn is two matrix products per doll. No per-frame allocation; no timings claimed. Measure with the slice's eight-player run on the reference machine.
- [x] perf: the headless client's walk adds a clock read and one walk_step per loop, the keys set once; no allocation. walkers is evidence drawn in software, not a measurement; it judges no frames.
- [x] backlog: a player holding forward, jump and a turn at 0.3 pace drifted out of its walk circle and off the roof in the first walkers run, though the circle's arithmetic keeps it within 0.7 m; unexplained (air control, or re-jump on landing). walkers now jumps in place. → B-Q7KZNSBCOJBT2UC4
- [x] backlog: note on B-O3PMNQODPBSEHZOK that scripts/walkers.sh has the same gap → noted
- [x] decision: walkers seats one player per way of moving, each holding its keys throughout, rather than one walker through a schedule: the watcher's flight cannot be synced to one walker's clock, and a held state is in frame whenever its viewpoint comes up. → D-CASPI7AZT5UZOQAZ
- [x] decision: the lower-body turn checks its limit once, at load, against the counter bone's twist, so locomotion adds no runtime joint-limit layer to layers.rs; a joint's order is the joint's own (`rig::Joint::pronates`, task/twist-order), which the load check, reading only the twist limit, does not need. → D-BXH45IVQZNR5GFQX

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 airborne hold, lower-body turn/reverse, figure-state variant, multi-client scenario
- 2026-12-08 Fable review fixes after merging main
- 2026-12-08 merged to main after Fable review and fixes; CI 48156511525 green
- 2026-12-08 overarching review 4: Context brought up to main; the shot script folded into B-CIRWSNYZCCMJIJB7
- 2026-12-10 shots from a second client: scripts/walkers.sh, held keys for the headless client; doll-close retired
- 2026-12-10 review fixes: player_join empties its log before its player starts (log_fresh), with a regression test in client-test.sh; evidence linked through dert
- 2026-12-10 merged main (task/content-cache, task/day); CI 48475235607 green at f742ed90, its shots linked
- 2026-12-10 budget_run_measures reads bundle-run.sh's lists whole (budget_run_listed): grep -q closed the pipe on the longer list after the merge, and pipefail failed the stand-in deploy in measure-test 1 time in 8
- 2026-12-10 owner, locomotion sheet: gaits = accept (the interim poses; feel is judged in play later, avatar task 7), jump-shot = leave (the row shows the doll in the air); harvested and closed
- 2026-12-10 phase execute → finalize
