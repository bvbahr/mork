# horde: the shape of the work

Horde is a scale milestone: almost every mechanism it needs exists at the size of one zombie and eight players.
The work is to make each of them hold hundreds, and to add the two that do not exist (tiers and navigation).
Each slice's own DESIGN.md settles its mechanism; this page says where the pressure is.

## What exists

- **Server actors.** One table of plain actors keyed by slot and a five-bit wrapping incarnation
  (`server/src/actors.rs#ActorTable`), sized by `capacity.actors` (16 in `content/local/server.ts`). Mobs carry
  their brain in a table beside it (`server/src/mobs.rs#Mobs`: `Mob`, `WanderState`, `LightCache`, `Verdicts`).
  `server/src/sim.rs#Sim::step_mobs` steps every mob each tick in id order: perception over every player
  (`Sim::perceive_targets`, a light flood per moved target), then steering (`server/src/mobs.rs#steer_towards`) and
  the shared `core/src/movement.rs#step`, with a jump when `jump_clears_step` says a blocked chaser clears a ledge. A
  mob whose ground is not held stalls (`server/src/residency.rs#Residency::holds_around`), and residency is held
  only around players.
- **Replication.** `server/src/actors.rs#Interest::select` keeps the nearest `MAX_ACTORS` (31) of a client's
  interest box (96 m by 48 m) and `Sim::tell` sends them as one `Actors` datagram a tick. Each record is 36 bytes
  (`core/src/protocol.rs#ACTOR_BYTES`), with no spare byte or flag bit (L-LV4XWVD3MPHJB3NI,
  D-WVI7RZ4E2DOVIKAN). The client treats each datagram as the whole set: an actor it does not name has left
  (`capi/src/remotes.rs#Remotes::end_frame`). Light slots are sized by the same count
  (`core/src/session.rs#LIGHT_SLOTS`).
- **Client actors.** `capi/src/remotes.rs#Remotes` eases each told actor toward its last word and carries it on at
  its velocity for `carry_ms`. Its entries are a `Vec` found by a linear search, outside the session block
  (B-YPZKNWQ6F4WOIWVI). The core's `core/src/actors/table.rs#Table` holds the posed actors.
  `core/src/actors/compose.rs` poses every actor every frame, at about 7,000 cycles an actor (B-YQYKVBXID4UQALRM).
  `client/src/actors_render.c#actors_render_draw` draws one instanced draw per kind, with rigid bones read from a
  palette texture. It has no LOD and no per-actor culling.
- **Crowd measurement.** The core's scripted crowd (`capi/src/crowd.rs#Crowd`, D-SMS3YQGY5HXLLELU) feeds the
  `actors` trial (`tools/harness/trials.json`, rungs 64 to 4096). 128 is the working reference, and the GPU share
  held 256 (D-NDLPFZEBKPAENHEZ). 300 mixed actors went 0.57 ms over the 4 ms share (B-H4A3HQP4RZLBSDJG), and the
  player doll's 14,914 triangles dominate a mixed crowd. On the server, the shared world scenario's hunt phase
  measures eight hunters (`server/tests/world.rs#crowd`), and `players_limit` steps up to 64 players.
- **Movement modes.** `core/src/movement.rs#MorkMovementMode` has walk, fly and fly-through in two wire bits, so
  one value is spare for a climb mode. No block is climbable, and stepping tops out at the kind's `step_height`.
- **Navigation.** None: no walkability, no flow field, no separation between actors.

## What is missing, by criterion

1. **In view (frame).** Distance LOD for meshes and for the composer, per-actor frustum culling, and cheaper
   vertices. Lighting of crowded actors at night has to be measured too: night's tracer found the GPU, not the
   CPU, was what filled the frame (`tracer-night.md` beside shared-world).
2. **Pathing.** All three layers of D-ZCXI4AUT53R6AEKI, plus a ladder block, a climb ability and a climb mode, with
   the same rules for players.
3. **Tiers and catch-up.** A reduced tier that moves mobs outside the players' held ground without loading chunks
   for them. The server's versioned column heights (D-DN5S2O3ILYK6OQWP) are the candidate ground. Then abstract
   regional hordes, a deterministic unfold onto standable ground, and their place in the save image.
4. **Priorities.** A per-client, per-actor priority that grows with time untold, weighted by nearness and by
   whether the actor is hunting this player. The server sends the top of that order under a byte budget a tick,
   across several datagrams, and tells departures explicitly, since a datagram is no longer the whole set. The
   client's table is sized from the announced capacity, and light slots are cut loose from `MAX_ACTORS`.

## The arithmetic that shapes replication

The steady downlink is 500 kbit/s, about 2,080 B a tick at 30 Hz. Today's non-actor steady traffic is roughly
75 kbit/s (eight standing players read 151 kbit/s with about 77 of it actors; L-HCXSALLYTM3ABDL4). That leaves
about 400 kbit/s, some 1,350 actor records a second at 36 B.

256 actors in interest cost about 960 records a second: 16 near ones at 30 Hz and 240 at 2 Hz. That is about
290 kbit/s with headers, so the 0.5 s floor fits without shrinking the record. Every actor at full rate would need
about 2.2 Mbit/s. Priorities are therefore required, and a compact far record is optional: slice 1 measures before
anyone shrinks bytes. A smaller record or a flag bit would need its own decision (L-LV4XWVD3MPHJB3NI).

## Risks, and what is measured first

| Risk | Why it bites | First measurement |
|---|---|---|
| Server tick per mob | Perception floods light per moved target (B-YHZKS4NJBEIHOW4T) and every mob steps every tick. The hunt today is 8 hunters at about 0.37 ms p99 | **First:** a horde phase in the shared world scenario, 32 and 128 mobs (wander and hunt) around eight players on today's code: tick CPU p99, per-mob cost, actors left untold (slice 1, step 1) |
| Actors' GPU share and actors-pump | 4.37 ms at 300 mixed actors, and an unexplained pump spike at 192 and 256 (B-Y2USTBOURUFGQ3NX) | `actors` trial at 128, 192, 256 and 384 of the zombie kind alone, by day and at night (slice 2, step 1, in parallel) |
| Downlink | Computed above. The figure is confirmed only once priorities exist | the horde phase's busiest steady kbit/s, before and after slice 1 |
| Wire semantics | A frame stops being the whole set, so loss must not leave ghosts or drop the living | module tests under the link conditioner before any measured run |
| Reduced-tier ground | A mob moved on column heights may be promoted inside an edit it never saw | promotion lands on standable ground in a module test, counted in the scenario |
| Flow-field cost and memory | Players times cells, rebuilt on edits, sized at freeze | the tick with 256 pursuers and an edit burst, after slices 3 and 5 |
| Determinism | Staggering and folding must follow tick and id only | the cross-host pin and replayed scenarios: the same tiers on every run |
| The deploy lock | Every claim needs the reference machine | each slice names its runs in its plan, and slice 2's client-only runs avoid the server's |

## Not decided here

Each slice's own design decides the wire format of departures and priorities, the reduced tier's ground model, LOD
mesh generation, and the flow field's cell and memory layout. The owner's calls in PLAN.md come before them.
