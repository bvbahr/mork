# horde: the shape of the work

Horde is a scale milestone: almost every mechanism it needs exists at the size of one zombie and eight players.
The work is to make each of them hold hundreds, and to add the two that do not exist: tiers and navigation. Each
slice's own DESIGN.md settles its mechanism; this page says where the pressure is.

## What exists

- **Server actors.**
  - One table of plain actors keyed by slot and a five-bit wrapping incarnation (`server/src/actors.rs#ActorTable`), sized by `capacity.actors` (16 in `content/local/server.ts`).
  - Mobs keep their brain in tables beside it (`server/src/mobs.rs#Mobs`: `Mob`, `WanderState`, `LightCache`). `server/src/mobs.rs#Verdicts` is `capacity.actors` squared.
  - `server/src/sim.rs#Sim::step_mobs` steps every mob each tick in id order. `Sim::perceive_targets` scans the whole actor capacity for players, per mob, and floods a target's light only on a cache miss, which a moved target causes (B-YHZKS4NJBEIHOW4T). Then come steering (`server/src/mobs.rs#steer_towards`), the shared `core/src/movement.rs#step`, and a jump when `jump_clears_step` says a blocked chaser clears a ledge.
  - A chaser that loses sight walks to the last seen position until it gives up (5 s for zombie_1).
  - A mob whose ground is not held stalls (`server/src/residency.rs#Residency::holds_around`). The sim holds ground only within its reach of players: 16 m each way in `content/local/server.ts`.
- **Replication.**
  - `server/src/actors.rs#Interest::select` keeps the nearest `MAX_ACTORS` (31) of a client's interest: ±96 m on each horizontal axis and ±48 m vertically, the own actor always included.
  - `Sim::tell` sends them as one `Actors` datagram a tick. Each record is 36 bytes (`core/src/protocol.rs#ACTOR_BYTES`).
  - The flags byte is full. Only the last-build kind byte has bits that D-WVI7RZ4E2DOVIKAN reserves (L-LV4XWVD3MPHJB3NI).
- **Client consumers of the actors frame.** Every one of them takes a datagram as the whole set of a tick:
  - `core/src/net/client.rs` drops any `Actors` not newer than the newest tick it has heard, which would drop every later part of a tick.
  - `capi/src/remotes.rs#Remotes::end_frame` despawns what a frame does not name.
  - `capi/src/state.rs#FrameActors` keeps one 31-actor frame. Its `frame_full` makes `core/src/predict/view.rs#crowded` withhold a predicted placement, and it takes a short, complete frame as the truth about bystanders.
  - The test view (`CoreApi::told_actors`) returns the last complete frame.
- **Client actors.**
  - `capi/src/remotes.rs#Remotes` eases each told actor, carrying it on at its velocity for `carry_ms` (250 ms in `content/local/client.ts`). Its entries are a `Vec` found by a linear search, outside the session block (B-YPZKNWQ6F4WOIWVI).
  - Light slots are sized by `MAX_ACTORS` (`core/src/session.rs#LIGHT_SLOTS`). The C API restates them as `MORK_LIGHT_SLOTS` 31, each slot a bit of a 64-bit mask (`capi/src/lights.rs`).
  - An actor with no slot is drawn by the slotless default of full sky light (`core/src/actors/table.rs#MorkActorLight::slotless`).
  - The actors pump (posing in `core/src/actors/compose.rs`, palette assembly and upload) costs about 7,000 cycles an actor (B-YQYKVBXID4UQALRM).
  - `client/src/actors_render.c#actors_render_draw` draws one instanced draw per kind, with rigid bones from a palette texture, and has no LOD.
- **Crowd measurement.**
  - The core's scripted crowd (`capi/src/crowd.rs#Crowd`, D-SMS3YQGY5HXLLELU) feeds the `actors` trial: one kind (bogling, `content/sets/trial.ts`), framed whole from above, with the count as its only variable.
  - Its single-kind GPU share held at 256 (D-NDLPFZEBKPAENHEZ). That is not a passed mixed frame.
  - 300 single-kind spawns (301 drawn) took 4.374 ms of actors plus 0.197 ms of upload, 4.571 ms against the 4 ms share (B-H4A3HQP4RZLBSDJG).
  - The earlier 733k-triangle mixed figure was taken on different geometry. In any mix the player doll's 14,914 triangles dominate.
  - On the server, the shared world scenario's hunt phase (`server/tests/support/world.rs`, the crowd's `hunt`) spawns **one** hunter against eight stationary, empty-handed players at a 40/24 m view. Its tick CPU p99 was 355 to 379 µs, against 299 to 315 µs standing (slice/zombie's Evidence).
  - Eight standing players' busiest downlink, at that reduced view, was 151 kbit/s (B-2A7BOWBMRMBGMAOP's notes). The steady downlink at the full view has not been measured.
- **Movement.** `core/src/movement.rs#MorkMovementMode` has walk, fly and fly-through in two wire bits, so one value is spare for a climb mode. A block is 0.5 m, and zombie_1's `step_height` is 0.6 m, so it auto-steps one block. No block is climbable.
- **Navigation.** None: no walkability, no flow field, no separation between actors.

## Replication: bounded, not distance-promised

