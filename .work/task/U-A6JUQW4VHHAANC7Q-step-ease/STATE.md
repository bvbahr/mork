---
phase: finalize
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - the client eases its eye and each doll's root over a step-up of up to one voxel, client-side only; the sim's and the wire's positions are unchanged, and a fall or teleport is not eased
  - an existing client or replica test is extended (no new server test, no wall-clock assertion) to show the eased height rises monotonically to the stepped height within the easing time in simulated frames, and that a teleport is not eased
  - shots or a short clip of a step in first person and on a doll, linked through dert, for the owner's feel call; check, the suite and CI green
---

# task/step-ease

## Purpose
A grounded actor's voxel step-up reads as a smooth rise in first person and on a doll, not a 0.5 m jolt, with the sim's position exact

## Scope
In: the own actor seen from its eyes, and the camera's eye over it, lag below a step up the sim lifted it and rise
to it over content's `world.remote_easing.step_ms` (`capi/src/remotes.rs#StepLag`, `Remote::hear_step`); the lag
reaches C as `MorkPlayer::step_lag`, which `camera_on_player` lowers the eye by.
Out: the other players' dolls, and the own doll seen from outside: their blend (`remote_easing.blend_per_s`) eases
every move, a step among them, already. Prediction of the own player, the aim from the sim's eye.

## Context & constraints
Checked first: the client eased the others' dolls (an exponential blend toward the server's word) but stood the own
actor seen from its eyes, and the eye, exactly where the server said, so a step jumped 0.5 m in one frame. The sim's
and the wire's positions are untouched: the lag is drawn only. A step is a move from the ground to the ground, up by
no more than the kind's `step_height` and no farther across than its `walk_speed` carries it between the two words;
a move it could not walk is a teleport and ends the lag; a jump or a fall adds none. The eye and the own body share
one lag each frame (the core's pump reads it into the view before the eye is placed, the actors' pump draws by it
and then lets it fall), so D-AU2CCJZVZMBZ6TH4's near-plane bound, which is relative to the body, holds.

### Origin
Promoted from backlog: B-7AZEEEXAFBYLJYC2 The eye and the body ease up a stepped voxel instead of jumping 0.5 m

### Why
A grounded actor steps up a voxel in one tick (D-4DJW22T654YXHX4K), so the eye and the body jump 0.5 m at once; a step reads as a jolt in first person and on a doll.

### Notes
- Smooth the client's eye and the doll's root over the step, on the client only: the sim's position stays exact.
- Check first whether the client already eases it.


## Next
Held for the owner: the rise's feel (200 ms), asked again with play instructions on drive-calls/2026-12-11-open-calls, question step-feel. On the answer: set step_ms if changed, harvest and close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1: `Remotes::advance` draws the own actor seen from its eyes at the told position less its step lag and
  `camera_on_player` lowers the eye by the same `MorkPlayer::step_lag`; nothing on the server or the wire changed.
- Criterion 2: `capi/src/remotes/tests.rs#the_own_actor_is_drawn_stands_where_told_from_its_eyes_and_strikes_at_the_click`
  extended (`rises_up_a_step_from_its_eyes`): at 64 frames a second, drawn where it stood as the word comes, strictly
  rising, each frame's height the step less the eye's lag, risen within ceil(step_ms / frame) = 13 frames; a teleport a
  step up (also midway up a step), a rise past the step and a fall are drawn where told at once. No server test, no
  wall-clock assertion. `cargo test -p mork-capi --lib remotes`: 4 passed.
- Criterion 3: frames of a walk up the base world's natural steps from the first-person set's seat, seen from the
  eyes, captured under Xvfb (llvmpipe, about 11 frames a second), at step_ms 1 (as before), 200 (content) and 1000
  (slowed, to show the curve), and looking down at the own doll's hands: http://10.11.1.15:8765/_/s/2dovfl4qc5
  (`strips.png` sets the middle of each frame side by side in time; the GIFs play the frames at their times and at a
  quarter speed). Check: green (30 s of 60).
- Suite (`mise run test`, on a1c9f1b3, load average 15.9): 706 of 708 passed; the two failures are server tick
  budgets under the load (`eight_walking_players_hold_the_tick_budget_and_the_steady_rate`: the sim waited for loads;
  `a_join_among_seven_idle_players_misses_no_tick`: skipped ticks), which this client-only change does not touch.
  Log: `evidence/suite.log` at the link above.
- Merged 4321fceb; CI 48568762956 green on both jobs at fc97b570 (drawn steps 77 s of 105). Clips: http://10.11.1.15:8765/_/s/2dovfl4qc5

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf: a few float operations per own word and per frame, nothing per other actor beyond a decay; no
  measurement needed, no gap left. → the closing commit
- [x] decision: the own actor seen from its eyes, and the eye, rise up a walked step over content's
  `remote_easing.step_ms` (ease-out, lag shrinking as the square of the time left); a teleport ends the lag; the
  others keep their blend. Closes D-4DJW22T654YXHX4K's "follow it over a few frames" consequence. → D-BWD3ZZNLOFHRNKOO
- [x] backlog: the aim (`build::aim_from`) is taken from the sim's eye while the drawn eye lags up to a step lower for
  step_ms, so the block under the crosshair can differ from the one aimed at for that long; the owner to say whether
  it matters. → B-F72HWL3DLI2HOHJE (owner, step-aim = backlog: accepted for now, a design for consistent aim)
- [x] backlog: the others' blend eases a teleport too (only a move past `MAX_MOVE_METRES` snaps), unlike the own
  actor's step lag. → B-NOR756USZ5J22677
- [x] learning: frames of a windowed run can be taken under Xvfb with `xwd -name mork` (the client titles its window
  mork) and converted as taken; raw dumps are 3.7 MB a frame, so never keep them, and never in /tmp (a tmpfs). → L-7JCOVNHRXLVOQIBP
- [x] backlog: content's remote_easing.step_ms also holds the own actor's rise seen from its eyes, the one case that is not remote; rename it at this task's close (review 32, finding 6) → B-NA72JVMCOOWWRCKT

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 owner, step-ease sheet: step-aim = backlog (B-F72HWL3DLI2HOHJE); step-feel unanswered, "I need to eyeball it": how to build and play main given in the drive's message
- 2026-12-11 owner: keep-200 on drive-calls/2026-12-11-open-calls (step-feel); harvested and closed
- 2026-12-11 phase execute → finalize
