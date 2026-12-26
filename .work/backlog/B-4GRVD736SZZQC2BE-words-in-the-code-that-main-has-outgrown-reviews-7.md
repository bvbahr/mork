---
created: 2026-12-23
---

# B-4GRVD736SZZQC2BE Words in the code that main has outgrown (reviews 77 to 94)

## Why
Each tells a reader something the code no longer does.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- The queue comment in server/src/sim.rs and the test's name in server/src/pilot.rs: what is held is every build a client can predict, not every build it can send (79.5, B-SVMG73J5FYN2PMYR).
- client/src/window_main.c: a profile covers a session, not a view distance (78.4).
- core/src/content/server.rs (the told settings) and capi/src/remotes.rs: a repeat is eligible each configured turn, not promised, and the client judges the ticks between two words, not a lost turn; `r256.without` in server/tests/world.rs drops the near players' rank and the repeats, not the hunters' rank (80.2).
- core/src/predict.rs, on `Predictor::aim`: aim, the replay's collision and the drawn overlay read the replica by rules of their own, so the view is not all that is drawn (80.3).
- server/tests/world.rs (the players trial) and tools/harness/src/trial/logs.rs and report.rs: `uplink_kbit` is the busiest uplink raised to one input a tick, not what was received; the report's heading and the trial's opening comment say so (80.4).
- server/src/sim.rs, on `step_mobs`: mobs are not all stepped in id order. After the players come the tiers, then the reduced tier's round of falls and checks, from the last one served, then the full tier in id order (83.1, 84.1; D-BN5TKHGKJBAZO7PI).
- server/src/stats.rs, the `reduced:` line and `reduced_reads_most`: the most charged to the allowance in a tick, which leaves out the reads over held ground (83.3). `reduced_held_reads` counts those of checks as well as of falls (84.2).
- tools/harness/src/frame_gates.rs, `none_left_out` as `lit` calls it: the error says the missing lit actors stand on the picture. The count is of the nearest band's actors whose middle a beam lights, wherever their feet are (85.2).
- core/src/replica/queue.rs and core/src/session.rs, on the edit pools' capacities, with `MAX_RUN_EDITS` in core/src/protocol/edits.rs: they are counted in edits and full jobs, not in the heaviest ticks the rules allow. How many edits a tick can make to a chunk follows from the content's desk, its player count and what hunters may break in a tick, and one tick can fill more than a job (87.1, 93).
- server/src/stats.rs, `mobs_waiting` and `mobs_unwanted`: ticks a mob lacked a full step, for ground not held yet or for lying outside every player's reach. It may have walked on them (88.1; D-7ZSMOGYIDFXYGOEJ).
- server/src/mobs.rs, `WAY_TICKS`, and server/src/sim/reduced.rs, `ASK_AGAIN_TICKS`: how long a way is and when the next turn is due, not the most between two turns, since the round may serve it later (88.3).
- server/src/stats.rs, `mob_check_wait_longest_ticks` and `mob_check_waits`, and the `promotions:` line of the stop report: the longest wait of any mob due a reduced turn, most of which only clear a way. It belongs on the line of the turns; the two promotion counts stay apart (88.4).
- server/tests/servers.txt, `world::scenario::world`: L512's world is named twice, and two are not named (90.5): P256's, which needs a laying desk with room for the requests queued ahead and four sites, and the one where the players build spread out, which needs ground nobody has dug and the players apart. Nor are the three with content sets of their own, a process each: `routes`, `b256` and `r256.besieged` (93).
- server/src/desk.rs, on `Inner::replies`, the message in `serve` and `a_callers_next_request_goes_to_the_next_tick`: a place is held by each request until its reply is taken, not one by each caller, and one answer a tick is what a caller that waits for each reply gets (90.1; D-6SOY4R5SXJMLFWWL).
- server/src/sim/states.rs and server/src/stats.rs, `HeldByPack` and `held_by_pack` with their report line: the state is a stuck hunter with no block in its way, whoever or whatever holds it, so `stuck_unobstructed` (91.2; slice/tiers' DESIGN-straight.md, section 5).
- core/src/world/slope/reach.rs, on `StepBox`, with server/src/residency/step_box.rs: the box takes in what moving reads, the step and the jump probe, not every way a mob's tick reads the world. What asks a hunter's obstruction reads outside it (91.3; D-7ZSMOGYIDFXYGOEJ).
- server/src/sim/doorway.rs, on `SIGHT_TICKS`: the budget that bounds a first route on cold ground is the routing fixture's, not the shipped set's, which has none (92; D-4CAVBY52XNUR55NB).
- server/src/sim/states.rs, its opening: an obstruction is not always a held block. Ground that is not loaded reads as solid and can be one (92; D-7ZSMOGYIDFXYGOEJ).
- core/src/protocol.rs, the test `a_pitch_past_straight_up_or_down_is_refused`: the pitch comes before an actor's last deed, which need not be a build (93).
- capi/src/remotes.rs, on `heard`: the frame's tick dates remote swings as well as builds (93).
- core/src/content/actors.rs, on `HuntContent`: losing sight is not all that starts the count of `give_up_s`. Hearing its target and hits that do damage keep it at nothing (93).
- core/src/content/server.rs, on `digests_per_tick`: it is the batch there is room for, not what a client hears each tick. Cracks take some of its bytes in the ticks that carry them (94).
- server/src/sim/pack.rs, its opening and `hunters_going_opposite_ways_through_one_door_pass_one_another_within_the_owners_seconds`: those hunters are ones a wall held and that step to the door. Two that walk straight in on its line do not pass (94.3, B-NQVOBPSSJB3TJN3E).
- server/src/spacing.rs, its opening: the push that comes back in the lane is a stepping hunter's, one with a `DoorStep`, not that of every hunter without a route (94.3; D-RKBGQLEFAYO4LGIZ).
- client/src/terrain.c, on the three sources: terrain without cracks pays nothing for them but for the ladders, whose pipeline always reads the grid (94; D-ZS43UVPNS5JBWJAV).
- server/tests/servers.txt, `world::scenario::world`: `r256.spread` has a world of its own too, from a seed of its own, on whose ground every cell of the spread can hold a hunter (95).
- capi/src/remotes.rs, its opening: the server sends of actors every tick, not of every actor every tick (95).
- core/src/content/client.rs, on `step_ms`: `blend_per_s` eases the others only while they are told often; one told in turn closes its gap over the time to its next word (95).
- server/src/sim/herds.rs, its opening: a horde's tick counts are unchanged by a restart at the same tick rate only. At another rate the reader of the save rescales them (96; L-GX5ZKLXHTUFOKJFP).
- server/src/sim/herds.rs, on `draw_in_area`: no drawn point is thrown away, but the bounded numbers it is made of still are, in `below` (96).
- server/src/sim/states.rs, on `steer_seen`: within its reach a hunter takes no route, but it need not stand yet, since it slows over a stretch on both sides of the reach (96).
- README.md, on the pack: that the push comes back in the door's lane without stopping anyone holds for a zombie that stepped to the door, not for every one in a lane (96, as 94.3).