A promise of every tick for every actor within 16 m has no bound: 128 zombies at a player cost about
1.1 Mbit/s in records alone. Zombie_1 hunts from 12 m, so a hunt makes exactly that crowd. The guarantee
is therefore set by class:
- **Own actor:** every tick.
- **The K highest-priority others:** every tick. K is 16 by default, in content. Priority weighs nearness, being in front of the eye, and hunting this player.
- **Every other told actor:** sent at least every 0.5 s, its maximum age.
- **Overload**, when those deadlines do not fit the byte budget: the owner's call (PLAN.md). The default leaves the lowest-priority actors out of the told set, told as departures and counted, so no told actor ever ages past the maximum.

The arithmetic uses records of 36 B and 30 Hz. The own actor plus 16 others every tick is about 18.4 kB/s. Each
other actor costs 72 B/s at the 0.5 s floor. The budget of 500 kbit/s is 62.5 kB/s. With about 100 kbit/s of
non-actor steady traffic assumed until slice 1 measures it at full view, 50 kB/s is left. That holds about 400
further actors at the floor, so 256 fits whether concentrated or spread, without a smaller record.

Correctness rests on the maximum age, not on delivery:
- A client expires an actor it has not heard of for the maximum age plus a margin. Explicit departures (repeated, as build outcomes are) only make the expiry sooner.
- Updates are ordered per actor by (id, incarnation, tick): a word older than the newest held for that actor, or older than its departure, is dropped. Re-entry and slot reuse arrive as newer words or a new incarnation.
- Sending is distinguished from receiving. The server's deadlines are sending deadlines. The client's received age is judged against a defined loss trace: scripted drops, including every repeat of a departure. Random loss is not the test.

Each consumer above changes with the wire:
- The client accepts every part of a tick and rejects reordered older words per actor.
- The own state and its acknowledgements ride the first part.
- Placement judgement treats each bystander's uncertainty by its own age, and stays conservative while the told set is incomplete or overloaded.
- The test view exposes the told set, together with the ages of its actors.
- Light slots are sized apart from `MAX_ACTORS`. The ABI's 64-bit mask bounds them, or changes, and the slotless default stays the fallback.

Regression tests for every consumer come before the sender changes.

## What is missing, by criterion

1. **In view.**
   - Mesh LOD and composer LOD on the target workload, which is a mix the owner approves, carrying real lights through the existing frame path.
   - Per-actor culling does nothing for a crowd framed whole, so it is built only if play or the frame scenario shows actors off screen.
   - Lighting of crowded actors at night is measured, since night's tracer found the GPU, not the CPU, filling the frame (`tracer-night.md` beside shared-world).
2. **Pathing.** All three layers of D-ZCXI4AUT53R6AEKI, with regions and portals and a route per body class, plus a ladder block, a climb ability and a climb mode, under the same rules for players.
3. **Tiers and catch-up.**
   - A reduced tier that moves mobs beyond the 16 m sim reach without loading chunks for them. Its candidate ground is the server's versioned column heights (D-DN5S2O3ILYK6OQWP), and every promotion lands on standable ground.
   - Abstract regional hordes, with a catch-up policy that says what wins when immediate placement, invisibility, live capacity and distance conflict. At the 96 m interest edge the terrain is visible to 128 m, so out of view needs its own definition.
   - Hordes saved with a count conserved across pending unfolds.
4. **Priorities.** Covered above. Plus the verdict on prediction, which compares remote error by refresh class with today's easing: its 250 ms carry is shorter than a 0.5 s maximum age, so it must change in slice 1 anyway.

## Risks, and what is measured first

| Risk | Why it bites | First measurement |
|---|---|---|
| Server tick per mob | Perception scans the capacity per mob and floods moved targets. Steps run per mob. `Verdicts` grows with capacity squared. The baseline is one hunter | **First:** the existing hunt, extended. After `stand8`, the desk spawns 32 and then 128 hunters within the 16 m reach, the players walk, and the mobs are despawned at the end. The run reports tick CPU p99 and p95, active hunters, stalled mobs and light recomputations (slice 1, step 1) |
| Downlink at full view | Never measured at 128/48 m. The 151 kbit/s is at 40/24 m | Slice 1, step 1: the busiest client's steady figure at full view, then the horde's, added to `world.steady` |
| Partial snapshots | Every frame consumer above assumes one datagram per tick | Regression tests per consumer, then module tests under scripted loss, before any measured run |
| Actors' GPU share and pump | The share is 4.571 ms at 300 of one kind, the target mix is unmeasured, and the pump spikes at 192 and 256 (B-Y2USTBOURUFGQ3NX) | Slice 2, step 1: the approved mix at 128 and 256, by day and at night with real carried lights, counts checked as drawn |
| Reduced-tier ground | A mob moved on column heights may be promoted into an edit it never saw | A module test of promotion onto standable ground; promotions counted in the scenario |
| Catch-up conflicts | Visible terrain beyond interest, a full live table, or edited ground can leave no legal place | Scenario tests of no ground, two players from opposite sides, and a full table |
| Flow fields | Cost and memory grow with players and cells, rebuilt on edits | Slice 5 runs 256 pursuers of eight players with an edit burst |
| Determinism | Staggering and folding must follow tick and id only | Same-build replay of the scenarios |
| The deploy lock | Every claim needs the reference machine | One serial queue; each slice names its runs |

## Not decided here

Each slice's own design decides:
- the wire format of parts, departures and priorities;
- the reduced tier's ground model;
- how LOD meshes are derived (deterministically from the pinned meshes: an engineering choice, the look judged by the owner in play);
- the flow field's cells and memory.

The owner's calls in PLAN.md come before them where their gates say.
