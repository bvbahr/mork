---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-18
success_criteria:
  - A ladder block from content is climbable by a body with the climbing ability, and a player climbs it with their own prediction holding.
  - zombie_1's body cannot climb, so a pursuer whose player climbed a ladder stays below.
  - The climb movement mode takes the spare value of the mode's two wire bits (D-WVI7RZ4E2DOVIKAN amended). Climb edges per body class left the slice (owner, 2026-12-18) for B-LONXPTJ2CS4VMFVE.
awaiting: owner
awaiting_since: 2026-12-21
---

# slice/ladder

## Purpose
A player climbs a ladder and zombie_1, which climbs neither ladders nor walls, does not follow, under the same rules for players and mobs: climbing is a body ability in content (horde PLAN.md, slice 4; D-5QXBUJ72AO4XZ4JQ).

## Scope
In: a ladder block from content, climbable by a body whose habitus can climb, held on by F; the shared step's Climb
mode, predicted by the client and judged by the server; one ladder shaft in every generated building; the own player's
exact base on the wire so that prediction and server agree; zombie_1 following no ladder.
Out: per-class graph edges (backlog), stairs between floors, the pursuer following sounds through floors.

## Context & constraints
The same rules hold for players and mobs: the ability is the body's habitus, not `NavigationContent`. The server is
authoritative and the client predicts its own player, so the step is deterministic and shared (D-276Z5EFVMZJ73CIW) and
pools are static (D-PSG42SGCEEZ762OS). The wire's mode field has a spare value that Climb takes
(D-WVI7RZ4E2DOVIKAN amended). The told budget derives from the actors header, which the exact base grows to 66 B
(told's DESIGN holds the figures). The owner's play checks of steps 4, 8 and 9 need the demo.


## Next
Hold: Waits on the owner's play of the climb: sheet ladder-play on the mork shelf (3 questions; servers 7784 clean, 7785 impaired). Then step 11 closes the slice.

All steps are done and the owner has played and approved it. The slice closes when main's CI has passed on the joined ladder.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 4's shafts cost no world tick on rob1 (20261218T071131Z-scenario-world, at 4dcd0bf7): p99 hunt32 16.0, hunt128
  16.1, r128.concentrated 24.1, run 23.8 ms, inside main's spread of the last two days (16.9–18.2, 16.3–24.3, 18.9–24.8,
  20.2–24.8); generation and nav cost as main. hunt128's oldest route held 142 ticks (main 12–30) and 6 routes were
  released (main 0): to look at with step 10's zombie_1 proof. The first try, at 907e3bd0, aborted on
  B-4OAHGWGOWVWDGMBR, not on the shafts.
