# Plan

Each task is handed off alone. Each step inside a task is one coherent commit with its tests, done in order. DESIGN.md holds the why.

Tests follow D-XZPKTZAKR3B25SHE: module tests first, then phases of a shared scenario. No step adds a server (DESIGN, Where the tests live).

Every measurement is a bare `mise run deploy U-45X757YODQ7ARBVM scenario-world`, run on the reference machine under the standing validity and results-store rules. Its figures go in Evidence.

## Steps

**1. Tracer: one zombie hunts by sight and light.**
  - [x] Steps 1–7 shipped. The glowstick is the carried light for the play test.
  - [x] The measured hunt and weighted desk passed (STATE, Evidence).
  - [x] Step 8: the demo is deployed with the owner's one-fixed setup (6ad88598, redeployed at 6aba8deb and ccc26dd1; STATE, Evidence).

  Tracer steps:
  1. **Content.**
     - `KindContent` gains optional `sight {range_m, field_of_view_deg}` and `hunt {give_up_s}`. `ActorsContent` gains `seen_from_level` and `seen_range_at_threshold`. Server content gains `world.mobs`, a keyed map of namespaced spawn names to `{kind, x, z, heading_deg}`. All are validated at load as DESIGN lists, with `MAX_SIGHT_METRES` a new core bound.
     - Core makes, at load, each sighted kind's table of 16 squared ranges, one per light level, from its `range_m`, `seen_from_level` and `seen_range_at_threshold` (DESIGN, Sight range shrinks with worse light).
     - `mork.bestiary` gains `zombie_1` (model `skelly.bestiary/shambler`, habitus walking 3.0 m/s, sight 12 m in a 120° field, hunt giving up after 5 s; owner, 2026-12-11).
     - `mork.deadvox` sets `seen_from_level` 4 and `seen_range_at_threshold` 0.4.
     - The test set gains `mork.test:hunter`: sight 12 m with a 360° field, so that the scenarios turn on light and distance while the field of view is held by module tests; give up after 2 s; walk 2.0 m/s. The test pack sets its own `seen_from_level` 4 and `seen_range_at_threshold` 0.4.
     - Tests (content module tests):
       - each load error, including a spawn of an unknown kind or one without `hunt`, more spawns than the mobs' room, and a `seen_range_at_threshold` of 0 or above 1;
       - the range table: 0 below the threshold, `s × R` at it, `R` at `MAX_LIGHT`, rising with level, and `R` at every lit level when the threshold is `MAX_LIGHT`;
       - spawns read in sorted-key order;
       - the test set and deadvox load.
  2. **Line of sight.**
     - `core/src/world/cone.rs` keeps `Walk` and gains one public query: whether the segment between two points of a frame is clear under an opacity function, walked as `Beam::light_at` walks.
     - `OpacityBox::walk` is untouched.
     - Tests: cone module tests show the query agrees with `Beam::light_at` on its existing cases (lit where clear, 0 where blocked), plus the segment's ends and an axis tie. The beam's tests pass unchanged.
  3. **Perception in core.** A pure function over:
     - the viewer's eye, yaw and sight;
     - the target's body;
     - an `ActorBox` laid from given chunks and tops, with the box's chunk availability as given;
     - the carriers' point lights and beams;
     - the `SkyLevels`;
     - an opacity function that reports unheld chunks.

     - the viewer kind's range table.

     It answers in the order of the tests (DESIGN, The order of the tests): unavailable, out of sight, dark, hidden or seen, and fills the body's per-voxel levels.
     - `ActorBox` gains a per-voxel light read beside `actor_light`, and a carried flood of several sources (`Flood::flood_blocks`).
     - Tests (core module), one for each way a target is seen, unseen or unavailable:
       - lit at exactly the threshold is seen within `s × R`, and one level below is not seen at any distance (D-IKUFEJPLYD5D3JUI's consequence);
       - one voxel's level decides its own range: a voxel lit at level `L` is seen at `range(L)` and not just beyond it;
       - beyond the full range, and outside the field of view (out of sight, no light computed);
       - behind an opaque voxel (hidden, its light computed);
       - a walk into an unheld chunk;
       - a box chunk unheld inside the world (unavailable), and a box reaching above the world's top (laid from tops, lit);
       - lit only by its own carried light, and lit only by another carrier's;
       - lit by a beam;
       - lit voxel hidden while the visible voxel is dark;
       - a target straddling the field's edge, its voxels inside the field dark and its voxels outside lit, within range and in line of sight: not seen, as every test holds on one voxel;
       - noon sky over open ground, seen at the full range;
       - the base night's `SkyLevels` (moon 4, floor 2): a target in the open seen within `s × R` and not beyond; one under an overhang (the floor) and one in a cave (no sky) not seen at any distance;
       - a carrier seen from further with a brighter carried light (the candle's level against the glowstick's).
  4. **Server light inputs.**
     - Residency holds the seed tops of each held column, built by the generation pool as part of that column's load and published `load_ticks` after they are sent. Reads give them under the sky store's heights. The sim gives perception its `SkyLevels` from `Day::sky_at` at the tick. `ServerOptions` gains each item's light from shared content.
     - Tests (residency and sim module tests) of the server's assembled inputs against the core model:
       - held tops equal `Generator::column_tops` under the heights, before and after an edit;
       - tops are absent until `load_ticks` after the send, whatever the thread did;
       - a box whose chunk or column is pending is unavailable and counted;
       - an edit under a target changes its light on the tick it lands;
       - a box at the world's vertical edge is lit as core lights it.
  5. **Mobs table, hunt and spawning.**
     - `server/src/mobs.rs` holds a fixed table keyed by actor slot, and the per-tick light table (DESIGN, Scratch). The perception scratch is made with the block. `heap_bytes` and the block's size test count the mobs table, the light table, the scratch and the tops.
     - `Sim::spawn_mob` stands a mob from a generalised `spawn_state`, within the mobs' room (`capacity.actors` less `capacity.players`). It is called:
       - for `world.mobs` on world creation only, in sorted-key order (restoration instead registers saved survivors without standing-position search or respawning removed mobs, `server/src/block.rs:187–191`);
       - from the desk (`Server::spawn_mob`, `Server::despawn_mob`). These are two new desk `Request`s with typed replies, under the desk's existing queue contract and its `desk_requests_per_tick` cap (DESIGN, The desk's mob requests).
     - `run_tick` steps mobs after players, in id order, with the same `step`. A mob outside held chunks freezes where it stands, counted as a stall (`mobs_stalled`), and is neither despawned nor given residency (owner, 2026-12-11). Perception is counted as DESIGN, What perception counts, says:
       - `hunt_ticks` (every completed tick with a mob in the table) and `perception_lights` (successful evaluations) are published as one `u64`, 32 bits each, wrapping, read by wrapping differences;
       - `perception_unavailable` is a counter apart.
     - The verdict table (`capacity.actors`² entries of tick, both incarnations, verdict and lit count) is made with the block and counted in `heap_bytes` and the size test. Each mob's pass writes the entries of the targets it evaluated.
     - The desk gains the perception read `Server::perception(mob, target)`, each an id with its incarnation. It copies one entry of the verdict table, as of the last completed tick, under the desk's queue and cap (DESIGN, A read of perception).
     - `spawn_state` keeps a tally of its search (places tried, steps, voxels read), for the fixture's module test and the desk phase. A desk spawn searches the whole window, as a seat of spacing 0 does.
     - Tests (server module tests of the brain and table):
       - the nearest seen target, ties by id, and a nearer one taking over;
       - a target lost: walk to the last seen point, stand, forget after `give_up_s`;
       - the target despawned, and the target back as a new incarnation (dropped either way);
       - a target reacquired after it was lost, before and after giving up;
       - stop at reach, and nothing more;
       - the stall;
       - each target's light computed once per tick however many mobs ask;
       - two runs from the same start step alike;
       - the desk's spawn: each typed error (unknown kind, no `hunt`, no room, no place to stand), and that a content spawn and a desk spawn share the room;
       - the desk's removal: refused for a player's actor, a free slot and a stale incarnation, and done for a mob whose id and incarnation match;
       - the perception count:
         - a stalled tick, an unavailable tick and a tick with no target in range each add one to `hunt_ticks` and nothing to the lights;
         - a tick with no mob adds nothing;
         - both fields wrap independently;
         - unavailable attempts are counted apart;
       - the perception read:
         - each verdict (unavailable, out of sight, dark with zero lit voxels, dark with lit voxels too far for their light, hidden, seen), at the tick it names, as the mob perceived it on that tick even after the mob has moved;
         - not evaluated for a pair the last tick did not evaluate;
         - a player as the target is accepted and answered with its verdict;
         - no such mob for an id out of range, a free slot, a player given as the mob, and a stale incarnation after the slot is reused;
         - no such target for an id out of range, a free slot, and a stale incarnation after the slot is reused;
         - the read takes a desk place and counts against the cap;
       - the search fixture: laid into a store, a spawn tries every place of the window, reads every column down to its seed top and finds no place, its steps asserted from the tally; with the room opened at the window's last place only, it stands there;
       - a prearranged batch served in one tick: 8 spawns, then 8 removal and spawn pairs whose handles follow from the first-free-slot and incarnation rules, each reply and the table after asserted.
  6. **The night phases.** These are phases appended to `night.rs`'s `every_client_sees_the_glowstick_wielded`, on its server and with its two players. The watcher becomes B and the carrier A; both start wielding the spawn kit's glowstick.
     - **The set's night.** `content/sets/test-nightfall.content.ts` gains a second night phase at 10:00 at the night's level, so night holds from 14:00 to 10:00 (DESIGN, The night window). `night.rs`'s other tests still pass unchanged.
     - **Setup.**
       - The test renames itself to name both halves, and its `servers.txt` line follows. Its existing light assertions stay, before the hunt phases. Its watcher's session spec is unchanged, as the hunt is judged on the server.
       - The hunt phases begin by setting the lamp's voxel back to air through the desk. The edit's reply, then a perception read taken after it, set the lamp barrier (DESIGN, Barriers).
     - **The window.** The test computes its dark window from `Day::sky_at` and `seen_from_level`: the first and last ticks whose `sim_levels().level` is below the threshold. It waits for the window's first tick by the server's clock. Each phase checks that it ended before the window's last tick.
     - **Placing the hunter.** The desk spawns and removes it. Positions keep every carrier's eye more than `CARRIED_REACH` voxels, by flood distance, from the body of a player meant to be dark, and away from the worldgen's lit buildings. The players in these phases carry only point lights (candle and glowstick), not the test set's flashlight.
     - **What each phase reads.**
       - The hunter's positions come from a player's actors frames (L-T3JN3IRE76XQBCEZ).
       - Lit and dark come from the desk's perception read (`Server::perception(hunter, player)`), the server's assembled inputs:
         - **dark** is evaluated, available, with zero body voxels at or above the threshold;
         - **too far for its light** is evaluated, available and dark, with some body voxels at or above the threshold;
         - **lit** is evaluated, available and seen.
       - The test set's night (level 2) is below the threshold of 4, so in these phases open ground is dark and only a carried light is seen (DESIGN, What the test set's night shows).
       - Every distance a phase places a player at comes from core's range table for `mork.test:hunter` at the candle's and the glowstick's levels, with a margin of the body's extent, not from a figure.
       - A phase starts, and judges, only once the players stand, and only on reads whose tick is later than its barrier: the actors frame's tick that shows a move or a hand, or for the lamp's removal, the tick named by the perception read taken after the edit's reply.
       - "Did not chase" is judged only over ticks on which the read reports the target evaluated and available, and `perception_unavailable` does not grow across the phase.
     - **Phases:**
       1. **dark only:** B, empty-handed, is the only player within the hunter's full range and field, and A is far off. B is shown dark, and the hunter does not move over two seconds.
       2. **too far for a candle:** A, wielding the candle, stands farther than B, beyond the candle's range but within the glowstick's. A is shown too far for its light and B dark, and the hunter does not move over two seconds.
       3. **a brighter light:** A, where it stands, takes up the glowstick. A is shown lit, and the hunter walks to A, never toward B. This is the control that a carried light makes its carrier seen from further away.
       4. **swap:** A empties its hand and B takes up the glowstick. A is shown dark and B lit, and the hunter turns to B. This is also the control that B's place was in the hunter's sight all along.
       5. **lost before contact:** while the hunter is still several metres short of B, B empties its hand and walks away in the dark, out of sight. The hunter walks to where it last saw B, not after B. It stands there, and does not go after B once `give_up_s` has passed.

     The daylight control (seen by sky light alone) is the shared world's noon `hunt` phase (step 7).
  7. **The shared world's hunt phase and the client.**
     - **The hunt phase.** `support::world` gains a `hunt` phase.
       - Before it, every player empties its hand (the test set's kit starts each one wielding a glowstick) and is brought within sight of the hunter's place.
       - The desk then spawns the content's one hunting kind (a kind with sight and hunt; the scenario refuses a content with none or several) eight voxels (4 m) south of the gathered crowd's centre, facing it, and the players stand at noon, lit by the sky alone.
       - The hunter is removed at the phase's end. No phase follows that needs the players' hands in the measured run; the suite's hunt gives them back.
     - **The hunt's crowd is its own.** A sight with a field of view and a range shorter than the crowd's spread sees all eight only from a gathered crowd, and a crowd that has walked (`walk`) cannot be gathered: terrain stops some of it on the way back. So the hunt does not share the walkers' crowd. Eight fresh players join near the spawn, as no measurement, gather on held ground, and run the hunt; every phase before it keeps its crowd and setup.
     - **In the suite's `crowd`.** The walkers leave after `walk`, and the hunt runs last on a fresh crowd of eight.
     - **In the measured `scenario::world`.** The scenario seats seven crowd players until its viewer joins after `desk`; its phases up to `desk` and the viewer's are as they were.
       - After the viewer's phases, the viewer and the walkers leave and eight fresh players join and gather.
       - Two phases follow with empty hands: `stand8` (the baseline, no hunter) and `hunt`, the scenario's last. The fresh joins are reported under no join name.
     - **Checks.**
       - `hunt` asserts eight seated players at its start and end.
       - Between a read after the hunter's spawn and a read before its removal, both from the one atomic word, `hunt_ticks` grew by at least the phase's stated minimum: `TICKS_FOR_A_P99` in the measured run, a stated positive count in the suite.
       - Over the same reads, `perception_lights` grew by exactly eight times `hunt_ticks`.
       - `perception_unavailable`, read before the spawn and after the removal, did not grow.
       - The hunter closed on the nearest player: the daylight control.
     - The tick CPU of `stand8` and `hunt` each comes from `busy_cpu.since`, as the other measured phases do.
     - **The desk phase.** The measured `desk` phase lays the search fixture through the desk, paced as `fill` paces, at a column away from the crowd (DESIGN, The fixture). The running server has no bulk path, so this is some 6,750 edits for a 1.8 m box, at least 9.4 s of setup, which is not counted in the figures. Then it runs rounds of stress shapes, their requests made together as `fill` makes them:
       - as many failing spawns at the fixture as the desk's budget holds at the spawn's weight;
       - those spawns together with the fresh-chunk edits the budget has left;
       - beside the existing budget's worth of fresh-chunk edits.
       - Each round checks every reply (no place, or the edit's), and the search tally of one spawn, so that the searches measured are the fixture's.
       - It reports each shape's CPU per request and a tick of the shape (`desk.cpu_per_failed_spawn`, `desk.spawn_fail.full_tick.cpu`, `desk.spawn_edit_mix.full_tick.cpu`), apart from the existing per-edit figure. These are named stress shapes, not a bound (DESIGN, What is measured).
     - `server/tests/allocation.rs` asserts that ticks with a hunting mob allocate nothing.
     - A `capi` test of `remotes`: a told actor of a mob kind is spawned as a `Figure::Mob` and takes its walk gait while it moves.
  8. **Play.**
     - `content/sets/demo-zombie.content.ts` must spawn one `mork.bestiary:zombie_1` at a fixed point near the spawn row (owner, 2026-12-11).
     - Deploy to the demo server (with the demo data folder the host's config names, AGENTS.md's Drive) and announce it to the owner.

  **Done when:**
  - every step's tests pass;
  - `dp check` is clean;
  - the night phases and the shared world's hunt phase pass;
  - the measured run is in Evidence;
  - the zombie stands on the demo server for the owner to meet.

  **Measured run:**
  - `mise run deploy U-45X757YODQ7ARBVM scenario-world`, bare, on the reference machine.
  - It answers whether the tick holds the standing 8 ms budget with perception lighting eight eligible players on every tick. The hunt phase's tick p99 is set beside `stand8`'s, the same eight players with empty hands and no hunter.
  - It also reports, from the `desk` phase, what the named desk stress shapes cost against the budget. It claims nothing about ticks they do not cover: successful placement at the window's end, state-dependent edits, and the tick's work outside the desk. A shape over budget is reported with its figures; how to cap the desk is then a decision for the lead.
  - Over budget, the next steps are DESIGN's in order: cache the box flood, then stagger.

## Remaining tasks

- [x] **2. Chase stance on the wire** (needs the D-WVI7RZ4E2DOVIKAN amendment recorded first; the owner chose to show it, 2026-12-11).
  - A hunting mob's chase bit rides in an idle bit of the last-build kind byte. `ActorWire` carries it, and `put_actor` and `last_build()` keep the byte's other values and refuse a malformed one.
  - The client sets `Motion.chasing` from it.
  - **Done when:**
    - protocol module tests show the bit's round trip and that every old value still reads as before;
    - the night phases see the bit set while chasing and clear after giving up;
    - a `capi` test shows the chase clip chosen.
  - **Measured run:** none (no byte added, MAX_ACTORS unchanged).

- [x] **3. Wander and climb** (merged at 78aaf23b).
  - An idle mob wanders (D-T5XZ24HUDQ6WR2KP) from its own seeded stream (D-276Z5EFVMZJ73CIW).
  - A chasing mob that is blocked jumps when its habitus can clear the step.
  - The wander's values (pace, pause, radius) are each kind's content.
  - **Done when:**
    - server module tests show the same wander over two runs, within its radius;
    - a blocked mob jumps a one-voxel ledge;
    - the night phases still pass.
  - **Measured run:** `scenario-world` as in task 1 (20261214T001446Z on the reference machine, STATE Evidence). `mork.test:hunter` omits `wander` (`content/packs/mork.test.ts`) so the night, allocation, and noon `hunt` phases stay isolated; the noon `hunt` phase chases eight lit players, covering `WanderState`'s footprint and chasing `jump_clears_step` while closing and leaving idle `WanderState::step_intent` unmeasured there.

- [x] **4. Retire the direct mob calls** (absorbs B-TMKXP2T44GQ4IJ27; task/zombie-mob-calls, U-ALCI4C4HAUBSCBFS, merged at d09d5e41). A client steers no table actor: that contract is the server's.
  - The bench's crowd moved into the core (`capi/src/crowd.rs`, stood by `mork_core_crowd_stand`), since the remote path carries no head yaw, flinch or attack and at most 31 actors (D-SMS3YQGY5HXLLELU).
  - The C API's actor calls (`mork_core_actor_spawn`, `_despawn`, `_set_motion`, `_start_attack`, `_start_flinch`, `_set_head_yaw`) are retired; `capi/tests/c_api.rs` follows.
  - **Done when:**
    - `client/approved-headers.txt` and the C tests pass without the calls;
    - the crowd bench still runs.
  - **Measured run:** crowd 128 and 256 through the deploy on the reference machine, before and after: no regression (the task's Evidence).

- [ ] **5. The owner's verdict.** The owner plays the demo server at night with and without a glowstick.
  - **Done when:** the owner says it hunts (criterion 3). The feel values are retuned in content from their notes.

## Children
Task 1's implementation, measurements and demo hand-off (step 8) are shipped and deployed, task 2 is merged on main (6b71c473), task 3 is merged on main (78aaf23b) with both demo servers moved to it on fresh worlds, and task 4 is merged on main (d09d5e41). The owner's judgement, task 5, is what remains.

## Verification
- **Criterion 1** (a lit player seen and chased, a dark one not):
  - task 1's night phases, with the shared world's noon hunt phase as the daylight control;
  - the core module tests of the threshold, the light-dependent range, and each way to be lit, out of sight, dark, hidden or unavailable.
- **Criterion 2** (kind and perception from content, posed by the composer on every client):
  - the content module tests of the kind, `sight`, `hunt`, `wander`, `seen_from_level` and `world.mobs`;
  - task 1's `capi` remotes test.
- **Criterion 3** (the owner sees it hunt): task 5, the owner's word in the Log.
- **Performance:** task 1's and task 3's (`20261214T001446Z`) `scenario-world` runs on the reference machine, recorded in Evidence.
