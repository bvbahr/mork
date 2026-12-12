# Plan

Each task is a child unit on its own branch (`task/<name>`), validated on GitHub Actions, and leaves main a game two
players can play. Tasks 1 to 3 are the tracer (AGENTS.md's Drive): narrow in scope, final in quality; once 3
merges the tracer goes on the demo server, the client manual is updated, a note on what it taught goes beside the
milestone and a direction review runs. Tasks 4 to 7 deepen the slice to its criteria. DESIGN.md's parts say what and
why; this says what each task changes, how it is shown, and its perf line (D-N7G7P7MV55V2NHX2).

Order: 1, 2, 3, one after another (2 needs 1's content set for night shots; 3 needs 2's `wielded`); then 4, 5, 6, 7.
5 (the GPU check) comes before 6 (the cone) so the cone is built against the check.

Owner gates (DESIGN.md, Calls for the owner), on one sheet: `day-length` and `unlit-black` gate task 1's merge (it
may be built with their recommended values, which are content and one line of the curve, but does not merge on an
unanswered call); `cone-shadows` gates task 6's start, and its amendment of D-ZS43UVPNS5JBWJAV waits on task 6's
measurement; `criteria-wording` gates nothing in code and is the lead's to apply to STATE.md after the answer. The
reference machine's frame, GPU and memory budgets are confirmed on rob1's Radeon (owner, 2026-12-10,
D-CBCY4M2MH23FPM7A): task 7 judges valid measured runs against them.

## Steps

