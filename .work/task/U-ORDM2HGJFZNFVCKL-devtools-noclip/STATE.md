---
phase: finalize
parent: U-EX6NCONVBB2LK22F
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - 'The shared step moves an actor in the `fly_through` mode through solid voxels at its kind''s fly-through speeds, with no gravity, held to the world''s heights, never grounded; an actor of a kind with no fly-through part walks (core/src/movement.rs tests written first and seen failing: `a_fly_through_actor_passes_through_a_wall_and_a_floor_at_its_speeds`, `a_fly_through_actor_is_held_to_the_world_s_heights`, `a_fly_through_actor_of_a_kind_with_none_walks`)'
  - An actor asking to leave `fly_through` while its box overlaps solid voxels stays in `fly_through`, hanging, until its box is clear, and takes the mode it asked for at the first tick it is; entering a mode, and leaving one outside blocks, takes effect at once (`leaving_fly_through_inside_blocks_waits_for_a_clear_box`, seen failing first)
  - The server holds the asked mode in the seat's `Pilot`, and the pilot's `restart` sets it to the placed state's mode, so a relocation never drops a player back into noclip (`a_restart_sets_the_ask_to_the_placed_mode` in server/src/pilot.rs, failing first)
  - 'The cross-host pin, in two commits: the `fly_through` branch lands with the digest unchanged at 16_766_201_874_696_182_323; then a trajectory `through` (rises off the floor, crosses a wall in `fly_through`, asks to walk inside it, waits, walks out, falls and lands) is asserted in `the_pinned_trajectories_do_what_each_is_pinned_for` and moves `the_step_is_pinned_across_builds`'' digest once, reviewed against the trajectories (D-276Z5EFVMZJ73CIW), passing on CI''s linux, windows and windows-run jobs'
  - 'Content: a kind flies through blocks only by an optional `fly_through` habitus part, refused at load when a tick at the tick rate would carry the actor past the held reach (`a_fly_through_part_past_the_held_reach_is_refused`, seen failing first); the base player has one (20/12/60) and the test pack''s player one no faster than its flight (8/4/20), so the contested-place margins `highest_speed` sizes stay within reach; the base client''s tool list has Noclip (key N, mechanism `fly_through`) after Flight; the server admits `fly_through` only under its grant and for a kind with the part, grant first (server/src/devtools.rs''s admission test extended, failing first)'
  - 'A phase of the shared walk scenario (`fly_through_the_wall_and_leave_inside_it`, called from `scenarios::walk::a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall`) passes: the granted player turns noclip on, passes through the way''s wall to its far side, comes back into it at a partial speed, is asserted to overlap the wall, asks to walk while inside, is told `fly_through` and does not move for as long as it asks nothing, then walks out, is told walking once its box is clear and stands on the floor on the near side; it never runs past the held chunks (`wall_z + 6`), the phase stays under about 100 ticks and prints its count; no prediction stall, and server/tests/servers.txt gains no entry'
  - 'The client: after every replayed step, whatever the mode, the replay gives up (shows the server''s pose) unless every chunk the box touches is resident (`a_fly_through_replay_gives_up_where_the_client_holds_no_chunk`, failing first); the wire carries the new mode in the actor''s flags and an input (protocol.rs tests); a fly-through move at its speed is no teleport (capi/src/remotes/tests.rs); the window UI scenario''s shots, taken by key presses, show the panel listing Flight and Noclip and Noclip turned on with N; README''s controls paragraph names Noclip, N, and leaving it inside blocks'
  - '`mise run check`, analysis and `mise run test` pass, and CI''s linux, windows and windows-run jobs pass at the branch tip; the linux job''s test times against main are read before the merge, and, as the window UI step grows, one counted `mise run suite-measure` runs before the merge with its step lines in Evidence (AGENTS.md, Adding a test, item 5)'
  - 'Owner only, after the merge, on the demo server: the owner plays noclip and judges its feel and speeds, and whether leaving it inside a wall should lift the player to a place they can stand instead of keeping noclip until the box is clear (this design''s default); their word goes in Evidence, and a lift, if asked for, is a backlog item, not this task'
---

# task/devtools-noclip

## Purpose
Developers and modders pass through the world's blocks with the devtools panel's Noclip, a tool apart from flight, under the server's grant, and never end up held fast inside blocks when they turn it off (slice/devtools, criterion 4).

