# Plan

Each task is handed off alone. Each step inside a task is one coherent commit with its tests, done in order. DESIGN.md holds the why.

Tests follow D-XZPKTZAKR3B25SHE: module tests first, then phases of a shared scenario. The one new server, the night test of step 1.6, is listed in `server/tests/servers.txt` with its reason (DESIGN, Where the tests live).

Every measurement is a bare `mise run deploy U-45X757YODQ7ARBVM scenario-world`, run on the reference machine under the standing validity and results-store rules. Its figures go in Evidence.

## Steps

- [ ] **1. Tracer: one zombie hunts by sight and light.** End to end and playable. Narrow in scope, full in quality. Glowstick light only in play.
  1. **Content.**
     - `KindContent` gains optional `sight {range_m, field_of_view_deg}` and `hunt {give_up_s}`. `ActorsContent` gains `seen_from_level`. Server content gains `world.mobs`, a keyed map of namespaced spawn names to `{kind, x, z, heading_deg}`. All are validated at load as DESIGN lists, with `MAX_SIGHT_METRES` a new core bound.
     - `mork.bestiary` gains `zombie` (model `skelly.bestiary/shambler`, habitus, sight, hunt) with owner question 2's values.
     - `mork.deadvox` sets `seen_from_level` from owner question 1.
     - The test set gains `mork.test:hunter`: sight 12 m with a 360° field, so that the scenarios turn on light and distance while the field of view is held by module tests; give up after 2 s; walk 2.0 m/s.
     - Tests (content module tests):
       - each load error, including a spawn of an unknown kind or one without `hunt`, and capacity exceeded;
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

     It answers seen, unseen or unavailable, and fills the body's lit-voxel bits.
     - `ActorBox` gains a per-voxel light read beside `actor_light`, and a carried flood of several sources (`Flood::flood_blocks`).
     - Tests (core module), one for each way a target is seen, unseen or unavailable:
       - lit at exactly the threshold is seen, and one level below is not (D-IKUFEJPLYD5D3JUI's consequence);
       - out of range, and outside the field of view;
       - behind an opaque voxel;
       - a walk into an unheld chunk;
       - a box chunk unheld inside the world (unavailable), and a box reaching above the world's top (laid from tops, lit);
       - lit only by its own carried light, and lit only by another carrier's;
       - lit by a beam;
       - lit voxel hidden while the visible voxel is dark;
       - noon and night sky over open ground.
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
     - `Sim::spawn_mob` stands a mob from a generalised `spawn_state`. It is called:
       - for `world.mobs` at start, in sorted-key order;
       - from the desk (`Server::spawn_mob`, `Server::despawn`).
     - `run_tick` steps mobs after players, in id order, with the same `step`. A mob outside held chunks stalls (`mobs_stalled`). Each perception light computed is counted (`perception_lights`), and each unavailable target too (`perception_unavailable`).
     - Tests (server module tests of the brain and table):
       - the nearest seen target, ties by id, and a nearer one taking over;
       - a target lost: walk to the last seen point, stand, forget after `give_up_s`;
       - the target despawned, and the target back as a new incarnation (dropped either way);
       - a target reacquired after it was lost, before and after giving up;
       - stop at reach;
       - the stall;
       - each target's light computed once per tick however many mobs ask;
       - two runs from the same start step alike.
  6. **The night scenario.** One test in `server/tests/night.rs`, `a_hunter_sees_the_lit_and_not_the_dark`, with one server on the test-nightfall set and two players, A and B.
     - The hunter is placed and removed by the desk.
     - Positions are chosen so that B, when dark, is more than `CARRIED_REACH` plus a body from A's light.
     - Each phase checks the hunter's positions from a player's actors frames (L-T3JN3IRE76XQBCEZ), and checks lit levels from the client's actor light (`MorkActorLight`), the same code the sim lights with.
     - Phases:
       1. **noon:** B, empty-handed in the open, is the only player in the hunter's sight. The hunter closes on it within its first second, well before nightfall. This is the control for the night phases. Remove the hunter.
       2. **dark only** (after nightfall): B, empty-handed, is the only player within sight. Its light on every body voxel stays below `seen_from_level`, and the hunter does not move over two seconds.
       3. **dark nearer:** A, holding the glowstick, enters sight farther away than B. The hunter walks to A, never toward B.
       4. **swap:** A empties its hand and B takes up the glowstick. The hunter turns to B.
       5. **lost before contact:** while the hunter is still several metres short of B, B empties its hand and walks away, out of sight in the dark. The hunter walks to where it last saw B, not after B. It stands there, and does not go after B once `give_up_s` has passed.
     - Add the test to `servers.txt`: darkness needs the nightfall set's clock, and no shared scenario runs on that set.
  7. **The shared world's hunt phase and the client.**
     - `support::world` gains a `hunt` phase, run in `world.rs`'s `crowd` and in the measured `scenario::world` after `stand`. At the phase's start, the desk spawns a `mork.test:hunter` at the gathered crowd's centre. Every seated player stands within its sight at noon, lit by the sky. The hunter is removed at the phase's end, so the later phases measure what they did before.
     - The phase checks from the server's stats that `perception_lights` grew by the seated players' count on every tick of its span, so its figures are for all eight players eligible throughout.
     - `server/tests/allocation.rs` asserts that ticks with a hunting mob allocate nothing.
     - A `capi` test of `remotes`: a told actor of a mob kind is spawned as a `Figure::Mob` and takes its walk gait while it moves.
  8. **Play.**
     - `content/local/server.libsonnet` spawns zombies as owner question 4 answers.
     - Deploy to the demo server (`/scratch/agent1/mork-demo`) and announce it to the owner.

  **Done when:**
  - every step's tests pass;
  - `dp check` is clean;
  - the night scenario's five phases pass;
  - the measured run is in Evidence;
  - the zombie stands on the demo server for the owner to meet.

  **Measured run:**
  - `mise run deploy U-45X757YODQ7ARBVM scenario-world`, bare, on the reference machine.
  - It answers whether the tick holds the standing 8 ms budget with perception lighting eight eligible players on every tick. The hunt phase's tick p99 is set beside the `stand` phase's, the same crowd without the hunter.
  - Over budget, the next steps are DESIGN's in order: cache the box flood, then stagger.

- [ ] **2. Chase stance on the wire** (needs the D-WVI7RZ4E2DOVIKAN amendment recorded first; owner question 6).
  - A hunting mob's chase bit rides in an idle bit of the last-build kind byte. `ActorWire` carries it, and `put_actor` and `last_build()` keep the byte's other values and refuse a malformed one.
  - The client sets `Motion.chasing` from it.
  - **Done when:**
    - protocol module tests show the bit's round trip and that every old value still reads as before;
    - the night scenario sees the bit set while chasing and clear after giving up;
    - a `capi` test shows the chase clip chosen.
  - **Measured run:** none (no byte added, MAX_ACTORS unchanged).

- [ ] **3. Wander and climb.**
  - An idle mob wanders (D-T5XZ24HUDQ6WR2KP) from its own seeded stream (D-276Z5EFVMZJ73CIW).
  - A chasing mob that is blocked jumps when its habitus can clear the step.
  - The wander's values (pace, pause, radius) are each kind's content.
  - **Done when:**
    - server module tests show the same wander over two runs, within its radius;
    - a blocked mob jumps a one-voxel ledge;
    - the night scenario still passes.
  - **Measured run:** `scenario-world` as in task 1, with the hunter wandering.

- [ ] **4. Retire the direct mob calls** (B-TMKXP2T44GQ4IJ27).
  - `mork_core_actor_set_motion`, `_start_attack`, `_start_flinch` and `_set_head_yaw` leave the public header.
  - The crowd bench (`client/src/crowd.c`) gets its mobs by the remote path, and `capi/tests/c_api.rs` follows.
  - This is a C API contract change, so the lead decides whether it stays in this slice or becomes its own unit.
  - **Done when:**
    - `client/approved-headers.txt` and the C tests pass without the calls;
    - the crowd bench still runs.
  - **Measured run:** the crowd bench's frame time before and after, through the deploy on the reference machine; it must not regress.

- [ ] **5. The owner's verdict.** The owner plays the demo server at night with and without a glowstick.
  - **Done when:** the owner says it hunts (criterion 3). The feel values are retuned in content from their notes.

## Children
None planned. The lead may cut task 1's steps into task units if the coder needs separate branches. Steps 2 and 3 (line of sight, perception) are the natural seam.

## Verification
- **Criterion 1** (a lit player seen and chased, a dark one not):
  - task 1's night scenario phases;
  - the core module tests of the threshold and of each way to be lit, hidden or unavailable.
- **Criterion 2** (kind and perception from content, posed by the composer on every client):
  - the content module tests of the kind, `sight`, `hunt`, `seen_from_level` and `world.mobs`;
  - task 1's `capi` remotes test.
- **Criterion 3** (the owner sees it hunt): task 5, the owner's word in the Log.
- **Performance:** task 1's `scenario-world` on the reference machine, recorded in Evidence.