- [ ] A review of the revised DESIGN.md; the owner's sheet: day-length, unlit-black, cone-shadows, criteria-wording
- [x] 1. day (tracer); merges once day-length and unlit-black are answered
- [x] 2. kit (tracer); merged a2437ca4 (CI 48488545529), closed ab7c37a9
- [ ] 3. glow (tracer): implemented and merged, the core half 716e4523 (task/glow U-5DWCWPASYBQVMSTS), the C API
  082de421 (task/glow-draw U-RPLKHXZCGF4SVGVI), the drawing aa98af73 (task/glow-shade U-YDHYHDBS33R24GMJ; seven
  carriers' GPU cost brought inside the budgets by D-U7L7SO3U36QOEKYE). On the demo server at 6737cff7 (10.11.1.21:7777),
  the client manual updated (dert shelf, demo/client-manual.md), the note beside the milestone (tracer-night.md).
  Still to do: the direction review
- [x] 4. hand
- [x] 5. check; merged 82180da1, closed a869314b
- [ ] 6. beam (cone-shadows answered walk-all): task/beam U-5DSCAMANDQYKV3QI
- [ ] 7. night-budget
- [ ] Slice close: evidence per criterion, the perf lines, the records harvested

## Children

### 1. day: night falls on the server's clock (DESIGN part 1)
Changes:
- New `core/src/content/time.rs#TimeContent` (`Identified`, not `Structural`), a field of `SharedContent` and its
  payload, in `PROTOCOL_SOURCES`; `time.json` composed from `mork.deadvox` (`game_time_factor`) and a new content pack
  `mork.day-cycle` (`start_hour`, `phases`), its id in `content/packs.libsonnet`. Validation, each refusal naming
  file, key and value: hours in 0..24, levels to `MAX_LIGHT`, light colours of full value, two to `MAX_DAY_PHASES`
  phases at distinct hours, a factor in 1..=`MAX_GAME_TIME_FACTOR`.
- New `core/src/world/day.rs`: game time as a closed form of the tick number, `GameTime`, `Sky` with the sim's level
  and the thousandths, light colours normalised to full value.
- `core/src/protocol.rs`: `Welcome::game_time_at_start_ms`; the golden pin re-pinned.
- `server/src/sim.rs`: the sim's game time at start, from `start_hour`, into the welcome.
- `core/src/content/view.rs`, `content/local/view.libsonnet`: `sky.colour` and `sky.level` go; the sun's direction
  moves into `actor_light`.
- `capi`: `MorkView::clock_tick`, the newest tick heard on the welcome, a `Tick` or an actors frame, and
  `MorkView::sky` (`MorkSky`), its sky, computed each pump; `walk.c` stamps inputs from `clock_tick`; `MorkViewSettings` loses
  `sky_colour` and `sky_level`.
- `client/src/terrain.c`, `actors_render.c`, `world_target.c`, `window_main.c`: sky, fog and backdrop from
  `view->sky` each frame; sky light in `light_colour`; level 0 black. Actors are drawn at the sky's level through the
  same curve and in `light_colour`, their shares as shading: under open sky that is the sim's light, and in a cave
  it is today's behaviour (lit as outdoors, brighter than the sim, never darker), which task 3 replaces with actor
  lights.
- A content set `content/sets/night.jsonnet` starting at midnight, and one with a short day for the scenario test;
  the base set starts at 19:00.
Holds: by day the picture is today's (white light, level 15, the same curve above 0); unlit voxels draw black.
Shown by: the day tests (DESIGN Tests, core: the closed form, skipped periods, bounds, midnight, mixed-channel
normalisation, the golden table); the client's sky with `Tick`s lost alone, actors frames lost alone, both lost,
and out of order; `night.rs`'s
`the_clients_sky_is_the_servers_at_every_tick` (with `Tick`s alone dropped) and `night_falls_on_the_servers_clock`; the CPU never-darker test with
the sky at night; content refusals with their detail and identity effects; shots of the standing viewpoints by day
(unchanged but the cave, now black) and by night (open sky, cave); CI green on both jobs.
Perf: one uniform block a frame more per pass and a pump's sky arithmetic, a few integer operations; shown by the
standing frame run on the reference machine before and after (frame thread CPU and GPU per frame), expected flat.

### 2. kit: a spawn kit from content, the glowstick wielded, seen by every client (DESIGN part 2)
Changes:
- New `core/src/content/items.rs#ItemsContent` (`Structural` for names and `kit_slots`, tunable for lights and the
  spawn kit), a field of `SharedContent`, in `PROTOCOL_SOURCES`; `items.json` from new content packs
  `mork.chemical-lights` (the glowstick) and, from task 6, `mork.light-sources`; the spawn kit in `mork.deadvox`'s
  composition. `MORK_MAX_ITEM_KINDS`, `MAX_KIT_SLOTS`; a light is a point only (the cone is task 6's, B-7HLZBAHHXMOUANL6).
- `server/src/characters.rs`: `Kit` as a row of a kit table in the server's block (`characters × kit_slots`), the
  wielded slot beside it; a new or replaced character's row is the spawn kit, its first wielded slot; a character
  taken up again keeps both. `server/src/block.rs` counts the table.
- `server/src/actors.rs`: `Actor::wielded`, set as the character's actor enters the world.
- `core/src/protocol.rs`: `ActorWire::wielded` (`ACTOR_BYTES` 36, `MAX_ACTORS` 31, after slice/avatar's last build); the golden pin re-pinned.
- `capi`: each actor row carries `wielded`; `MorkPlayer` says the item in its hand.
Holds: kits are plain data in the server's block; no allocation in steady ticks. Terrain keeps its 7 ms GPU share on rob1 (D-CBCY4M2MH23FPM7A, confirmed): after task 1 it sits at 6.59 to 6.66 ms
  p99, so the lights' cost to terrain is measured before merge, interleaved with main as task 1's was.
Shown by: content tests (refusals with their detail; names and `kit_slots` move the structural identity, light
values and the spawn kit only the full digest; round trips); `characters.rs` unit tests for the kit table, a
replacement included; `night.rs`'s spawn-kit, reconnect and replacement tests and the wire half of
`every_client_sees_the_glowstick_wielded`; `allocation.rs` with the kit table; CI green on both jobs.
Perf: the server block's bytes before and after (`characters × (kit_slots + 1)` bytes and a byte an actor); the
actors datagram a byte an actor larger, its rate unchanged: the steady send rate from the standing run on the
reference machine.

### 3. glow: the glowstick lights the dark around its carrier, and actors are lit where they stand (DESIGN part 3)
Changes:
- `core/src/world/light.rs`: the flood generic over its box; a point light's grid from its carrier's eye voxel, with
  its pooled copies for the coarse steps; an actor light over a body's voxels; `perceived` over the sky's level, the
  voxel's block light and carried lights.
- The core: `MAX_ACTORS` light slots in the session block, following the actors frame; their jobs on the workers
  (fixed inputs, pinned slots, one out a slot, whole publication, orphans dropped, withdrawal, cancellation at
  release); actor lights for the actors drawn; the session footprint counts them.
- `capi`: `mork_core_light_slots`, `mork_core_light_slots_taken`, `MorkLightSlots`; each actor row's actor light.
- `client/src/terrain.c`, `actors_render.c`: the slots mirrored in a storage buffer through a staging buffer,
  changed slots copied; the fragment stages sample each slot's grid (the brighter of the front voxel and the blend; a
  coarse face its pooled cell) and combine sources channel by channel; actors drawn by their actor light and the
  grids, their shares as shading; `ActorLightContent`'s doc rewritten.
- `scripts/`: a night shot run with a watched player carrying the glowstick (`frames_seats`).
- The demo: `client-manual.md` on the shelf says night falls about 11 minutes after the server starts and the
  glowstick is wielded from spawn.
Holds: by day, a glowstick adds light only where it is brighter than the sky, channel by channel; actors in a cave are
as dark as the cave.
Shown by: the flood equivalence test (a grid against a block of the same level), the wall test, the pooled copies'
test and the actor light's; the slot tests (out-of-order and late completion, a carrier moving, a wall placed, an
actor replaced or gone, a session released, `remote_actors` full with a seventeenth carrier, a carrier outside the
frustum); the CPU never-darker test over fine and coarse faces a carried light reaches and over actors' bodies;
`every_client_sees_the_glowstick_wielded` in full; the C API test reading the slots, their bounds and the
acknowledgement; the allocation tests (session footprint with slots; no heap across steady pumps while carriers move,
nor across a load, a release and the workers' completions); shots by night with and without the glowstick, an actor
in the cave among them; CI green on both jobs.
Perf: on the reference machine, against the standing run: the grid and actor-light jobs' CPU on a worker
(`MorkTiming`, new timings) and the jobs per second while two carriers walk as the held volume streams (the mesh jobs
contending); publication latency in pumps, p50 and p99; the bytes uploaded a frame for the slots; the session block's
and the GPU's bytes for the slots; the GPU per frame and the frame thread CPU in the night shot run with one and with
two carriers, and in a shot of a test set with `MAX_ACTORS` carriers (the most the slots hold) for the light loop. The
light loop's cost with a crowd in view was met by merging overlapping lights on the CPU, not by GPU tile binning
(D-DM4OXZNMGQ7R2LQA), then by drawing actors first and terrain nearest first (D-U7L7SO3U36QOEKYE).

### 4. hand: choosing what is wielded (DESIGN part 4)
Changes:
- `core/src/protocol.rs`: `Input::hand`; the server applies it at the tick boundary; an empty slot empties the hand;
  a slot past `kit_slots` ends the session as a malformed input, its field, value and bound in the server's log; the
  actor's `wielded` follows.
- `capi`: `mork_core_send_input` takes the slot, `MorkResult_BadArgument` past `kit_slots`; `client.json` controls
  bind a key to each slot; the client's input sends it.
- The spawn kit gains a second slot's item only with task 6; until then a test content set holds two glowsticks of
  different levels.
Shown by: `night.rs`'s `a_hand_of_an_empty_slot_empties_the_hand`,
`a_hand_past_the_kit_ends_the_session_with_the_detail_in_the_log`, a hand change seen by the other client, and the
reconnect test extended to keep a changed hand; CI green.
Perf: none beyond a byte an input; the encoded input message's size, stated.

### 5. check: the never-darker check on the GPU (DESIGN part 5; D-YFHP4XFISQ2KNXGW)
Changes:
- `client/src/terrain.c`, `actors_render.c`: in a check run, a second target of the lit colour's brightest channel
  before shading and the camera-relative point, for terrain and actors; read back after the pass.
- The core: the settle epoch and `settled` in the view; the check's storage in the process block when started for
  checks.
- `capi`: `mork_core_check_light(core, frame, samples, count, out)` with its argument contract; the core judges a
  settled frame only, by an oracle computed afresh from the replica (neighbourhoods and grids flooded again, beams
  walked), each point against the curve of `perceived`, skipping edge points, with a named tolerance.
- The shot suite runs the check over every viewpoint, by day, by night, with and without the glowstick; a darker
  pixel fails the run with its voxel; a shot that does not settle within `camera.check_settle_frames` fails as such.
- D-DN5S2O3ILYK6OQWP's consequence ("until a GPU check returns") is the lead's to update; B-3KNEWSGNVUHM32VD closes (dropped at review 37).
Shown by: the check passing on every sky and glow shot in CI's scenarios, drawn in software, and on the reference machine's GPU; a test that a shader made darker on purpose fails it, one
for terrain and one for actors; an edit and a carrier's move between drawing and readback giving `unsettled`; the counts (samples, lit, skipped, worst) in each shot's log.
Perf: the check runs only in check runs; the standing frame run unchanged. Its own time per shot is stated.

### 6. beam: the flashlight (DESIGN part 4; once cone-shadows is answered)
Changes:
- First, a measurement: the per-pixel walk of a beam's box (and, for the second and third answers, the shadow pass
  limited to the beam's reach) on the reference machine from the night viewpoints, its GPU time per beam. If the
  answered option misses rob1's share, the call returns to the owner with the numbers before the rest is built.
- `core/src/world/light.rs`: the cone light, a point query with a voxel walk in the eye's chunk frame, in
  `perceived`; the beam's pose in the slot's header from each actors frame; its opacity box, built by cone jobs from
  frozen inputs (343 chunks, 49 columns, `MAX_CONE_JOBS_OUT` out) and published with its eye; the chunk slots'
  reserve.
- `core/src/content/items.rs#LightShape`: `Cone` (`half_angle_degrees`, `range_m` up to `MAX_CONE_RANGE_M`) and its
  refusals (B-7HLZBAHHXMOUANL6).
- `items.json`: the flashlight in `mork.light-sources`; the spawn kit's second slot.
- `capi`: cone lights in `MorkLightSlots` (eye, direction, half angle, range, the box).
- `client/src/terrain.c`, `actors_render.c`: the beam with an outward soft edge, occluded per the answer to
  `cone-shadows`; actors lit by it.
- D-ZS43UVPNS5JBWJAV's amendment, as answered and measured, is the lead's.
Shown by: the cone tests (the walk in the box equal to the sim's; turning in place, moving within a voxel, crossing
voxels and chunks, late completion); the cone job's input tests (missing chunks and columns, contention with
streaming); `the_flashlight_wielded_is_seen_by_every_client`;
the GPU check over night shots with the flashlight, own and watched, on near and coarse terrain; CI green on both
jobs.
Perf: the occlusion's GPU time per beam and, for shadow maps, the pages each pass draws, with the own beam and with
the most beams a test set carries (past the shadow count for the second and third answers); the beams' boxes' bytes
and their upload a frame; the cone's sim query in `bench`: `cone_query::bench` (`server/tests/world.rs`), one flashlight
over a fixed set of points through the base set's terrain, a point through the box and through the world's voxels, and
the box's build, run on the reference machine through `world` (`--ignored --exact cone_query::bench`), the way
`mesh_job::bench` is. The build host's run is a trial, not the figure.

### 7. night-budget: the night scene on the reference machine (DESIGN part 5)
Changes:
- `scripts/night.sh` on `frames_run`, with the night content set, a watched player carrying the glowstick and the own
  flashlight on, synced; its viewpoints in the night set's `view.json`; `night` listed among `bundle-run.sh`'s runs,
  its measurements and its drawn runs, so `budget.sh`'s gate waits for a quiet host, holds its stamp and judges it.
- The night scene's numbers reported against D-CBCY4M2MH23FPM7A's rob1 shares (terrain and its shadows 7 ms, actors 4
  ms, GPU 14 ms p99, main thread 8 ms p99), confirmed on rob1's Radeon (owner, 2026-12-10): valid measured runs are judged against them.
Shown by: the run on the reference machine through `mise run deploy`, its report in Evidence; a gap against a
share fails the criterion until fixed, or goes to the owner as a proposed budget change (budgets are the owner's).
Perf: this task is the slice's measurement; its numbers are the slice's perf line.

## Verification

- Criterion 1 (server time drives day and night from content): task 1's day tests and `night.rs`'s first two tests.
- Criterion 2 (black, moonlit, never darker): task 1's night shots and the CPU test; task 3's actor lights and the
  CPU test over actors; task 5's GPU check over terrain and actors.
- Criterion 3 (the spawn kit and the glowstick, seen by every client): tasks 2 and 3's scenario tests and shots.
- Criterion 4 (the shadow-casting flashlight): task 6's tests and shots.
- Criterion 5 (shots pass the check, scenario tests, the night budget measured): task 5 over the night shots;
  `night.rs`; task 7's run, measured and reported.
- Criterion 6 (the tracer first): tasks 1 to 3 merged and on the demo server before task 4 starts, with the owner's
  play noted in Log.
- Perf: each child's line above, gathered at slice close.
