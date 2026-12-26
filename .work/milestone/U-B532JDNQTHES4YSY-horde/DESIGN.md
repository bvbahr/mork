# horde: the shape of the work

Horde is a scale milestone: almost every mechanism it needs exists at the size of one zombie and eight players.
The work is to make each of them hold hundreds, and to add the two that do not exist: tiers and navigation. Each
slice's own DESIGN.md settles its mechanism; this page says where the pressure is.

## What exists

This inventory is the pre-told baseline (plan drafted 2026-12-15), kept as the evidence the plan was drawn against; slice/told has since replaced the replication and client-consumer parts. Where the code now differs, the note beside the entry says what replaced it: `Interest::rank` (`server/src/actors.rs`) for `Interest::select`, `Sender::plan` (`server/src/told.rs`) for the single `Actors` datagram, `Told` (`capi/src/told.rs`) for `FrameActors`, the session-block `Remotes` (`capi/src/remotes.rs`) for the heap `Vec`, and `Replica::light_told` (`core/src/replica/lights.rs`) for frame-driven light withdrawal.

- **Server actors.**
  - One table of plain actors keyed by slot and, since slice/told, the generational `ActorHandle` (`server/src/actors.rs#ActorTable`; at the baseline a five-bit wrapping incarnation, which is now only the wire's projection of it), sized by `capacity.actors` (16 in `content/local/server.ts`).
  - Mobs keep their brain in tables beside it (`server/src/mobs.rs#Mobs`: `Mob`, `WanderState`, `LightCache`). `server/src/mobs.rs#Verdicts` is `capacity.actors` squared.
  - `server/src/sim.rs#Sim::step_mobs` steps every mob each tick in id order. `Sim::perceive_targets` scans the whole actor capacity for players, per mob, and floods a target's light only on a cache miss, which a moved target causes. Then come steering (`server/src/mobs.rs#steer_towards`), the shared `core/src/movement.rs#step`, and a jump when `jump_clears_step` says a blocked chaser clears a ledge.
  - A chaser that loses sight walks to the last seen position until it gives up (5 s for zombie_1).
  - A mob stands while the ground its step reads is not wanted or not held (D-7ZSMOGYIDFXYGOEJ). The sim holds ground only within its reach of players: 16 m each way in `content/local/server.ts`.
- **Replication.**
  - `server/src/actors.rs#Interest::select` keeps the nearest `MAX_ACTORS` (31) of a client's interest: ±96 m on each horizontal axis and ±48 m vertically, the own actor always included.
  - `Sim::tell` sends them as one `Actors` datagram a tick. Each record is 36 bytes (`core/src/protocol.rs#ACTOR_BYTES`).
  - The flags byte is full. Only the last-build kind byte has bits that D-WVI7RZ4E2DOVIKAN reserves (L-LV4XWVD3MPHJB3NI).
- **Client consumers of the actors frame.** Every one of them takes a datagram as the whole set of a tick:
  - `core/src/net/client.rs` drops any `Actors` not newer than the newest tick it has heard, which would drop every later part of a tick.
  - `capi/src/remotes.rs#Remotes::end_frame` despawns what a frame does not name.
  - `capi/src/state.rs#FrameActors` keeps one 31-actor frame. Its `frame_full` makes `core/src/predict/view.rs#crowded` withhold a predicted placement, and it takes a short, complete frame as the truth about bystanders.
  - The test view (`CoreApi::told_actors`) returns the last complete frame.
  - The replica's actor lights: `capi/src/state.rs` opens a light frame with each actors header and feeds it every actor heard. `core/src/replica/lights.rs#Replica::light_frame` clears every slot's membership, and `end_light_frame` withdraws the light of every actor the frame did not name. `tell_light` assumes a frame tells of no more actors than there are slots, and panics otherwise. A later part, or a silent tick for an actor at the refresh floor, would withdraw every light that part did not carry.
- **Client actors.**
  - `capi/src/remotes.rs#Remotes` eases each told actor, carrying it on at its velocity for `carry_ms` (250 ms in `content/local/client.ts`; now until its next turn is due, D-HKFKA4OYWIGSJOTG). Its entries are a `Vec` found by a linear search, outside the session block (B-YPZKNWQ6F4WOIWVI).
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
  - Only zombie_1 hunts: it alone has `sight` and `hunt` content (`content/packs/mork.bestiary.ts`), and `server/src/sim.rs#Sim::register_mob` refuses a kind without them. Bogling and gorehorn are bodies only. Gorehorn is a second body class (radius 0.5 m, height 2.2 m, 1.4 m/s).
  - `Sim::perceive_targets` counts `perception_lights` on every light computed for a target. A target that has not moved since the world last changed reuses the cached world light, so that count is not a count of floods.
  - Eight standing players' busiest downlink, at that reduced view, was 151 kbit/s (B-2A7BOWBMRMBGMAOP's notes). The steady downlink at the full view has not been measured.
