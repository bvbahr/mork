---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-13
success_criteria:
  - Own walking is predicted against real voxel collision and reconciled to the server's authority, with bounded input history, reset on join and on an authoritative relocation
  - The step gives the same result on every host the game targets (portable maths), proven by a cross-host or bit-exact test
  - Inputs are stamped by measured latency without a second sky clock (D-GYSU6IRHWRKW2AAF)
  - Under the owner's impairment (sheet question prediction-latency) correction frequency and magnitude are measured
  - The owner judges the feel in play
---

# slice/predict-walk

## Purpose
Own movement predicted on the client against voxel collision and reconciled to the server (shared-world PLAN slice 8), so walking feels immediate over a real link.

## Scope
In: portable shared step, RTT-based input stamps, own walk and flight against replica voxels, server-authoritative replay and resets, correction evidence and impaired play.
Out: remote or mob prediction, new movement modes or teleport controls, save changes, predicted edits, denial and rollback (shared-world slice 9).

## Context & constraints
After persist in the frontier order. The server steps from a reliable ordered input stream; the client hears quantised post-step actors unreliably. Preserve the actor floor, single heard clock, local mouse facing, server grants, character re-entry rules and frozen blocks. DESIGN.md covers the boundaries; PLAN.md orders tracer, hardening and acceptance.

### Origin
Promoted from backlog: B-WCS5BNFSZN6HY5B6 Before prediction: portable step maths and inputs stamped by latency

### Why
Prediction (slice 8) replays the server's step on the client, so the step must give the same result on every host and inputs must arrive when they are needed.

