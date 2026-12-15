# horde: slices

Each slice can ship on its own. Frontier slices are tracers: narrow scope, full quality, played on the demo
servers as soon as they change what can be seen (AGENTS.md's Drive). Brackets name the milestone criteria a slice
proves: 1 in view, 2 pathing, 3 tiers and catch-up, 4 priorities and the prediction verdict. Every measured claim
is a bare `mise run deploy <unit> <run>` on the reference machine, using the smallest run that answers it. The
reference machine's lock is one serial queue: slices may be built side by side, but their runs there take turns.

**Order.** The frontier runs one slice at a time: 1 told, 3 flow, 4 climb, 5 tiers, 6 hordes, 8 horde-night. The
depth slot runs 2 crowd-draw from the start, then 7 widen once slice 1 has merged. Depth work runs alongside the
frontier; no two frontier slices run together.

| # | Slice | Slot | After | Criteria | Absorbs |
|---|---|---|---|---|---|
| 1 | told | frontier | shared-world's zombie | 4 at 128 | B-AKJYSKDQR6PKSYQO (replication), B-2A7BOWBMRMBGMAOP (steady budget), B-DB445PHF25GQVI2G, B-YPZKNWQ6F4WOIWVI (remote table half), B-NOR756USZ5J22677 |
| 2 | crowd-draw | depth | none | 1 on the bench | B-H4A3HQP4RZLBSDJG, B-YQYKVBXID4UQALRM, B-Y2USTBOURUFGQ3NX |
| 3 | flow | frontier | 1 | 2 (walls, stairs), small pack | none |
| 4 | climb | frontier | 3 | 2 (ladders, climbing), small pack | none |
| 5 | tiers | frontier | 4 | 3 (tiers); 2 and 4 at scale | B-AKJYSKDQR6PKSYQO (stepping), B-YHZKS4NJBEIHOW4T |
| 6 | hordes | frontier | 5 | 3 (abstract, catch-up) | none |
| 7 | widen | depth | 1 | 4 (verdict) | none |
| 8 | horde-night | frontier | all | 1 in play, all together | none |

**Which slice proves which workload.**
- In view, 256 of the approved mix, by day and at night with a glowstick and a flashlight: slice 2 on the bench, then slice 8 in the frame scenario with the actors told by the server.
- Downlink: slice 1 gates 128, concentrated and spread. Slice 5 gates 256, concentrated and spread, at full view.
- 256 pursuers of eight players with an edit burst: slice 5, on the measured world scenario. Slice 8's two-player night cannot stand in for it.
- 512 live of the approved mix: slice 5.
- 2,048 abstract beside 512 live: slice 6.

## 1. told: more than 31 server zombies followed by two players, seen early on the demo [4]

Goal: two players can follow a horde of more than 31 server zombies and see every one of them, within the
downlink. The first demo comes as soon as that works, and 128 is the slice's scale gate.

### Done when
- **Tracer.** The clean and impaired demo servers run a horde set with at least 48 zombies within the sim's 16 m
  reach of the spawn. Two players following them see every one, and the owner has seen it in play. The tracer
  note and direction review follow.
- **Wire.** Module and scenario tests show the bounded policy: the own actor every tick, the K highest-priority
  others every tick, every other told actor sent within 0.5 s, and overload handled by the approved policy and
  counted. Under scripted loss, including the loss of every repeat of a departure, no ghost outlives the maximum
  age plus its margin and no living actor is dropped. Updates reordered across a departure, a re-entry and a slot
  reuse are rejected.
- **Consumers.** Every consumer of the actors frame takes partial snapshots: the client's receive path, remotes,
  placement judgement (conservative on incomplete or overloaded told sets), and the test view. Each has a
  regression test written before the sender changed.
- **Identity.** The server's actor handle is generational end to end (desk, hunt targets, wander streams), and the
  wire keeps the slot as its id.
- **Scale gate.** The measured world scenario on the reference machine runs a horde phase at 128, concentrated near
  one player and spread through the interest. The busiest client's steady downlink, measured at full view, is at
  most 500 kbit/s, and tick CPU p99 is at most 8 ms. D-CBCY4M2MH23FPM7A says 500, and `world.steady` holds the
  horde figure. If tick CPU at 128 fails before tiers, or the frame fails before crowd-draw, the slice closes on
  the tracer, the wire and the figures, and the 128 gate moves to slice 5 or slice 2 by name, so the frontier is
  not held.

### Steps
Each step is one task with its tests, in order.
1. **Measure first: extend the existing hunt.**
   - In the shared world scenario, after `stand8`, the desk spawns 32 and then 128 hunters within the 16 m reach of the crowd, the players walk, and the mobs are despawned at the end. Spawning at runtime keeps `world.mobs` out of the earlier phases and the control.
   - Report tick CPU p99 and p95, active hunters, stalled mobs, light recomputations, and actors in interest against actors told a tick.
   - Add the busiest client's steady downlink at the full 128/48 m view: one full-view client among the crowd's reduced views is enough.
   - Amend D-CBCY4M2MH23FPM7A to 500 kbit/s at this step's start (B-2A7BOWBMRMBGMAOP). Record that the owner's edit-burst limit is applied by B-JSYFN2YQEJG2PN7A and B-JSKIPV35F4COEEVF, not here.
   - Run: `scenario-world` on today's code. This is the baseline every later step is judged against.
2. **Handle.** The server keys actors, hunt targets, desk handles and wander streams by a generational handle (B-DB445PHF25GQVI2G; owner, 2026-12-08: before mobs churn).
3. **Consumers and wire, design first.**
   - Make a decision record for the wire: parts of a tick, the class guarantees, maximum age and expiry, departures, and per-actor ordering.
   - Write regression tests for each consumer DESIGN.md lists.
   - Change the receive path, `FrameActors` and the placement judgement, and the test view, while the server still sends one part.
   - Size light slots apart from `MAX_ACTORS`, within the ABI's mask or with the ABI changed.
4. **Sender and remotes** (gated on the owner's refresh and overload call).
   - A static per-seat priority table over `capacity.actors`, and the byte budget a tick from content.
   - The client's remote table moves into the session block, sized from the actor capacity the announcement carries and indexed by id (B-YPZKNWQ6F4WOIWVI's remote half).
   - Remotes hold a silent actor to the maximum age, then expire it, and snap a teleport (B-NOR756USZ5J22677).
5. **Demo.** The horde set on the clean and impaired demo servers, for the owner's play.
6. **Scale gate.** Run `scenario-world` at 128, concentrated and spread, and the frame scenario at 128 told actors in view.

## 2. crowd-draw: the approved mix drawn within the actors' share [1]

Goal: 256 actors of the approved mix, drawn and posed on the reference machine within the 4 ms GPU share and the
3 ms actors-pump, by day and at night.

Done when: the target workload holds the actors' GPU share and every frame limit at 256, its counts checked as
drawn. The target workload is the approved mix, by day and at night with a glowstick and a flashlight carried in
view through the existing frame path. The pump spikes at 256 are explained or bounded (B-Y2USTBOURUFGQ3NX). The
comparable bogling bench is kept as it is, and moving D-NDLPFZEBKPAENHEZ's reference is the owner's call.

Steps:
1. Measure the target workload at 128 and 256. Other rungs run only when they answer a named blocker.
2. Mesh LOD by distance, derived deterministically from the pinned meshes (B-H4A3HQP4RZLBSDJG's candidates, biggest first).
3. Composer LOD: far actors posed every k frames, staggered by id, with B-YQYKVBXID4UQALRM's cycle cuts.
4. Cheaper vertices, only if still needed.

Each step is measured before the next. Per-actor culling is built only if the frame scenario or play shows actors
off screen costing the share.

## 3. flow: a pack finds its way around walls and up stairs [2]

Goal: a small pack of pursuers reaches a player where steering alone stalls. This is a playable tracer.

Done when:
- **Control.** A steering-only pursuer fails each course: it stalls at the wall or gives up at the last seen position.
- **Courses.** A pursuer that acquired a lit player in sight before the player went out of sight arrives within its reach of the player within a bounded time:
  - around a wall, across a chunk boundary;
  - up a staircase of whole-block steps, and down one.
- **Replanning.** An edit that closes the route is replanned through the region graph's portals.
- **Separation.** Of a pack of eight, no two pursuers' centres come closer than a content minimum for more than a stated share of ticks.
- **Data.** The walkability graph, its regions and portals, and the flow field per pursued player are derived and server-only, sized at freeze and allocation-free in steady ticks.
- **Play.** The demo has a walled and stepped course for the owner's play.

The scaling gate is slice 5's.

## 4. climb: ladders and climbing [2]

Goal: actors climb ladders, and a kind that climbs scales walls, under the same rules for players and mobs.

Done when:
- A ladder block from content is climbable, and a player climbs it with their own prediction holding.
- A pursuer paths up and down a ladder to a player.
- A content kind with the climb ability paths up a wall.
- With a climbing and a non-climbing kind pursuing at once, each takes a route its body can use.
- The climb movement mode takes the spare value of the mode's two wire bits (D-WVI7RZ4E2DOVIKAN amended), and the walkability graph carries ladder and climb edges per body class.

## 5. tiers: 512 live actors within the tick, and the scale gates [3; 2, 4 at scale]

Goal: actors near a player step fully, and those beyond step reduced and staggered, so the proposed 512 live
actors of the approved mix fit the 8 ms tick.

Done when:
- **Tick.** With 512 live and eight players, the measured world scenario holds tick CPU p99 at most 8 ms.
- **Reduced tier.** A reduced-tier mob moves beyond the 16 m reach instead of freezing. Every promotion lands on standable ground, which a module test checks and the scenario counts.
- **Determinism.** Tiers and staggering follow tick, id and position only, and replay identically on the same build.
- **Perception.** Perception is staggered or cached (B-YHZKS4NJBEIHOW4T).
- **Pursuit at scale.** 256 pursuers of eight players with an edit burst hold the tick (criterion 2's scale).
- **Downlink at scale.** The busiest client at full view with 256 in interest, concentrated and spread, holds 500 kbit/s (criterion 4's scale).

## 6. hordes: unwatched regions stay alive [3]

Goal: actors outside every player's volume fold into abstract regional hordes that keep moving, and unfold under
the approved catch-up policy when a player comes near.

Done when:
- **Policy.** The catch-up policy is the owner's. Its pieces are a reference position (where the horde's abstract motion puts it at the unfold tick), an observation boundary, a deterministic admission order and a deferral rule, a maximum lag or a stated exception, and the count conserved across pending unfolds and restarts.
- **Scenario tests.** Fold a horde, move it with no player near, and unfold it under that policy, including:
  - with no legal ground near the reference position;
  - with two players approaching from opposite sides;
  - with the live table full.
- **Save.** Abstract hordes and pending unfolds are in the save image and survive a restart (D-REPCQO4RHZF3I3F3's rule extended).
- **Seeding.** Seeded hordes are placed from content at world creation.
- **Tick.** The tick holds with 2,048 actors abstract beside 512 live.

## 7. widen: the prediction verdict [4]

Goal: decide from measurements whether prediction widens to held items, and whether other actors' shown positions
need more than easing.

Done when, under rtt-100 with slice 1's horde:
- **Held items.** Switching a held item is measured against an immediate-feedback baseline: the latency a player sees, with its tail.
- **Other actors.** Their shown positions are compared, time-aligned, with the server's, by refresh class (every tick, and at the maximum age), with the tail, against the current easing.
- **Verdict.** A decision records it. A verdict for predicting other actors reverses D-ZCXI4AUT53R6AEKI and is the owner's call before any unit opens. Any other work it calls for is a backlog item.

## 8. horde-night: two players against a horde at night [1, all]

Goal: the milestone's figures together, in play.

Done when:
- **Frame.** On the reference machine, the frame scenario holds criterion 1 with 256 of the approved mix told by the server and in view, at night with a glowstick and a flashlight.
- **Play.** Two clients play against a horde at night, with tiers and abstract hordes beyond.
- **Figures.** Slices 5 and 6's figures still hold on the merged code.
- **Owner.** The owner has played it with a second player, and the numbers are recorded.

A join into a scene of players already standing (B-6PXRH67DW35AI4PP) is measured only if play exposes a join
blocker.

## Owner calls

Each call has a recommended default first, and each says what waits on it. The criteria in STATE.md are
provisional on these.

**Confirmations.** These follow accepted decisions or earlier rulings and need only a yes:
- C1. Criterion 1's "instanced GPU skinning" means D-BRIC4XEFD4VCJ7SO's instanced rigid bones, and is reworded so.
- C2. Hordes move while a server runs, with or without players, and never while it is stopped (D-JVZKFAZKHJMQBQBJ, D-ACRGUUGY43XFEXGW).
- C3. Horde records the prediction verdict only. Building it is a later unit (the owner's ruling, 2026-12-04).

**Calls.**
1. **Scale targets.** *Default:* 256 in view, 512 live and 2,048 abstract, as proposed targets and not measured capacity. *Why:* 256 is the most the single-kind GPU share held, and is "hundreds". 512 leaves the tiers room beyond view, and abstract hordes are records. *Gates:* the judged runs of slices 2, 5 and 6, not their building.
2. **The workload behind the counts.** *Default:*
   - Mobs are zombie_1, with a quarter of them another bestiary kind, so the draw is mixed.
   - Players are drawn as dolls: two in slice 8, eight in slice 5.
   - In view: 256, the players' dolls among them.
   - Live: 512, eight players among them, at most 256 in any one player's interest.
   - Pursuit: 256 pursuers spread over eight players, with the edit burst of the roof phase.
   - Each count is measured both concentrated (within 16 m of one player) and spread through the interest.

   *Why:* zombies are deadvox's horde, and the doll is the costliest mesh, so a mix without it flatters the draw. *Gates:* the same judged runs as call 1.
3. **The night workload.** *Default:* judged by day and at night with a glowstick and a flashlight carried in view, not eight beams. *Why:* `frame-beams` already has its own exception round, and crowded light per fragment is the risk night's tracer named. *Gates:* slices 2 and 8's judged runs.
4. **Refresh and overload.** *Default:*
   - The own actor, and the 16 highest-priority others, every tick.
   - Every other told actor at least every 0.5 s.
   - When that does not fit 500 kbit/s, the lowest-priority actors leave the told set, told as departures and counted, so no told actor ages past 0.5 s and the client can expire by it.

   *Alternative:* every told actor ages evenly past 0.5 s under overload. *Why:* a hard ceiling keeps expiry sound, and the farthest actors are the ones a player misses least. At about 400 actors at the floor, 256 fits either way. *Gates:* slice 1's step 4.
5. **Catch-up when its aims conflict.** *Default precedence:*
   1. Never placed in any player's view.
   2. On standable ground.
   3. The count conserved: deferred, never dropped.
   4. Within 8 m of the reference position.
   5. Immediately.

   "In view" means inside a player's horizontal field of view with its margin and in line of sight from the eye, so visible terrain beyond the interest edge does not forbid every place behind a ridge or a wall. A horde with no legal place stays pending and abstract. Its members are placed in a deterministic order (by id) as places open. After a maximum lag of 10 s, a member may be placed up to 32 m off, counted as an exception. A full live table defers the unfold.

   *Why:* a zombie appearing in sight breaks the game. A late or off-position one is only counted. *Gates:* slice 6's design.
6. **Stairs.** *Default:* staircases of whole-block steps (0.5 m blocks under zombie_1's 0.6 m `step_height`). Stair blocks stay out (B-H2OKIPFGUELPROWL). *Why:* the owner noted stair blocks as future work, not to be built before the owner picks them up. *Gates:* nothing; slice 3 assumes it.
7. **Who climbs.** *Default:* zombie_1 climbs ladders but not bare walls. A test kind proves wall climbing, and a wall-climbing deadvox kind is a later content call. *Why:* wall-climbing zombies change every base's safety, so it is a taste call made knowingly. *Gates:* slice 4's content only.
8. **Bashing.** *Default:* out of horde, to survival-loop with block damage. This amends D-ZCXI4AUT53R6AEKI's "measured in horde", and the walkability graph keeps room for a costed edge. *Why:* bash costs need block damage and tuning that survival-loop owns. *Gates:* slice 3's design; the amendment is recorded at its start.
9. **Actors against actors.** *Default:* soft separation in steering and no hard collision between actors, so players and zombies may brush through each other until survival-loop's contact. *Why:* hard collision is a gameplay rule with consequences for feel, and adds a pairwise cost to every step. *Gates:* slice 3.
10. **Owner play.** *Default:* the owner's play is slice 1's and slice 8's done-when, not a fifth criterion. *Why:* it keeps the milestone's four intents while still closing on play. *Gates:* nothing.
11. **Where hordes come from.** *Default:* horde adds seeded regional hordes from content at world creation (density per region, from the secret seed). Night risers and per-player spawning stay in survival-loop. *Why:* abstract hordes need a source in a real world, and this is the smallest spawn rule that serves the criterion. *Gates:* slice 6.
12. **A gate on predicting other actors.** *Default:* slice 7 may recommend predicting other actors, but adopting it reverses D-ZCXI4AUT53R6AEKI and waits for the owner's ruling before any unit opens. *Why:* a settled call is the owner's to reopen. *Gates:* any unit after slice 7.

**Delegated, not asked:** how LOD meshes are derived. Deriving them deterministically from the pinned meshes is
engineering within the asset contract. The owner judges the look in play, and is asked only before a request to
skelly-assets for authored LODs.