- **Movement.** `core/src/movement.rs#MorkMovementMode` has walk, fly and fly-through in two wire bits, so one value is spare for a climb mode. A block is 0.5 m, and zombie_1's `step_height` is 0.6 m, so it auto-steps one block. No block is climbable.
- **Navigation.** None: no walkability, no flow field, no separation between actors.

## Replication: bounded, not distance-promised

A promise of every tick for every actor within 16 m has no bound: 128 zombies at a player cost about
1.1 Mbit/s in records alone. Zombie_1 hunts from 12 m, so a hunt makes exactly that crowd. The guarantee
is therefore set by class:
- **Own actor:** every tick.
- **The K highest-priority others:** every tick. K is 16 by default, in content. Players near the client's player come first (D-PLHL4VJV6T22U665); then priority weighs nearness, being in front of the eye, and hunting this player.
- **Every other told actor:** sent at least every 0.5 s, its maximum age. A near player or a close hunter may be told between those turns where a tick's bytes are left, which is promised to nobody (D-PLHL4VJV6T22U665).
- **Overload**, when those deadlines do not fit the byte budget: the owner's call (PLAN.md, call 4) leaves the lowest-priority actors out of the told set, told as departures and counted, so no told actor ever ages past the maximum.

The arithmetic uses records of 36 B and 30 Hz. The own actor plus 16 others every tick is about 18.4 kB/s. Each
other actor costs 72 B/s at the 0.5 s floor. The budget of 500 kbit/s is 62.5 kB/s. With about 100 kbit/s of
non-actor steady traffic assumed until slice 1 measures it at full view, 50 kB/s is left. That holds about 400
further actors at the floor, so 256 fits whether concentrated or spread, without a smaller record.

### Expiry and ordering

Correctness rests on expiry, not on delivery. The contract is derived from a stated loss trace, not from a
hoped-for link.

**The covered trace.** A deterministic, scripted trace. It tests the expiry guarantee separately from the
stochastic impaired demo, which it does not bound: independent 2% loss can lose three in a row. The trace has:
- up to L = 2 consecutive lost updates of any one actor;
- any loss of departures, every repeat included;
- delay up to 100 ms, with reordering across parts and ticks within it.

L is content; 2 is the default.

**Expiry, in authoritative time.** The client's clock is the newest server tick it has heard, which the own
actor's every-tick word advances. It expires a told actor once that clock passes the actor's last heard tick by
E_t ticks. E_t is derived from the trace: (L + 1) × the maximum age + the delay bound. With the defaults that is
3 × 15 + 3 = 48 ticks, or 1.6 s at 30 Hz.
- E_t is inclusive. Arrivals are processed before expiry is judged, so a word that arrives at exactly E_t keeps its actor.
- Every told actor shares this one E_t: a full-rate actor may drop to the floor in any tick, and E_t is what bounds a ghost.
- A departure that arrives removes the actor at once. One that is lost leaves a ghost for at most E_t after its last heard word.
- Beyond the trace, an actor silent longer than E_t is expired anyway. It reappears with its first word sent after the expiry horizon, counted as a pop.

**Ordering and the expiry horizon.** The client keeps a watermark per slot, in server ticks:
- **Updates.** A word for the slot at or below its watermark is dropped. An update or a departure raises the watermark to its tick.
- **Expiry.** Expiry raises the watermark to the horizon: the last heard tick plus E_t. A word sent before the horizon but heard after the expiry is therefore dropped and cannot resurrect the actor. This holds for any delay, inside the trace or beyond it.
- **Lifetime.** The watermark outlives removal. It lives in a static array of the session block, sized by the announced actor capacity, and resets only with the session.
- **Ticks** are the header's u64 and do not wrap.