### Notes
- Movement and heading use the platform's sin, cos and hypot, which may differ between hosts and compilers.
- The client stamps each input for the tick after the last it heard; stamping by measured latency would keep inputs early under a slow link.
- The client already shows its own facing ahead of the server's echo: the walk keeps it and takes the server's only once, at the join (client/src/walk.h#Walk). Prediction generalises that, and must also take the server's facing when the server sets it (teleport, respawn) (overarching review 33, finding 1).


## Next
PLAN task 1 is under way on `task/predict-walk`: commits 1 (shared step), 2 (restart data) and 3 (own publication) are done; commit 4 (prediction) is a library and commit 5 (production walk) wires it to the walk; commit 6 proves it playable on a real server. The only open experiment input gates task 3, not implementation:
- [Owner sheet](http://10.11.1.21:8765/_/s/invtepbk4i) `prediction-latency`: is 100 ms round trip or each way? Recommend `rtt-100`, 50 ms added per sender and 2% loss per direction, matching a nearby server. `each-way-100` adds 200 ms round trip. Record the answer before acceptance; the owner judges feel on the measured build.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
### Task 1, commit 1: shared step
- `core/src/movement.rs#heading_sin_cos` replaces host `sin_cos` and `hypot` in the step. All 65536 headings were audited by `heading-oracle.py` (this folder; mpmath at 256 bits, sinpi and cospi of yaw/32768 rounded to binary32, ties to even; it imports neither the reduction nor the polynomials): every heading's sine and cosine is the correctly rounded binary32 (0 ulp worst, 65536 of 65536 both exact), cardinals exact with positive zeros. The oracle itself was checked to fail on a table with a cardinal one ulp off. The second reviewer of the script and its worst cases is the unit review.
- Pin `the_step_is_pinned_across_builds`: one FNV-1a digest of all heading pairs, all i8 axis-pair normalisers and every field after each step of two written-out trajectories (diagonal into a wall, jump, stop; turn under a strafe), with an explicit habitus. `the_pinned_trajectories_meet_a_wall_and_leave_the_ground` holds the trajectories to what they claim.
- Seen to fail when broken: host `sin_cos` in `heading_sin_cos` moved the pin (to 2614809505504921510) and failed the ulp and cardinal test; `hypot` for the normaliser moved the pin; a sine series cut to degree 7 failed the ulp test (yaw 6843) and the pin.
- `windows-run` now runs the pin by name and greps its `ok` line. Branch CI run 49143873793 passed, Windows included (12 min 11 s).

### Task 1, commit 2: restart data
- Wire: every actors header carries the placement generation and the held intent (two axes, jump, descend, and the steps left before it turns neutral); `Welcome` carries `stale_after_ticks`; `Input` carries the placement it was made for. A full snapshot is still one datagram: `a_full_snapshot_takes_every_byte_of_a_datagram` (31 actors, header 34 bytes, 1150 of 1150). `every_message_is_pinned_so_that_a_change_to_the_wire_moves_its_digest` moved to 8110249654115421546.
- `core::held::Held` is the one rule for what an actor does while no input applies; the server's pilot uses it now and a client's replay will (commit 4). `pilot.rs` has one restart transition behind admission, relocation and reset: it drops waiting inputs and held intent, seeds neutral keys at the given facing, and forgets what it told of applied and refused inputs, keeping the session's sequence high-water. `relocate` advances the generation without reuse; at the last number the pilot is left whole and the caller ends the session. Nothing in production relocates a player yet (first producer: a respawn or teleport), so `relocate` is test-only and the exhausted-session end has no caller to test against.
- Bug fixed: a returning character lost its restored yaw to the pilot's zero facing at its first step, before any input arrived. Admission now seats the pilot at the entered actor's facing.
- Tests, each seen to fail with its guarantee broken: `a_returning_player_keeps_the_facing_it_was_left_with_until_it_sends_an_input` (sim; failed at tick 7 with yaw 0 when `seat` was removed from admission); `an_input_in_flight_through_a_relocation_is_dropped_whole_and_the_sequence_goes_on` (failed when the placement comparison was broken); `a_relocated_player_faces_as_placed_and_forgets_inputs_and_what_was_told_of_them` (failed when waiting inputs were kept); `what_the_pilot_holds_is_told_as_the_last_step_left_it` (stall and stale life), `a_session_that_has_used_every_placement_is_left_as_it_was`; protocol tests for the layout, unnamed bits, remaining above the content bound and a welcome that lifts it.
- The C client echoes the last placement it heard in each input (`capi/src/state.rs`); barrier staging comes in commit 3.
- `mise run check` 28 s of 60 s; `mise run test` 111 s of 151 s (unmeasured host).

### Task 1, commit 3: own publication
- `capi/src/own.rs` stages the actors header and publishes it with the own actor alone: acknowledgement, pose, placement and reset count reach the view in one step, never an acknowledgement beside an older pose. A header of a newer placement bars input from the header on (`MorkPlayer.barred`): `send_input` and `aim` refuse with `BadState`, the C walk spends the turn and sends and gates nothing, the dig step aims nothing. The own actor of that placement resets once (`MorkPlayer.resets`, the pending own action cut, the step lag dropped) before its acknowledgements are read, then publishes. A frame without the own actor keeps the bar; the next header takes its staged place. An older placement than one heard is let go whole (the transport already drops older ticks, so this guards reordering only the unit test reaches).
- `client/src/walk.c` restarts once per reset: facing and pitch from the server, no build, hand or mode waiting, the turn asked in the old placement dropped, a scripted player's keys waiting for a first input of its own again. It also starts a rejoin afresh (sequence, tick, facing, script gate), which an in-process second join lacked.
- Tests, each seen to fail with its guarantee broken: `own::tests` (state machine: barrier at the header, one reset, skipped generation, missing own actor, superseded frame); `a_new_placement_bars_input_from_its_header_until_its_own_actor_publishes_it_and_a_rejoin_starts_afresh` (c_api, one event a pump so a pump ends just after the header, through a real client and a stub server that reads the inputs' placements; failed with `barred` ignored: an input went out; with the header's acknowledgement published at the header: 77 shown beside the old pose; with the session's `Own` not cleared at the welcome: the rejoined input carried placement 2); `walk_test.c` (no send or gate while barred, one restart with facing, dropped choices and a fresh gate, a rejoin; failed with the barred return broken: an input was made while barred); a remotes test that a pending own build is cut at the reset.
- Not shown by a test: a forced placement delivered by a running server end to end. The sim's `relocate` has no producer; PLAN task 2 tests it through the same transition without a shipped test command. The frame-level test above stands in for the wire.
- `mise run check` 33 s of 60 s; `mise run test` 122 s of 151 s (unmeasured host). A first run failed `serving_content_allocates_nothing…` (network runtime kept 41273 bytes against a limit of 37984) while the host was loaded; it passed alone and on the rerun, and nothing here touches the content path. Watch whether it recurs.

### Task 1, commit 4: prediction
- `core/src/shared.rs` carries the transport's smoothed round trip (`publish_rtt`, from the welcome and each datagram; cleared at the session's end; zero is no sample). The stamp is `predict::lead_ticks`, `1 + floor(rtt * hz / 1e9)` in wide arithmetic and cut to the welcome's allowance, with the cut counted; `Schedule::claim` makes one attempt for each clock heard, for a target later than the last, so a shrinking lead waits and a growing one leaves a gap. Nothing here calls them yet: commit 5 wires the walk, which is why the round trip is first shown in a real session there.
- `replica::Collision` and `Replica::collision` answer a voxel only where the chunk held plus its in-flight and queued edits, one version at a time, end exactly at the server's last version and hash (`Entry::is_current`). A gap, a fetch not installed, a failed hash or install, or no chunk is `Unready`, never ground; the world's edge is `Outside` (solid, as the server's residency). The chunk is kept held through all of it.
- `core/src/predict.rs`: `Predictor` holds a fixed ring of `REPLAY_RING` (512 at today's bounds) sent inputs, one cursor and the pose shown last, all inside the type, no allocation. A fresh base retires the applied prefix by sequence, replays from the server's state and held intent with `movement::step` and the pilot's due rule (newest intent up to and including the first build; the rest wait), compares the replay at the previously shown horizon with what was shown, then extends to the target. Missing data, a fence (ring overflow, hole, a new refusal until the server applies past it), a base further behind than the ring and a base past the target each show the server's pose and are counted. Counts: eligible, seeds and resets apart, comparable, corrections (wire-visible and state-only apart), distance max and sum and a 32-bin power-of-two histogram with its percentile, unmatched, stalls, fallback entries, exits and visible jumps, ring overflows, holes, steps and the most one base took.
- Tests, each seen to fail with its guarantee broken: `a_prediction_reads_a_chunk_only_where_it_is_what_the_server_told` (with the chain's end not compared to the server's word the gap read as ground), and in `predict::tests` the fence (disabled: refusal, ring and jump tests failed), the build boundary (taking all due: the pilot-rule test failed), the horizon (a smaller target no longer held at it: the shrinking-lead test failed on the horizon), retire by sequence (`<` for `<=`: two tests failed), the ring bound (no bound: the work test failed). Also lead and schedule tables, correction counted and a match not, wire-invisible differences apart, bins, absent voxels and recovery, extension without a base, reset and seed.
- The `needs_full` flag is not what the collision guard fails on in any test: the server's word ahead of the chunk (a digest, or an install that did not build, which forgets the server's word) already fails the chain. It stays as the design's named case.
- `mise run check` 36 s of 60 s; `mise run test` 115 s of 151 s (unmeasured host).

### Task 1, commit 5: production walk
- The core stamps and replays; `client/src/walk.c` only supplies controls and holds build, hand and mode across a turn that sent nothing. New generated call `mork_core_walk` returns `MorkWalked {outcome: Sent | Skipped | Full, seq, tick}`: `Skipped` (no attempt for this clock, the lead's tick already taken, or no world held) and `Full` (the stamp is spent, no sequence consumed) send nothing, so exactly one action is made for each enqueued input and the server's judgement of inputs is unchanged (`capi/src/walking.rs` owns schedule and predictor). `send_input` with an explicit stamp stays for protocol tests and records through the same `enqueue`.
- One rebase for each fresh own word per pump (`show_own_word`, in the pump's timing); each walk extends the shown pose after its enqueue. `MorkPlayer.position` is the pose shown (camera, aim, body, own light), `told_position` the server's last word; every other player field stays the server's, so mode, grants and edits are only ever the server's word. View carries `MorkPrediction` (rtt, lead, clip count, pending, `MorkPredictionCounts`, renamed from `Counts` so the generated header names it). The step lag follows the shown pose once one exists (`Remotes::show_own`); a rebase is a snap, no blend.
- Replay of the walk's own extension is charged on the C side to `MorkTiming_ActorsScript` around `play_step` and the headless walk block; no new timing, so `FrameRow` and footprints did not move.
- Tests, each seen to fail with its guarantee broken: c_api `a_walk_is_stamped_by_the_core_once_for_each_clock_and_a_skipped_stamp_or_a_full_queue_sends_nothing` (BadState before join, Skipped without world, stamp = clock + lead, one attempt per clock, build/hand/yaw of the frame it goes in carried once, a backed-up link giving Full with the stamp spent and no sequence consumed, the mode asked for sent and never shown until the server grants it; failed with a skipped stamp sent at clock + 1: "one attempt for a clock"); remotes `a_climb_shown_ahead_of_the_word_lags_the_eye_once` (failed with the shown-pose guard removed: "its echo adds none", 1.0 against 0.5); `walk_test.c` (a Skipped or Full turn leaves build, hand and mode waiting; only a Sent clears them).
- Generated header carries `mork_core_walk`, `MorkWalked`, `MorkPrediction`; `scripts/unit-test.sh linux` 1564 checks, 0 failed. Frozen storage: `Walking` (about 20 KB of ring and counts) lives inside `CoreApi`, sized from the declared bounds; the allocation and footprint tests pass unchanged.
- Not shown here: predicted movement against a real world (the stub server serves no chunks); commit 6 proves it on the real server. Dig and aim use the shown pose as the pre-step origin, an approximation of the `told_position` rule.
- `mise run check` 34 s of 60 s; `mise run test` 226 s (unmeasured host, 10 min cap).

## Harvest
- [ ] decision: Why the core owns the stamp schedule and replay (`mork_core_walk`) and the C walk holds only what a skipped turn would have carried; and why the own light and step lag follow the shown pose. An old code comment cited an owner call `own-light-lag` (2026-12-10) for the light following the server's positions; no record of it was found in `.work`: the owner may want to confirm the change.
- [ ] decision: Why replay needs a post-step held intent and an explicit placement generation rather than acknowledgement age, actor incarnation or a distance threshold.
- [ ] decision: Why input lead covers the round trip from the heard clock and correction compares the same horizon without smoothing through collision. Revisit L-A7M3MVIYH64DNZCV and D-HR6SQVUPUB32GVK5 on delivery.
- [ ] learning: A trig-free heading needs no table: reduce the integer yaw by quadrant and reflection into the first eighth, evaluate fixed-order Taylor in f64, round once; at 1e-14 truncation every one of the 65536 headings is correctly rounded to f32, so an oracle at 256 bits agrees bit for bit.
- [ ] learning: A pilot that zeroed its facing on seating silently overwrote a restored character's yaw at its first step; any state a transition must keep belongs in the one restart that seats, places and faces, not in a reset that forgets everything.
- [ ] learning: The wall check reads any `.age(` in test code as a wall statistic; a step counter's method is named for what it does (`go_quiet`).
- [ ] perf: Design bounds replay, session storage and wire growth. No code measured yet; verify frozen footprints, high-water, correction coverage, bandwidth, client frame and server tick in PLAN tasks 1–3.

## Log
- 2026-12-13 initialized
- 2026-12-13 phase initialize → execute
- 2026-12-13 DESIGN and tracer-first PLAN drafted from direction-review-persist recommendation 1; both latency presets specified, acceptance pending the existing sheet.
- 2026-12-13 Revised DESIGN and PLAN after review: collision readiness, atomic generation change, preserved click targets, portable maths oracle, explicit bounds, six tracer commits, moving coverage and a separate drawn frame-walk measurement. No new owner call.
- 2026-12-13 design reviewed (revise first, then proceed: mork.predict-walk-design-rereview.01M9R4KDQQMEMZ6MYGTWZ8RM3W.5.md) and merged; task 1 waits for the coder's quota
