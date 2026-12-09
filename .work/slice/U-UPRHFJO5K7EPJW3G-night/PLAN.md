# Plan

Each task is a child unit on its own branch (`task/<name>`), validated on GitHub Actions, and leaves main a game two
players can play. Tasks 1 to 3 are the tracer (CLAUDE.local.md's Drive): narrow in scope, final in quality; once 3
merges the tracer goes on the demo server, the client manual is updated, a note on what it taught goes beside the
milestone and a direction review runs. Tasks 4 to 7 deepen the slice to its criteria. DESIGN.md's parts say what and
why; this says what each task changes, how it is shown, and its perf line (D-N7G7P7MV55V2NHX2).

Order: 1, 2, 3, one after another (2 needs 1's content set for night shots; 3 needs 2's `in_hand`); then 4, 5, 6, 7.
5 (the GPU check) comes before 6 (the cone) so the cone is built against the check. 6 waits on `cone-shadows`; 1
ships the recommended defaults of `day-length` and `unlit-black`, which are content and a one-line curve, and changes
them if the owner answers otherwise.

## Steps

- [ ] The owner answers DESIGN.md's calls day-length, cone-shadows and unlit-black on one sheet; a review of DESIGN.md
- [ ] 1. day (tracer)
- [ ] 2. kit (tracer)
- [ ] 3. glow (tracer); then the demo, the client manual, the note and the direction review
- [ ] 4. hand
- [ ] 5. check
- [ ] 6. beam (after cone-shadows)
- [ ] 7. night-budget
- [ ] Slice close: evidence per criterion, the perf lines, the records harvested

## Children

### 1. day: night falls on the server's clock (DESIGN part 1)
Changes:
- New `core/src/content/time.rs#TimeContent` (`Identified`, not `Structural`), a field of `SharedContent` and its
  payload; `time.json` composed from `mork.deadvox` (`game_time_factor`) and a new content pack `mork.day-cycle`
  (`start_hour`, `phases`), its id in `content/packs.libsonnet`. Validation: hours in 0..24, levels to `MAX_LIGHT`,
  colours of full value, at least two phases, distinct hours, a factor of at least 1 and within the mechanism's bound.
- New `core/src/world/day.rs`: game time from the tick in integers, `Sky` with the sim's level and the picture's.
- `core/src/protocol.rs`: `Welcome::game_time_at_start_ms`; the golden pin re-pinned.
- `server/src/sim.rs`: the sim's game time at start, from `start_hour`, into the welcome.
- `core/src/content/view.rs`, `content/local/view.libsonnet`: `sky.colour` and `sky.level` go; the sun's direction
  moves into `actor_light`.
- `capi`: `MorkView::sky` (`MorkSky`), computed each pump with the input lead; `MorkViewSettings` loses
  `sky_colour` and `sky_level`.
- `client/src/terrain.c`, `actors_render.c`, `world_target.c`, `window_main.c`: sky, fog and backdrop from
  `view->sky` each frame; sky light in `light_colour`; actors scaled by the sky's level; level 0 black.
- A content set `content/sets/night.jsonnet` starting at midnight, and one with a short day for the scenario test.
Holds: by day the picture is today's (white light, level 15, the same curve above 0); unlit voxels draw black.
Shown by: the day tests (DESIGN Tests, core); `night.rs`'s `the_clients_sky_is_the_servers_at_every_tick` and
`night_falls_on_the_servers_clock`; the CPU never-darker test with the sky at night; content refusals; shots of the
standing viewpoints by day (unchanged but the cave, now black) and by night (open sky, cave); CI green on both jobs.
Perf: one uniform block a frame more per pass and a pump's sky arithmetic, a few integer operations; shown by the
standing frame run on the reference machine before and after (frame thread CPU and GPU per frame), expected flat.

### 2. kit: a spawn kit from content, the glowstick in hand, seen by every client (DESIGN part 2)
Changes:
- New `core/src/content/items.rs#ItemsContent` (`Structural` for names and `kit_slots`, tunable for lights), a field
  of `SharedContent`; `items.json` from new content packs `mork.chemical-lights` (the glowstick) and, from task 6,
  `mork.light-sources`; the spawn kit in `mork.deadvox`'s composition. `MORK_MAX_ITEM_KINDS`, `MAX_KIT_SLOTS`.
- `server/src/characters.rs`: `Kit` as a row of a kit table in the server's block (`characters × kit_slots`), the
  slot in hand; a new character takes the spawn kit; a character taken up again keeps both. `server/src/block.rs`
  counts the table.
- `server/src/actors.rs`: `Actor::in_hand`, set as the character's actor enters the world.
- `core/src/protocol.rs`: `ActorWire::in_hand`; the golden pin re-pinned.
- `capi`: each actor row carries `in_hand`; `MorkPlayer` says the item in its hand.
Holds: kits are plain data in the server's block; no allocation in steady ticks.
Shown by: content tests (refusals; names and `kit_slots` move the structural identity, light values only the full
digest); `characters.rs` unit tests for the kit table; `night.rs`'s spawn-kit and reconnect tests and the wire half
of `every_client_sees_the_glowstick_in_hand`; `allocation.rs` with the kit table; CI green on both jobs.
Perf: the server block's bytes before and after (`characters × kit_slots` bytes and a byte an actor); the actors
datagram a byte an actor larger, its rate unchanged: the steady send rate from the standing run on the reference
machine.

### 3. glow: the glowstick lights the dark around its carrier (DESIGN part 3)
Changes:
- `core/src/world/light.rs`: the flood generic over its box; `CarriedGrid` for a point light from its carrier's eye
  voxel; `perceived` over the sky's level, the voxel's block light and carried lights.
- The core: a carried light per actor row whose item in hand has a light; grids in the session block (one per drawn
  actor row, `CARRIED_GRID_SIDE`³ bytes), filled by worker jobs when the eye voxel or a chunk under the grid changes;
  the session footprint counts them.
- `capi`: `mork_core_carried_lights`, `mork_core_carried_lights_taken`, `MorkCarriedLights`.
- `client/src/terrain.c`, `actors_render.c`: the grids mirrored in a storage buffer, changed grids copied; the
  fragment stages sample each light's grid (the brighter of the front voxel and the blend) and combine sources
  channel by channel; `ActorLightContent`'s doc rewritten.
- `scripts/`: a night shot run with a watched player carrying the glowstick (`frames_watched`).
- The demo: the base set starts at dusk; `client-manual.md` on the shelf says night falls and the glowstick is in
  hand from spawn.
Holds: by day, a glowstick adds light only where it is brighter than the sky, channel by channel.
Shown by: the flood equivalence test (a grid against a block of the same level) and the wall test; the CPU
never-darker test over faces a carried light reaches; `every_client_sees_the_glowstick_in_hand` in full (the second
client's view lists the light and its grid is lit around the carrier); the C API test reading the view; the
allocation tests (session footprint with grids; no heap across steady pumps while carriers move); shots by night with
and without the glowstick; CI green on both jobs.
Perf: the grid job's CPU on a worker (`MorkTiming`, a new timing) and the jobs per second while a carrier walks;
the session block's bytes; the GPU per frame and the frame thread CPU in the night shot run with one and with two
carriers on the reference machine, against the standing run. A light loop that shows is binned by tile (backlog if
it fits the budget).

### 4. hand: choosing what is in hand (DESIGN part 4)
Changes:
- `core/src/protocol.rs`: `Input::hand`; the server applies it at the tick boundary and refuses an empty or absent
  slot (`refused_seq`); the actor's `in_hand` follows.
- `capi`: the input call takes the slot; `client.json` controls bind a key to each slot; the client's input sends it.
- The spawn kit gains a second slot's item only with task 6; until then a test content set holds two glowsticks of
  different levels.
Shown by: `night.rs`'s `a_hand_of_an_empty_slot_is_refused` and a hand change seen by the other client; CI green.
Perf: none beyond a byte an input; the input datagram's size, stated.

### 5. check: the never-darker check on the GPU (DESIGN part 5; B-3KNEWSGNVUHM32VD)
Changes:
- `client/src/terrain.c`: in a check run, a second target of the drawn level and the camera-relative point;
  read back after the pass.
- `capi`: `mork_core_check_light(core, samples, count, out MorkLightCheck *)`; the core lights each chunk's
  neighbourhood once and judges each point against `perceived`, skipping edge points, with a named tolerance.
- The shot suite runs the check over every viewpoint, by day, by night, with and without the glowstick; a darker
  pixel fails the run with its voxel.
- D-DN5S2O3ILYK6OQWP's consequence ("until a GPU check returns") is the lead's to update; B-3KNEWSGNVUHM32VD closes.
Shown by: the check passing on every shot in CI's GPU job; a test that a shader made darker on purpose fails it;
the counts (samples, lit, skipped, worst) in each shot's log.
Perf: the check runs only in check runs; the standing frame run unchanged. Its own time per shot is stated.

### 6. beam: the flashlight (DESIGN part 4; after cone-shadows)
Changes:
- `core/src/world/light.rs`: the cone light, a point query with a voxel walk in the eye's chunk frame, in
  `perceived`.
- `items.json`: the flashlight in `mork.light-sources`; the spawn kit's second slot.
- `capi`: cone lights in `MorkCarriedLights` (origin, direction, half angle, range).
- `client/src/terrain.c`, `actors_render.c`: the cone with an outward soft edge; the shadow pass culled to the cone's
  range, per the answer to `cone-shadows` (a shadowed-cone count and the map's size in `client.json`); actors lit by
  the cone.
- D-ZS43UVPNS5JBWJAV's amendment, if the answer asks for it, is the lead's.
Shown by: the cone tests; `the_flashlight_in_hand_is_seen_by_every_client`; the GPU check over night shots with the
flashlight, own and watched; CI green on both jobs.
Perf: the shadow pass's GPU time per cone and the pages it draws, on the reference machine from the night viewpoints;
the cone's sim query in `bench` (the spike's "sim perceived light with one flashlight" bench, for slice 12).

### 7. night-budget: the night scene on the reference machine (DESIGN part 5)
Changes:
- `scripts/night.sh` on `frames_run`, with the night content set, a watched player carrying the glowstick and the own
  flashlight on, synced; its viewpoints in the night set's `view.json`.
- The frame scenario's night share stated against D-CBCY4M2MH23FPM7A (terrain and its shadows 7 ms, actors 4 ms).
Shown by: the run on the reference machine through `mise run deploy`, its report in Evidence; every gap fixed, on
the backlog marked perf, or accepted by a decision.
Perf: this task is the slice's measurement; its numbers are the slice's perf line.

## Verification

- Criterion 1 (server time drives day and night from content): task 1's day tests and `night.rs`'s first two tests.
- Criterion 2 (black, moonlit, never darker): task 1's night shots and the CPU test; task 5's GPU check over them.
- Criterion 3 (the spawn kit and the glowstick, seen by every client): tasks 2 and 3's scenario tests and shots.
- Criterion 4 (the shadow-casting flashlight): task 6's tests and shots.
- Criterion 5 (shots pass the check, scenario tests, the night budget): task 5 over the night shots; `night.rs`;
  task 7's run.
- Criterion 6 (the tracer first): tasks 1 to 3 merged and on the demo server before task 4 starts, with the owner's
  play noted in Log.
- Perf: each child's line above, gathered at slice close.