**Identity: a reuse bound on the server.** Incarnations are five bits and wrap (`server/src/actors.rs#ActorTable::spawn`), and the record has no byte to widen them. So identity is protected by time, not by width:
- A despawned slot is held back from reuse for more than E_t ticks. The table is sized with headroom for the slots held back, and the footprint is stated at freeze.
- Any word of a new occupant is therefore sent more than E_t after the old occupant's last word.
- **The receiver retires on arrival.** The client may have heard nothing since the old occupant, so its clock has not advanced. Before it compares incarnations or refreshes any state, it checks the incoming word's tick against the held actor's last heard tick. If the word's tick exceeds that last tick plus E_t, the held actor and its light are retired first, and the watermark is raised to its horizon. The word is then applied as a new actor. The boundary stays inclusive: a word at exactly the last tick plus E_t refreshes the held actor. With the server's hold, the new occupant is always taken as a new actor, however many replacements the client missed and however long it heard nothing.
- Incarnations are compared only for equality, as a second check, and never as newer or older. A word with a different incarnation replaces the held actor, and its light, at once.

**Departures and their repeats.** A departure record carries its own departure tick, not the tick of the datagram that repeats it. The client applies it only if that tick is above the slot's watermark. A late repeat therefore cannot remove the same actor told again after re-entry, nor a new occupant. The server stops repeating a departure to a client as soon as that slot is told to it again, and every repeat ends within E_t, before the slot can be reused.

**Tests** (module, with scripted traces):
- a previously unheard update sent before expiry and arriving after it, which is dropped;
- one arriving after its departure;
- the loss of every repeat of a departure;
- a late repeat of a departure that does arrive, after the same actor re-entered and after the slot was reused, which removes neither;
- 32 replacements in one slot that the client never sees (every word of the in-between occupants lost), after which the 32nd, carrying the first occupant's incarnation, is taken as a new actor;
- the same wrapped replacement arriving as the first packet after complete silence, with the client's clock not advanced, which retires the old actor and its light before the new one is applied;
- the server holding a freed slot back for E_t;
- a word arriving at exactly E_t;
- reordering of parts within a tick and across ticks.

Sending is distinguished from receiving: the server's deadlines are sending deadlines, and the client's received
age is judged against the trace.

### Each consumer changes with the wire

- **Receive path.** The client accepts every part of a tick and applies the per-slot watermark.
- **Own state.** The own state and its acknowledgements ride the first part.
- **Remotes.** Remotes keep a told actor until departure, replacement or expiry, not until a frame omits it.
- **Placement judgement.** Each bystander's uncertainty is treated by its own age, and the judgement stays conservative while the told set is incomplete or overloaded.
- **Test view.** It exposes the told set, together with the ages of its actors.
- **Replica lights.**
  - Light membership follows the told set, not the frame. Lights persist across parts and silent ticks.
  - A light is withdrawn on departure, expiry or replacement.
  - Slot assignment is bounded: when more lit actors are told than there are slots, the nearest to the eye hold them, and the rest take the slotless fallback, never a panic.
  - Slot count is sized apart from `MAX_ACTORS`, within the ABI's 64-bit mask unless the ABI changes.
  - Carried lights keep their put-away rule.

Regression tests for every consumer, the lights' included, come before the sender changes:
- separated parts;
- a missing part;
- silent ticks at the floor;
- slot pressure;
- a carried light put away and taken out across parts.

## What is missing, by criterion

1. **In view.**
   - Mesh LOD and composer LOD on the target workload, the owner's zombie-only crowd with the players' dolls, carrying real lights through the existing frame path.
   - Per-actor culling does nothing for a crowd framed whole, so it is built only if play or the frame scenario shows actors off screen.
   - Lighting of crowded actors at night is measured, since night's tracer found the GPU, not the CPU, filling the frame (shared-world's `tracer-night.md`, kept in git: `dev-proc dig U-BGHIMD6A7ESFRYR4`).
