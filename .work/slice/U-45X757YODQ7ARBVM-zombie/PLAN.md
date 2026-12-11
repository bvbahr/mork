# Plan

Each task is handed off alone. Each step inside a task is one coherent commit with its tests, done in order. DESIGN.md holds the why. Tests follow D-XZPKTZAKR3B25SHE: module tests first, then a module in the shared scenario binary (`server/tests/scenarios/`), never a new binary. Every scenario that starts a server is listed in `server/tests/servers.txt` with its reason.

## Steps

- [ ] **1. Tracer: one zombie hunts by sight and light.** End to end and playable. Narrow in scope, full in quality.
  1. **Content.**
     - `KindContent` gains optional `sight {range_m, field_of_view_deg}` and `hunt {give_up_s}`. `ActorsContent` gains `seen_from_level`. All are validated at load as DESIGN lists, with `MAX_SIGHT_METRES` a new core bound.
     - `mork.bestiary` gains `zombie` (model `skelly.bestiary/shambler`, habitus, sight, hunt) with the values in owner question 1.
     - `mork.deadvox` sets `seen_from_level` to 5.
     - The test set gains a `mork.test:hunter` kind with sight, hunt and a set level.
     - Tests: content module tests for each load error, and a test that the test set and deadvox load.
  2. **Line of sight.**
     - Move `cone.rs`'s `Walk` into `core/src/world/sight.rs` behind one public `clear(from, to, opaque)`. `Beam::light_at` calls it.
     - Tests: the beam's tests pass unchanged, and sight's own module tests cover the tie rule and the ends.
     - Wait for task/beam's merge, or agree the move with it.
  3. **Perception in core.** A pure function over:
     - the viewer's eye, yaw and sight;
     - the target's body;
     - an `ActorBox` laid from given chunks and tops;
     - the carriers' point lights and beams;
     - the `SkyLevels`;
     - an opacity function.

     It answers seen or not. `ActorBox` gains a per-voxel light read beside `actor_light`, and a multi-source carried flood (`Flood::flood_blocks`).
     - Tests (core module), one for each way a target is seen or not:
       - lit at exactly the threshold is seen, and one level below is not (D-IKUFEJPLYD5D3JUI's consequence);
       - out of range, and outside the field of view;
       - behind an opaque voxel;
       - in an unheld chunk;
       - lit only by its own carried light, and lit only by another carrier's;
       - lit by a beam;
       - lit voxel hidden while the visible voxel is dark;
       - noon and night sky over open ground.
  4. **Server inputs.**
     - Residency holds the seed tops of its held columns, built on the generation pool with its loads and sized from capacities. Reading them under the sky store's heights gives the tops the client lights from.
     - The sim gives perception its `SkyLevels` from `Day::sky_at` at the tick.
     - `ServerOptions` gains each item's light from shared content, so the sim knows what a wielded item lights.
     - Tests: residency module tests that held tops equal `Generator::column_tops` under the heights, before and after an edit. `heap_bytes` and the block's size test count the tops.
  5. **Mobs table and hunt.**
     - `server/src/mobs.rs`: a fixed table keyed by actor slot, with the hunt brain writing a `MoveInput`.
     - `spawn_state`'s standing is generalised so that a mob stands at its content column.
     - Mobs from `world.mobs` spawn at start, validated against the shared kinds and `capacity.actors`.
     - `run_tick` steps mobs after players, in id order, with the same `step`. A mob outside held chunks stalls, counted as `mobs_stalled`.
     - Perception's light is computed at most once per target per tick.
     - Tests (server module):
       - the brain's choices: nearest seen, tie by id;
       - the walk to the last seen point;
       - give up after `give_up_s`;
       - stop at reach;
       - the stall;
       - the determinism of two runs from the same start.
  6. **Scenario.**
     - New module `server/tests/scenarios/hunt.rs` on the test set.
     - Support gains a way to start a scenario's server at a game time of the test day (`ServerOptions.game_time_at_start_ms`).
     - One server, started at the test night, with a `mork.test:hunter` spawned facing the spawn row. Two players stand at the same distance within its sight: one wields the glowstick, the other empties its hand (kit slot 3).
     - Its actors frames (L-T3JN3IRE76XQBCEZ) show that:
       - the hunter closes on the lit player and stops at reach;
       - it never closes on the dark one;
       - once the lit player empties its hand, it walks to where the player was last seen and stands there after `give_up_s`.
     - List the server in `servers.txt`.
  7. **Zero allocation and the client.**
     - `server/tests/allocation.rs` asserts that ticks with a hunting mob allocate nothing.
     - A `capi` test of `remotes`: a told actor of a mob kind is spawned as a `Figure::Mob` and takes its walk gait while it moves. This holds criterion 2's "posed by the composer on every client" by a test.
  8. **Play.**
     - `content/local/server.libsonnet` spawns one zombie near the spawn row.
     - Deploy to the demo server (`/scratch/agent1/mork-demo`) and announce it to the owner.

  **Done when:**
  - every step's tests pass;
  - `dp check` is clean;
  - the scenario shows a lit player seen and chased and a dark one not;
  - the zombie stands on the demo server for the owner to meet.

  **Measured run:**
  - The shared world scenario (`server/tests/support/world.rs`) gains a hunter among its crowd, and the crowd wields lights in its sight.
  - `mise run deploy U-45X757YODQ7ARBVM scenario-world` on deb19 reports the sim tick's CPU (`ServerStats`) with and without it.
  - The question it answers: does perception for 8 lit players keep the tick within 8 ms, and what share does it take (owner question 7)?
  - A core bench prints one perception's cost.

- [ ] **2. Chase stance on the wire** (needs the D-WVI7RZ4E2DOVIKAN amendment recorded first).
  - A hunting mob's chase bit rides in an idle bit of the last-build kind byte. `ActorWire` carries it, and `put_actor` and `last_build()` keep the byte's other values and refuse a malformed one.
  - The client sets `Motion.chasing` from it, so the composer plays the aggravated stance.
  - **Done when:**
    - protocol module tests show the bit's round trip and that every old value still reads as before;
    - the hunt scenario sees the bit set while chasing and clear after giving up;
    - a `capi` test shows the chase clip chosen.
  - **Measured run:** none (no byte added, MAX_ACTORS unchanged).

- [ ] **3. Wander and climb.**
  - An idle mob wanders (D-T5XZ24HUDQ6WR2KP), drawing from its own seeded stream of the per-system streams (D-276Z5EFVMZJ73CIW).
  - A chasing mob that is blocked jumps when its habitus can clear the step.
  - The wander's values (pace, pause, radius) are each kind's content.
  - **Done when:**
    - server module tests show the wander is the same over two runs and stays within its radius;
    - a blocked mob jumps a one-voxel ledge;
    - the hunt scenario still passes.
  - **Measured run:** the world scenario's tick, as in task 1, with the hunter wandering.

- [ ] **4. Retire the direct mob calls** (B-TMKXP2T44GQ4IJ27).
  - `mork_core_actor_set_motion`, `_start_attack`, `_start_flinch` and `_set_head_yaw` leave the public header.
  - The crowd bench (`client/src/crowd.c`) gets its mobs by the remote path, and `capi/tests/c_api.rs` follows.
  - This is a C API contract change (PILLARS), so the lead decides whether it stays in this slice or becomes its own unit.
  - **Done when:**
    - `client/approved-headers.txt` and the C tests pass without the calls;
    - the crowd bench still runs.
  - **Measured run:** the crowd bench before and after; the frame time must not regress.

- [ ] **5. The owner's verdict.** The owner plays the demo server at night with and without a light.
  - **Done when:** the owner says it hunts (criterion 3). The feel values are retuned in content from their notes.

## Children
None planned. The lead may cut task 1's steps into task units if the coder needs separate branches. Steps 2 and 3 of task 1 (line of sight, perception) are the natural seam.

## Verification
- **Criterion 1** (a lit player seen and chased, a dark one not):
  - task 1's `hunt` scenario module on the test night;
  - its core module tests of the threshold (one level below is not seen) and of each way to be lit or hidden.
- **Criterion 2** (kind and perception from content, posed by the composer on every client):
  - the content module tests of the kind, `sight`, `hunt` and `seen_from_level`, and their load errors;
  - task 1's `capi` remotes test.
- **Criterion 3** (the owner sees it hunt): task 5, the owner's word in the Log.
- **Performance:** task 1's measured world-scenario tick on deb19, recorded in Evidence.
