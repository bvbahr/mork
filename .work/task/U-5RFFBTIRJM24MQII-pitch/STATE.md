---
phase: execute
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - pitch is in MoveInput and ActorState, carried on the wire to other clients, with the protocol and MORK_API_VERSION bumped as the change needs
  - the pitch layer bends the doll's upper body to the player's pitch, within limits read from content
  - a test feeds two replicas the same snapshot stream with a changing pitch and they derive identical poses per tick
  - a CI shot from a second client shows another player's doll bending to a scripted player's pitch (up, level, down)
  - CI (linux, windows) is green on the merged result
---

# task/pitch

## Purpose
Avatar task 4 (slice/avatar PLAN.md): pitch in MoveInput and ActorState, carried to other clients, and the pitch layer that bends the doll to it.

## Scope
In: `pitch: i16` in MoveInput and ActorState (65536ths of a turn, positive up, at most `MAX_PITCH`, a quarter turn,
either way; decode refuses past it), carried in Input and in each actor of Actors (PROTOCOL_VERSION 13); the stale
pilot keeps it as it keeps yaw; capi `mork_core_send_input` takes it and refuses past `MORK_MAX_PITCH`; the C walk
sends its look. `Motion::pitch` and `DollInput::pitch` carry it to the doll's pose; `layers::apply_bend` bends each
pitch bone its content share (figures.json `pitch.share_percent`, which make 100) and holds it to the rig's joint
limits, the clamp factored out of `apply_head_yaw`. Doll loading holds each pitch bone to be a framed joint that does
not twist last. Shot: content/sets/pitch.jsonnet and scripts/pitch.sh, with three headless players looking by the
headless client's new `--pitch TURNS`, and `server_start` taking sessions and a content set.
Out: the action layer and its residual pitch at the shoulder (task 5); saving the pitch with the character (a look is
not kept across sessions); easing the pitch between snapshots (the doll takes each pitch as heard, as it takes yaw);
adding scripts/pitch.sh to CI's Scenarios step, which task/ci-shots brings (it lands with that merge).

## Context & constraints
- task 3's patterns: ActorInput{common, figure}, the `lower_body.*` content keys and their load-time faults.
- The rig (skelly.body doll.rig.json): spine flex -30..60, neck -30..40, head -30..30 degrees, positive forward;
  forearms twist last (`pronates`).
- Byte budget: ACTOR_BYTES 34 to 36, so MAX_ACTORS = (1150 - 27) / 36 = 31, exactly the `MAX_ACTORS >= 31` assert.
  Task 5's 2 action bytes would take it to 38 and MAX_ACTORS to 29, under that assert: task 5 must revisit it (the
  design's 33 assumed a 30-byte base). Input grows by 2 bytes.
- Owner's order: nothing built or tested on this host; CI only.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
CI on task/pitch; then the shot once task/ci-shots is on main (add `mise exec -- scripts/pitch.sh` to its Scenarios
step), and the merge of main with MORK_API_VERSION set by hand to main's plus one and naming-calls-2's dolls names.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- CI run 48168802240 on 1a38d43 (https://github.com/roobie/mork/actions/runs/48168802240): linux (check, test, 9m15s)
  and windows green.
- 1, on the wire: core/src/protocol.rs `a_pitch_past_straight_up_or_down_is_refused` and the round trips of every
  message (an actor at -MAX_PITCH, an input at MAX_PITCH); core/src/movement.rs
  `pitch_is_where_the_actor_looks_and_moves_nothing`; server/src/pilot.rs's stale input keeps the pitch;
  capi/tests/c_api.rs refuses a pitch past MORK_MAX_PITCH and sends one at either end; server/tests/doll.rs's look
  stage: the watcher's DollInput takes each pitch the walker sends (up, level, down). PROTOCOL_VERSION 13,
  MORK_API_VERSION 20 (main's 19 plus one at the merge of 7a9e076).
- 2, the layer within content's limits: core/tests/doll_gaits.rs
  `the_pitch_bends_the_upper_body_by_its_shares_and_no_further_than_its_joints` (up raises the head's forward, down
  lowers it, the legs stay, every share bone bends, and past the joints' limits a steeper look bends no further);
  core/tests/doll.rs `the_pitch_bones_are_joints_their_limits_hold_and_take_their_shares`; core/src/content/figures.rs
  `the_pitch_shares_are_each_some_and_make_the_whole`.
- 3, two replicas: capi/src/remotes/tests.rs `separate_replicas_keep_the_same_presentation_through_a_snapshot_stream`
  now streams a changing pitch (0, 4000, MAX_PITCH, 2000, -6000, -MAX_PITCH, -1, 9000, 0) and compares DollInput,
  placements and palettes every frame.
- 4, the shot: open. content/sets/pitch.jsonnet and scripts/pitch.sh are in, but CI runs no scenario until
  task/ci-shots brings its Scenarios step to main; the framing rests on a port of worldgen's surface_height, unchecked
  until the first shot.
- 5: CI run 48171904260 (https://github.com/roobie/mork/actions/runs/48171904260) on the branch merged with main at
  7a9e076: linux (8m28s) and windows green. Open again once main brings task/ci-shots and naming-calls-2.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: a look bends the doll by content shares over named joints, each held to its rig limits; past the
  limits a steeper look bends no further (refs core/src/actors/layers.rs#apply_bend, core/src/actors/doll.rs#read_pitch)
- [ ] backlog: the Actors byte budget: with pitch an actor is 36 bytes and MAX_ACTORS 31, exactly the assert; task
  5's action bytes break it, so the assert or the datagram's layout must be revisited there
- [ ] perf: pitch adds 2 bytes an actor in Actors and 2 to an Input, and at most three bends (one Euler decomposition
  each) per doll per frame; nothing measured, as the order keeps measurement off this host and the change is below
  the frame's noise

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 wire, layer, content, capi and client changes; shot scenario written, waiting on task/ci-shots for CI