2. **Pathing.** The horde's zombie walks straight and bashes what blocks it (D-4CAVBY52XNUR55NB; slices 5 and 5b). The layers of D-ZCXI4AUT53R6AEKI built before that ruling, steering, a walkability graph and a route per body class, stay for a kind that routes, without regions. A ladder block, a climb ability and a climb mode, under the same rules for players, with zombie_1 climbing nothing (D-5QXBUJ72AO4XZ4JQ).
3. **Tiers and catch-up.**
   - A reduced tier that moves mobs beyond the 16 m sim reach without loading chunks for them.
   - Abstract regional hordes, with a catch-up policy (PLAN.md, call 5): placement is legal only when standable and out of every player's observation, and the rest is a deferral with a widening displacement. At the 96 m interest edge the terrain is visible to 128 m, so observation needs its own definition.
   - Hordes saved with a count conserved across pending unfolds.
   - **Where standability comes from.** The sim holds blocks only within the 16 m reach of players (`server/src/residency.rs`). Beyond it, the reduced tier reads the world's own ground a voxel at a time, held, edited or as the generator makes it (the owner, 2026-12-22, horde-tick, far-zombies-ground = real-ground; slice/tiers' DESIGN.md, 7). It needs neither column tops nor loads. To unfold a horde's members there, the server has the column tops: the seed's tops with the sky store's edits laid over them (`Residency::column_tops`, D-DN5S2O3ILYK6OQWP), versioned by `revision`. They exist today only for the columns held, so holding them where members unfold, which costs far less than chunks, is part of slice 6's design. Column tops are the topmost *opaque* voxels (`core/src/world/sky.rs`), and opacity and solidity are separate block properties (`core/src/world/block.rs`). A top is therefore a candidate place and proves nothing: not support, and not the clearance a body needs (gorehorn is 1 m wide and 2.2 m tall). So the placing of a member is verified:
     - **Candidates.** Column tops propose places for unfolding members.
     - **Verification.** A member becomes a placed actor only after two checks against held blocks: solid support under its feet, and its whole body box free of solids, both by the movement code's collision rules. The candidate's chunks are held for the check through the residency's load slots, which are bounded per tick and deterministic in tick. A member waiting for them stays pending.
     - **Failure.** A candidate that fails moves to the next candidate in order. With none left within the permitted displacement, the member stays pending.
     - **Reduced tier.** A reduced-tier actor beyond the reach moves over the world's own ground and only between places it can stand at. Its promotion to the full tier passes the same two checks against held blocks, or it stays reduced and is counted.
     - No actor takes a full step against ground that is not held (D-7ZSMOGYIDFXYGOEJ).
4. **Priorities.** Covered above. Plus the verdict on prediction, which compared remote error by refresh class with the easing: no client predicts a zombie (D-RCY6ZJRXVPRCO5TQ). One told in turn is carried on at its told velocity until its next turn is due (D-HKFKA4OYWIGSJOTG).

## Risks, and what is measured first

| Risk | Why it bites | First measurement |
|---|---|---|
| Server tick per mob | Perception scans the capacity per mob and floods moved targets. Steps run per mob. `Verdicts` grows with capacity squared. The baseline is one hunter | **First:** the existing hunt, extended, on today's sender (slice 1, step 1). Details in PLAN.md |
| Downlink at full view | Never measured at 128/48 m. The 151 kbit/s is at 40/24 m | Slice 1, step 1: eight concurrent full-view clients, the busiest after settling. The horde's figures follow at the scale gate and go to `world.steady` |
| Partial snapshots | Every frame consumer above, the replica's lights included, assumes one datagram per tick | Regression tests per consumer, then module tests under the scripted trace, before the post-wire measured runs |
| Actors' GPU share and pump | The share is 4.571 ms at 300 of one kind, the target crowd is unmeasured, and the pump spikes at 192 and 256 (B-Y2USTBOURUFGQ3NX) | Slice 2, step 1: the zombie-only crowd at 128 and 256, by day and at night with real carried lights, counts checked as drawn |
| Reduced-tier ground | A mob moved beyond held ground may be promoted into a place that no longer bears it, or that its last turn never read | A module test of promotion onto standable ground; promotions counted in the scenario |
| Catch-up conflicts | Visible terrain beyond interest, a full live table, or edited ground can leave no legal place | Scenario tests of no ground, two players from opposite sides, and a full table |
| Flow fields | Cost grows with distinct remembered goals and cells; the pool's slots per class cap the resident fields, not the goals requested over time, and the work allowance is what a tick is scheduled to, not a cap on it; memory with places, slots and cells; rebuilt on edits. Region-graph sound comes later | The horde no longer routes (D-4CAVBY52XNUR55NB), so this waits for a kind that does. Slice 5 measured it with 256 pursuers and an edit burst on their routes, rebuilds counted, before the straight walk; what is left is the group `routes` on the set `routing`, reported and not judged. The pursuit of 256 judges the tick, the hunters' states and the walls that stop them |
| Determinism | Staggering and folding must follow tick and id only | Same-build replay of the scenarios |
| The deploy lock | Every claim needs the reference machine | One serial queue; each slice names its runs |

## Not decided here

Each slice's own design decides:
- the wire format of parts, departures and priorities;
- the reduced tier's ground model;
- how LOD meshes are derived (deterministically from the pinned meshes: an engineering choice, the look judged by the owner in play);
- the flow field's cells and memory.

The owner's calls in PLAN.md come before them where their gates say.
