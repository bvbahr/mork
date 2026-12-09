---
phase: finalize
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - pitch is in MoveInput and ActorState, carried on the wire to other clients, with the protocol bumped as the change needs and the API digest following the header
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
sends its pitch, held within `WALK_PITCH_LIMIT_TURNS` (`walk_pitch`, the keys `WALK_PITCH_UP`/`DOWN`).
`Motion::pitch` and `DollInput::pitch` carry it to the doll's pose; `layers::apply_bend` bends each pitch bone its
content share of looking up or down (dolls.json `pitch.up.share_percent` and `pitch.down.share_percent`, each
direction's making 100; the owner's split-up-down, 2026-12-09) and holds it to the rig's joint limits, the clamp
factored out of `apply_head_yaw`. Doll loading holds each pitch bone to be a framed joint that does
not twist last. Shot: content/sets/pitch.jsonnet and scripts/pitch.sh, with three headless players pitched by the
headless client's new `--pitch TURNS` (the window client refuses it), on level ground; the script shoots through
frames.sh's `frames_shoot` and `frames_held`, which frames_run shares, and takes env.sh's `stop_on_exit` and
`server_start <log> <seconds> [set] [sessions]` word for word from task/doll-proportions. It runs in CI's Scenarios
step (task/ci-shots), whose `shots-linux` artifact keeps its shots, and on rob1 as bundle-run.sh's `pitch`.
Out: the action layer and its residual pitch at the shoulder (task 5); saving the pitch with the character (a pitch is
not kept across sessions); easing the pitch between snapshots (the doll takes each pitch as heard, as it takes yaw).

## Context & constraints
- task 3's patterns: ActorInput{common, figure}, the `lower_body.*` content keys and their load-time faults.
- The rig (skelly.body doll.rig.json): spine flex -30..60, neck -30..40, head -30..30 degrees, positive forward;
  forearms twist last (`pronates`).
- Byte budget: ACTOR_BYTES 30 to 32, so MAX_ACTORS = (1150 - 26) / 32 = 35, down from 37, above the
  `MAX_ACTORS >= 31` assert. Task 5's 2 action bytes take it to 34 bytes and MAX_ACTORS to 33, as slice/avatar
  DESIGN.md's budget has it. Input grows by 2 bytes.
- Owner's order: nothing built or tested on this host; CI only.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
The owner's split-up-down is in (up 20/40/40, down 30/30/40); CI's shots show whether looking up now reads as a
person looking up. Then the lead's review and merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- CI run 48168802240 on 1a38d43 (https://github.com/roobie/mork/actions/runs/48168802240): linux (check, test, 9m15s)
  and windows green.
- 1, on the wire: core/src/protocol.rs `a_pitch_past_straight_up_or_down_is_refused` and the round trips of every
  message (an actor at -MAX_PITCH, an input at MAX_PITCH); core/src/movement.rs
  `pitch_is_where_the_actor_looks_and_moves_nothing`; server/src/pilot.rs's stale input keeps the pitch;
  capi/tests/c_api.rs refuses a pitch past MORK_MAX_PITCH and sends one at either end; server/tests/doll.rs's pitch
  stage: the watcher's DollInput takes each pitch the walker sends (up, level, down). PROTOCOL_VERSION 13,
  The C API change (`MORK_MAX_PITCH`, the pitch in `mork_core_send_input`) moves the build-stamped
  `MORK_API_DIGEST` with the header (task/api-version-bumps, main at 92bc167); no hand number.