- The exact own base (the header carries the player's offset and velocity as six f32) was reviewed MERGEABLE by astra after three re-checks (/scratch/agent2/mork/ladder/exact-base-recheck3.md). The local route ran with 0 unexplained corrections. The reference-machine route run at 4400b007 (0.0 % other load) passed with 0 unexplained corrections (logs: deploy/U-XWPI4BZZ2RW5YX6D-4400b007c4/world on gpc21). The R128 downlink re-taken on the 66 B header in the same run (20261219T033241Z-scenario-world): 303 and 309 kbit/s of 500, told's Evidence holds the figures.
- The owner's play on the demo (ladder-play, 2026-12-21): the climb feels right on both servers and another climber looks right; the shaft was found, but its two-wide ladder read as "two adjacent, thin, ladders". task/ladder-rails draws ladders side by side as one, and the owner approved that look from the before and after pictures (shelf, ladder-play/rails, 2026-12-21) and again once merged. The play was on the demo-doorway set; the answers do not mention its zombie, so that none follows rests on the course.
- The joined ladder (task/ladder-rails, merged as 41299d9e): the frame run on the reference machine at the measured view reads gpu-terrain p99 4.29 to 4.35 ms on the branch (510f0a94) and on main (6ea2727f) alike, means 3.60 and 3.60, gpu p99 6.66 to 6.72 both; no ladder was near the eye, so a close ladder's own cost is unmeasured. The merged tree passed check, analysis and the whole suite; astra found nothing.
- Criterion 1: `core/src/movement.rs` and the replay's tests, `predicted_walk::route` with its climb leg (0 unexplained corrections on the reference machine), and the owner's climb on both servers. Criterion 2: `sim/ladder.rs`, where the pursuer of a player who climbed stays below. Criterion 3: the mode's pins and the wire's round trip; no graph knows a ladder, which the owner took as the scope, and B-LONXPTJ2CS4VMFVE carries the edges.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: the second draw of ladder pages → D-ZS43UVPNS5JBWJAV
- [x] process: a change to the terrain shader is measured on the reference machine before it merges → D-ZS43UVPNS5JBWJAV
- [x] backlog: climb edges per body class, with a climb_cost → B-LONXPTJ2CS4VMFVE
- [x] backlog: stairs connect most floors and ladders only the top one or two → B-4DLQXVVWARCWELCG
- [x] backlog: the pursuer follows sounds through floors → B-W2JVE44F2Y6DECXO
- [x] decision: a key's press and hold exclude each other → D-OEGZ4WQCFBBA256A
- [x] decision: the movement and input records brought forward → D-WVI7RZ4E2DOVIKAN, D-WOOMKLKSYA4SIZUH, D-NTKW5HHXYHUXCDWG, D-Q444HUINPIEZKE4O, B-5KNTTHYPVXJ4CNQU
- [x] backlog: step 4's run with 128 hunters held a route 142 ticks → a note on B-IZCKTFB64LTVZQRD
- [x] learning: a close software shot of a building needs a temporary viewpoint and a shorter view → dropped, the next such shot finds it out in one try

## Log
- 2026-12-18 initialized
- 2026-12-18 ladder pages split from other terrain: own page flag, cull list and discarding pipeline
- 2026-12-18 review of the split: worker page scratch sized for a mesh's ladder page, ordinary shader as main's,
  both assembled fragment stages checked for discard at init
- 2026-12-18 e60e77c6 fixed two undefined-behaviour bugs astra found in client/src/shader_discards.c (its commit lacks
  the unit trailer because STATE.md was not staged with it)
- 2026-12-18 step 4: worldgen v3, a shaft in every generated building
- 2026-12-18 review of step 4: the roof wall's chunk-edge tests are split by axis, one with the roof under a chunk
  edge, and assert the column tops directly
- 2026-12-18 step 5: the Climb mode's contract, nothing enters it yet
- 2026-12-18 review of step 5: a saved mob in Climb is refused, and stepping_mode's asks are admitted ones
- 2026-12-18 step 6: climbing in the shared step, the actions through the pilot and the replay, the hearing rules
- 2026-12-18 review of step 6: completion and every other mode flip in a climb are decided from the told frame, a climb ends only where the box rests, capture is anchored to the run hit, a jump needs a grip
- 2026-12-18 re-check of step 6: the run held is the one the body is on or moving toward, a jump off the roof walks off first, a descent stops on the solid ground it meets
- 2026-12-18 second re-check of step 6: a descent ends before any pull and stands where support was judged, the overlay test places over the rung, the roof hop walks off whichever way it looks
- 2026-12-18 third re-check of step 6: mergeable; the hatch descent's box overlaps the slab by the centimetre its name says
- 2026-12-18 step 7: actions on the wire, the keys byte, the header's climb byte and stalled_seq, the Stalled build state, the C API's action and level
- 2026-12-18 review of step 7: a stall is taken from each own word before the pump coalesces them, the replay tests encode the own actor with its header and cover the proof's discontinuities, the surviving action's tick is proved against the pilot's, the ladder phase runs in the determinism scenario
- 2026-12-18 re-check of step 7: the replay proof covers a stale wait that resumes, overdue grab and let-go orders, residency stalls over a neutral input and a pending grab, a delayed descent from the top, and a relocation through restart alone
- 2026-12-18 second re-check of step 7: a pending grab's key expires by itself before the hold resumes, and relocation and rejoin are replayed well past an outstanding grab
- 2026-12-18 step 8: press and hold on the client, F as one row pairing let go and grab, the resolver on the frame's clock, the firing queue, `controls.hold_ms`
- 2026-12-18 review of step 8: the panel's cancel also follows each UI update, the backpressure tests refuse with both outcomes and assert the head offered again, the focus-loss test steps before the late release, dropped firings are reported, and step 8 reads as implemented until the owner's climb
- 2026-12-18 re-check of step 8: each failed attempt in the backpressure tests is counted as an offer, the offered action cleared before it
- 2026-12-18 step 8 reviewed mergeable; D-Q444HUINPIEZKE4O's ref follows the key table to client/src/walk.c
- 2026-12-18 step 9: a climber's body faces its wall and its head the look; the own wall is the shown pose's, another climber's read from the replica, falling back to its look
- 2026-12-18 review of step 9: the own body's support and velocity follow the shown pose, a climb holds the legs straight whether its wall is known or not, and a placement reset faces the body at once
- 2026-12-18 step 10: predicted_walk's climb leg with Manoeuvres::CLIMB, and sim/ladder.rs, the pursuer that does not follow; awaiting the reference-machine run
- 2026-12-18 review of step 10: the course's forgetting deadline is fixed at the walk's end and its perception comes from the senses the hunt was given, and the route's climb is an ascent phase checked against the server's states, apart from its return
- 2026-12-18 re-check of step 10: the course reads only the senses a tick gave, the ascent must end on the roof clear of the run and compare replays that began on the climb, and its large corrections are looked for behind late inputs
- 2026-12-18 second re-check of step 10: the ascent walks 1.3 m onto the roof, every moving leg's large corrections are looked for behind late inputs, and the one found with none is a climb replay that disagrees at the pull's arrival (reported, not fixed here)
- 2026-12-18 climb's pull decides its arrival from the told position, as a replay from a snapshot is told it; the step's pin moved from 880276022186930631 to 18306591190033351889
- 2026-12-18 third re-check of step 10: the climb decides its stops and the speeds it pulls and climbs from on the told frame, a sweep of whole climbs pins the server's step to a replay's, and the route's accounting reads the core once a tick and names when each input was taken by the server's acknowledgements; the step's pin moved from 18306591190033351889 to 14905529702376848143
- 2026-12-18 fourth re-check of step 10: a body that holds a ladder or takes hold is stepped from the told state entire, deciding and moving, the whole-climb sweep compares exactly over every facing, width and ledge and counts its transitions, and the route locates a base only on one rebase in all the tick's pumps; the step's pin moved from 14905529702376848143 to 9310516558856559685
- 2026-12-18 fifth re-check of step 10: a told start is settled, each axis in turn put back out of a solid it overlaps by no more than a skin and a quantum, for a held body, a body taking hold and a replay's base, so rounding on an axis the move is not along cannot snag the pull; the slide takes no tolerance again; the design says so and names the climb's bias
- 2026-12-19 the own player's exact base rides part 0's header (header 42 -> 66 B, Q 770 -> 746, shed-free 323 -> 313, stable set 332 -> 317, K exhaustion 3,675 -> 3,555); the replay starts from it and the climb decides and moves on the raw state again, so the told-frame decisions, the settle and the slide tolerance are gone; the step's pin moved from 9310516558856559685 to 880276022186930631 and the wire's from 4410599902713598834 to 16950242423152132698
- 2026-12-19 astra's review of the exact base: the reader refuses an offset outside its chunk and a speed past the record field's, the fallback shows the exact state the replay publishes (`player.told_position` stays the grid's, for aiming), the climb's two remaining wire-quantum allowances are the float's error for the own body (half a quantum stays for an onlooker's told state), and a capi test sends an off-grid held body through the wire and the replay to the server's step to the bit; the step's pin did not move (880276022186930631) and the wire's moved to 16950242423152132698
- 2026-12-19 astra's re-check: the proof's rounded counterfactual keeps the climb and its facing, so rounding is shown to disagree on some starts; the player is shown where the server holds it (the header's exact offset) from the word on, with or without a replay, and `told_position` stays the grid's for aiming
- 2026-12-19 astra's second re-check: ending a world session returns the player to the exact position the server's newest word held, and not to the grid's `told_position`
- 2026-12-19 phase initialize → execute
- 2026-12-19 review 70's finding 1 moved the roof wall's rise into shape content (`roof_wall_rise`, 2..=16, in the structural identity), and `Building` holds its `top`