## Scope
In:
- the `fly_through` movement mode in the shared step (no gravity, no box test, the world's heights bounded by the step itself);
- the rule for leaving it inside blocks: the asked mode waits for a clear box, judged in the core, held in the seat's `Pilot` and reset by its `restart`;
- the habitus's optional `fly_through` part with its speeds, held to the step's reach at the tick rate, and every reader of a kind's fastest speed taking it;
- the server's admission of `fly_through` (grant, then kind), the wire's new mode value, the client's mode names;
- the base content: the player's `fly_through` part, the Noclip tool and its words;
- the client's replay staying within the chunks it holds, whatever the mode;
- README's controls paragraph;
- tests first: the core's module tests, the pin's new trajectory, the shared scenario's phase, the window UI shots.

Out:
- lifting the player out of blocks when noclip is turned off inside them: the owner judges it in play, and a lift is its own backlog item if asked for;
- a character that comes back inside blocks (left there in noclip, or built over while away): it re-enters walking where it was left (D-O6BDOCIVQ4Z5N5CU), as a walled-in character does today; a backlog item (Harvest);
- a press of N cancelling a leave that waits: B-SSH5KSN6OQL55IUE's fix covers it;
- the client predicting a mode change before the server's word: the replay still learns every mode change from the snapshot, as it does for flight;
- the playtest flavour (task/devtools-playtest) and the admins grant (task/devtools-admins);
- moving the walking keys into content (B-VXMLRC5DXCKQLQL7) and a free camera without a body (B-POK4PYL5G3AJ7QF2).

## Context & constraints
- The tracer (U-XW575WHSGD76YXHU) built the frame this fills: `MorkMovementMode` with its wire values (`core/src/movement.rs`), the habitus's `flight` part held to the reach (`core/src/content/habitus.rs`), the server's admission (`server/src/devtools.rs`, D-TCYKJKATCXJSE3NR: grant first, then kind), the mode as an optional of the input and in the actor's flags byte (`core/src/protocol.rs`), the client's tool list (`content/local/client.ts`, `DevtoolMechanism` in `core/src/content/client.rs`) and the walk scenario's flight phase (`server/tests/scenarios/walk.rs#fly_under_a_ceiling_and_land`).
- Cornerstones: D-276Z5EFVMZJ73CIW and D-EXHBTKQYWWCHTYMC (one deterministic step in the shared core, pinned across hosts: L-E5AAIB34ONQEFPQV), D-PSG42SGCEEZ762OS (no allocation past a frozen block), D-3POLEMZNRYHNLS6C (game-neutral mechanisms: `fly_through`, never "noclip", in code), D-B55FU43Y54ZJ5EEM (the server admits every mode change).
- Structural: D-LXITY4FRZ3FZWPD2 (a flier is never grounded), D-4CXQJOFPTWSCCYRH (a player steps only while the chunks around it are held), D-WBK5FRXWG7ZVCJJW (a mode not admitted is denied), D-UHPSJ722ZYLIDYK3 (a tool's key is checked against the reserved keys), D-VZPQDJVWHHPG62Y5 and D-BO76MB5FWQ7BZIEV (the panel's keys; a scripted run presses a tool by key).
- The actor's flags byte has two mode bits (`MODE_BITS`): a third mode fits, a fourth would not, and a byte more of an actor costs datagram room (L-LV4XWVD3MPHJB3NI).
- Tests extend before they add (AGENTS.md, Adding a test): the module's tests first, then a phase of the shared walk scenario, no test that starts a server of its own.
- Content is moddable, code is logic: the tool, its key, its words and the speeds are content; the mode and the leaving rule are code.
- Shared files with task/devtools-playtest, coding in parallel: README.md's devtools paragraph, `tools/harness/src/run/window_ui.rs`, and the C API header and its digest. Whichever merges second rebases onto the first and regenerates the digest (DESIGN.md, Risks).

Owner items, none blocking; each default stands until the owner answers:
1. Lift or stay when noclip is turned off inside a wall: default stay in noclip until the box is clear; judged in play (the last criterion).
2. A character that comes back inside blocks: recommended to stand it on its column at the join with the existing `movement::stand`, whatever the grant, keeping one known mode at every join; a backlog item (Harvest), not this task.
3. N cannot cancel a leave that waits for a clear box (the panel toggles against the told mode): acceptable for now; B-SSH5KSN6OQL55IUE's fix covers it.
4. Noclip's speeds 20/12/60 (flight's 10/6/30; about 3.3 m to stop) and its key N: judged in play, notably how precisely the player stops near walls.