- 2, the layer within content's limits: core/tests/doll_gaits.rs
  `the_pitch_bends_the_upper_body_by_its_shares_and_no_further_than_its_joints` (up raises the head's forward, down
  lowers it, the legs stay, each bone bends exactly its own direction's share of 0.3 rad up and down, the base doll's
  up and down shares differ, near straight up the bones whose up share passes their back limit are held there while
  the rest bend on, and past every joint's limit a steeper pitch bends no further);
  core/tests/doll.rs `the_pitch_bones_are_joints_their_limits_hold_and_take_their_shares` (each direction loaded as
  content has it, and a bad bone named under `pitch.up.` or `pitch.down.`); core/src/content/dolls.rs
  `each_direction_s_pitch_shares_are_each_some_and_make_the_whole` (each direction's faults, a missing direction,
  and the old flat `pitch.share_percent` refused as unknown). Targeted locally (content::dolls, the doll and
  doll_gaits pitch tests, mork-content's dolls): pass.
- The owner's split-up-down (drive-calls/2026-12-09-pitch-bend): up 20/40/40 (spine/neck/head), down 30/30/40. The
  rig bends spine, neck and head 30 degrees each back, and each bone is clamped on its own, so the head points along
  the look only while every share stays within its limit: a direction is exact up to 30 / (largest share) degrees.
  Neck and head have the same back limit, so equal shares reach it together; spine 20 then keeps the head on the
  look to 75 degrees up, as far as today's 30/30/40 did (and as down's does), with a third less spine. The owner's
  example 10/40/50 would cut the spine further but leave the head short past 60 degrees (10/45/45: 66.7); the walk
  looks up to 86.4 (`WALK_PITCH_LIMIT_TURNS` 0.24), where any spine share under 31 leaves the head short, 20/40/40
  by 9 degrees. Down keeps 30/30/40, the spine's lean that brings the legs into view (DESIGN.md section 4).
  CI run 48195520541 (https://github.com/roobie/mork/actions/runs/48195520541) on ae04476, linux (11m16s) and
  windows green, shot pitch-viewpoints/profile.png and quarter.png: beside 48186034952's, the up doll's chest stands
  more upright over its hips and the look up is carried by the neck and head, but at 0.2 turn (72 degrees) the head
  is tipped flat back and the trunk still leans back a little; the level and down dolls are as before.
- 3, two replicas: capi/src/remotes/tests.rs `separate_replicas_keep_the_same_presentation_through_a_snapshot_stream`
  now streams a changing pitch (0, 4000, MAX_PITCH, 2000, -6000, -MAX_PITCH, -1, 9000, 0) and compares DollInput,
  placements and palettes every frame.
- 4, the shot: CI run 48179010201 (https://github.com/roobie/mork/actions/runs/48179010201) on 5fc5eda: the Scenarios
  step's scripts/pitch.sh, with three headless pitched players (--pitch 0.2, 0, -0.2) and a window client, shot
  pitch-viewpoints/right.png and front.png in the shots-linux artifact. Both show the up doll's head and chest thrown
  back, the level doll upright, and the down doll bent over its feet, but on uneven ground (feet at about -25.5,
  -27.0 and -27.5 m), so the up doll floats. CI run 48186034952
  (https://github.com/roobie/mork/actions/runs/48186034952) on c4b8323 shot them from level ground:
  pitch-viewpoints/quarter.png and profile.png show the three dolls on one flat, feet on the ground, the up doll's
  head and chest back, the level one upright, the down one bowed.
- 5: CI run 48186034952 on the branch merged with main at 1625f73 (task/naming-calls), with the review's fixes:
  linux (16m55s) and windows green.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: a pitch bends the doll by content shares over named joints, looking up and looking down each by its
  own shares that make the whole (the owner's split-up-down, 2026-12-09), each bend held to its rig limits; past the
  limits a steeper pitch bends no further (refs core/src/actors/layers.rs#apply_bend, core/src/actors/doll.rs#read_pitch,
  core/src/actors/doll.rs#Pitch, core/src/content/dolls.rs#PitchContent)
- [x] backlog: a player spawns on its own column's surface height, though its collider is wider than a voxel, so
  one spawned on a slope or beside a rise stands on a higher neighbour (refs server/src/actors.rs#spawn_state); the
  pitch set's first seats stood on uneven ground for it
- [x] backlog: pitch.sh delivers most of B-CIRWSNYZCCMJIJB7's second note (scripted players a windowed client
  watches and shoots, in CI's Scenarios step and on rob1): note it there, leaving the walking player and the
  two-windowed-client check
- [x] perf: pitch adds 2 bytes an actor in Actors and 2 to an Input, and at most three bends (one Euler decomposition
  each) per doll per frame; nothing measured, as the order keeps measurement off this host and the change is below
  the frame's noise

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 wire, layer, content, capi and client changes; shot scenario written, waiting on task/ci-shots for CI
- 2026-12-09 merged task/ci-shots from main, the pitch scenario in the Scenarios step; the shot reads on CI run
  48179010201
- 2026-12-09 merged main at 1625f73 (task/naming-calls): the branch's additions take its names (dolls.json,
  DollsContent, the base set); MORK_API_VERSION 22
- 2026-12-09 Fable review fixes: the byte budget corrected; "pitch" for the datum, not "look"; one --pitch bound;
  pitch.sh through frames_shoot and stop_on_exit; the seats on level ground; the bend's clamp and the foot's place
  tested
- 2026-12-09 merged main at 58300c2 (keys-stop); the owner's call split-up-down (drive-calls/2026-12-09-pitch-bend):
  `pitch.share_percent` became `pitch.up.share_percent` and `pitch.down.share_percent`, up 20/40/40, down 30/30/40
- 2026-12-09 merged main at 2d9d36a (validate-one-way, overarching review 7); MORK_API_VERSION 23
- 2026-12-09 CI run 48195520541 green; merged main at 717ba89 (api-version-bumps): MORK_API_VERSION gone, the
  stamped MORK_API_DIGEST follows the header
- 2026-12-09 CI run 48199043841 on f2180c1 (the merge with main at 717ba89): linux and windows green
- 2026-12-09 owner (pitch-up sheet): up-shares = 20/40/40 as built. Merged to main (merge/pitch, CI 48201832829 green). Harvest: D-T4XN34WA533CVCBK, B-OZ6LMGI4EJ3UCC3D, note on B-CIRW; perf: 2 bytes an actor and an input, three bends a doll a frame, unmeasured (below the frame's noise)
- 2026-12-09 phase execute → finalize