## Next
Close: merged 843cd0b7, criteria 1 to 8 verified, harvest done. The last criterion (the owner's play of noclip on the demo server) and owner items 1 and 4 pass to slice/devtools as reviewed defaults.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Tests seen failing first (they name API the unchanged code lacks, so each failed to compile):
  - core/src/movement.rs: `no variant ... named FlyThrough found for enum MorkMovementMode`, `cannot find function stepping_mode`, `no field fly_through on MorkHabitus` (19 errors in all) for the four movement tests.
  - server/src/pilot.rs: `no method named asked found for struct Pilot`, `this method takes 2 arguments but 3 were supplied` for `a_restart_sets_the_ask_to_the_placed_mode`.
- The `fly_through` branch landed with the pin's digest unchanged: `the_step_is_pinned_across_builds` still asserts 16_766_201_874_696_182_323 and passes (the eight old trajectories keep their bits, the pinned habitus now carrying a fly-through part). That commit's CI run: 49614573463 (workflow_dispatch on the branch tip at 45f98230).
- The pin's `through` trajectory (a walker granted `fly_through` rises off the floor, goes into a 4 m wall, asks to walk inside it and hangs 20 ticks, goes on out of its far side, is stepped as a walker once its box is clear, falls and lands, 118 steps) was added with its assertions in `the_pinned_trajectories_do_what_each_is_pinned_for`; the assertion on the digest then failed at 16_443_792_563_414_206_025 and, with the trajectory's wait lengthened to hang for more than one tick, at 16_469_184_729_799_631_979, which is the new digest, reviewed against the trajectory's printed steps (mode, z, y and velocity per tick: hangs at z = 9.6 m inside the wall, walks from z = 10.78 m, lands at y = 4.001 m).

- Content, the teleport test and the replay (tests first):
  - capi/src/remotes/tests.rs, a flight through blocks at its speed: failed with `a flight through blocks is no teleport` (left 0.0, right 0.42492676: the lag was ended) before `hear_step` took `highest_speed`.
  - core/src/predict.rs `a_fly_through_replay_gives_up_where_the_client_holds_no_chunk`: failed with `Some(Predicted(...chunk: [0, 0, 1]...))`, right `Some(Authority(Missing))`, before `advance` checked `holds_box`.
  - the habitus tests (`a_fly_through_part_past_the_held_reach_is_refused`, the extended `the_highest_speed_...`), core/src/content/client.rs (`fly_through` mechanism, the base's Noclip tool) and the admission table were written before their code (the build did not compile without it); the full nextest of core, capi and server passes: 1030 tests.
- The scenario phase `fly_through_the_wall_and_leave_inside_it` (walk.rs, after `fly_under_a_ceiling_and_land`) was written against code that already held the mode; it passes and prints `noclip phase: 82 ticks` (bound 100), never past `wall_z + 6`; no `servers.txt` change. The window UI scenario presses `key:N` twice after the F presses, expects the log lines `devtools: noclip asks for mode fly_through`, `movement: mode fly_through`, then walk, and requires the shots `playing-7-N`, `playing-8-N`, `playing-9-devtools`. README's controls paragraph names Noclip, N and the clear-box wait.
- Runs at the tip c6bc3dd8: `mise run check` 22 s of 60 s; `mise run analysis` 12 s of 60 s; `mise run test` 97 s of 151 s on the build host (unmeasured), 1573 unit checks, 628 ui checks, window ui and play pass.
- One counted `mise run suite-measure` of c6bc3dd8 on the measuring host: the suite took 116 s of its 151 s budget (main's ab40838a took 119 s in the same way), the lock held exclusively, other processes 2.5 % of the CPU before the run (limit 7 %), governor powersave. Steps: rust tests 66 s, doc tests 1 s, client linux 7 s, unit linux 1 s, ui linux 1 s, window without assets 6 s, window ui 5 s, window play 4 s, client asan 8 s, unit asan 3 s, ui asan 2 s.
- CI run 49635032849 at c6bc3dd8: linux 15m13s, windows 3m42s, windows-run 6 s, all pass. The first commit's run 49614573463 failed only the linux `rust format` step (an unformatted test; fixed in the later commits); windows and windows-run passed there, which holds the unchanged digest on the Windows build.
- Code review 1 (merge, no Must): its two nits applied (the walk phase's assert messages; `jump_clears_step` builds its collider with `Collider::of`). Rebased onto main at 12c924c7 (devtools-playtest) with no conflicts; the review's watch list, point by point:
  - README: Flight sentence, then Noclip's, then the grant sentence, then the playtest set's, as the diff against main shows.
  - window_ui.rs: the playtest rename merged beside the trusted phase unchanged (`TRUSTED_CLICKS` with `key:N`, the mode lines, the shots `playing-5-F` to `playing-9-devtools`); the forget phase's `movement: mode fly` prefix check also covers `fly_through`, and `FORGET_CLICKS` presses only F.
  - the denied-panel shot (`forget/playing-8-F.png`) was looked at: the panel lists `[F] Flight` and `[N] Noclip`, each with "This server does not grant it to you."; the trusted `playing-7-N.png` lists both tools, drawn before the server's word of the mode reaches the toggle (the log lines carry the on and off).
  - `the_playtest_set_is_the_base_with_its_devtools_off` and the wire pin pass on the rebased tip (the pin is still 2_046_374_303_580_857_954); the full capi tests pass (137).
  - the C API header is generated: nothing to merge by hand.
- Rebased tip: `mise run check` 14 s of 60 s, `analysis` 10 s of 60 s, `mise run test` 100 s of 151 s (build host), window ui step passing.
- Squash-merged on main after code review 1 (merge, no Must; nits and the rebase onto playtest in 342e3848). Merged result (with play-crowd-zero): check and analysis pass, suite 95 s of 151. Branch CI 49640907518 green; counted suite-measure 116 s vs main's 119 s.
- Finalize verify, at main 843cd0b7: criteria 1 to 8 hold on the evidence above (every named test is in the merged code: movement.rs's four and the pin's digest 16_469_184_729_799_631_979, pilot.rs, habitus.rs, predict.rs, walk.rs's phase; README names Noclip). The last criterion is the owner's, after the merge, and stays open as a reviewed default (stay in noclip until the box is clear; speeds 20/12/60; key N), carried to slice/devtools; it does not hold the close.

## Harvest
- [x] decision: a mode left inside blocks waits for a clear box: the rule is the core's (`movement`), the ask the pilot's to hold and its restart's to reset, the snapshot tells the mode stepped in (DESIGN.md) → D-U27KAWA2SGFCIHHV
- [x] decision: flying through blocks is a habitus part of its own, not a property of flight, so a kind that flies does not pass through walls by default → amended D-TCYKJKATCXJSE3NR (structural)
- [x] backlog: a character that comes back inside blocks (left in noclip, or built over while away) re-enters walking held fast; recommended: stand it on its column at the join with `movement::stand`, whatever the grant (entering it in fly_through would break D-O6BDOCIVQ4Z5N5CU's one known mode at every join); the owner's call → B-W362CNPYXLJNOCTV (needs: owner); D-O6BDOCIVQ4Z5N5CU's consequences repointed
- [x] backlog: `MorkFlight::validate` takes the part's name, against D-P47MGYQK4IQPVQZO's `validate(&self)` → B-VKPMZH3YWCLRP3RH
- [x] perf (→ the closing commit; the crowd margin also to the slice's perf item): the fly-through step does no box test, cheaper than walking; the leaving test reads the box's voxels only while an ask waits; the replay's resident-chunk check after every step; `highest_speed` doubling for base players widens the client's crowd margin for predicted builds (read in the crowd run); the pin's trajectory, one scenario phase and the window UI's N press are the suite's growth, read in the linux job's test times and one counted suite-measure

## Log
- 2026-12-15 initialized
- 2026-12-15 purpose, scope, criteria and design written
- 2026-12-15 design review 1 (revise, then code) applied: the test pack's slower part, the ask in the pilot reset by restart, the pin in two steps, a bounded scenario phase, a mode-independent replay check, suite-measure, and the owner items' defaults
- 2026-12-15 phase initialize → execute
- 2026-12-15 squash-merged on main, 843cd0b7
- 2026-12-15 phase execute → finalize
- 2026-12-15 harvest: D-U27KAWA2SGFCIHHV, D-TCYKJKATCXJSE3NR amended, B-W362CNPYXLJNOCTV, B-VKPMZH3YWCLRP3RH; D-O6BDOCIVQ4Z5N5CU, D-WVI7RZ4E2DOVIKAN, D-LXITY4FRZ3FZWPD2 and B-SSH5KSN6OQL55IUE repointed
