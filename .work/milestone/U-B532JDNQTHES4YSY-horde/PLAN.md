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

**Workloads.** These are the proposed workloads of call 2, in integer counts. The second kind is gorehorn, given
hunt and sight content in slice 1 (call 2).
- Concentration and spread apply to the replication workloads only.
- The tick workloads are distributed, so that no player's interest holds more than 256 actors.
- "Interest" counts players too.

| Workload | zombie_1 | gorehorn | Players (dolls) | Placement | Judged in |
|---|---|---|---|---|---|
| D128 in view | 94 | 32 | 2 | framed in one client's view | slice 2 (bench), slice 1's gate (server-told) |
| D256 in view | 190 | 64 | 2 | framed in one client's view | slice 2 (bench), slice 8 (server-told) |
| R128 replication | 120 | 0 | 8 | concentrated: all 120 mobs within 16 m of player A, the seven others within A's interest; spread: the 120 mobs even through A's interest | slice 1's gate |
| R256 replication | 186 | 62 | 8 | as R128, with 248 mobs | slice 5 |
| P256 pursuit | 192 | 64 | 8 | four sites, two players and 64 pursuers (48 + 16) at each, 66 in any interest; the edit burst on the pursuers' routes | slice 5 |
| L512 live | 380 | 124 | 8 | four sites, each with 2 players and 126 mobs (95 + 31), 128 in any interest | slice 5 |
| A2048 abstract | 1,536 | 512 | none | 16 hordes of 128 (96 + 32), out of every interest, beside L512 | slice 6 |

**Sites.** Interest is tested on each horizontal axis apart (`server/src/actors.rs#Interest`), so the sites are
separated by axis:
- The four sites' centres lie on a grid 200 m apart, so every pair differs by at least 200 m on at least one horizontal axis.
- Each site keeps its players and mobs within ±48 m of its centre on each horizontal axis.
- Two actors of one site are then at most 96 m apart on each axis, so every one of them is inside each of its site's players' interest.
- A player's ±96 m interest reaches at most 144 m from its site's centre, short of the 152 m where another site's nearest actor can stand.

**Dolls.** The bench's own actor is drawn as a doll too. So D128 and D256 on the bench are the crowd's mobs, one
crowd doll of the player's kind and the bench's own doll, 128 and 256 drawn in all. Server-told, the two dolls are
the two players.

The slice 2 bench draws D128 and D256 through the crowd, whose content gains a count per kind for this. By day and
at night, a glowstick and a flashlight are carried in view (call 3). Replication workloads are judged by the
busiest of eight concurrent full-view clients after settling.

## 1. told: more than 31 server zombies followed by two players, seen early on the demo [4]

Goal: two players can follow a horde of more than 31 server zombies and see every one of them, within the
downlink. The first demo comes as soon as that works, and 128 is the slice's scale gate.

### Done when
- **Tracer.** The clean and impaired demo servers run a horde set with at least 48 zombies within the sim's 16 m
  reach of the spawn. Two players following them see every one, and the owner has seen it in play. The tracer
  note and direction review follow.
- **Wire.** Module and scenario tests show the bounded policy:
  - the own actor and the K highest-priority others every tick;
  - every other told actor sent within 0.5 s;
  - overload handled by the approved policy, and counted.
- **Expiry and ordering.** Under the scripted trace DESIGN.md defines, no ghost outlives E_t (48 ticks, 1.6 s, by default) after its last heard word, and no living actor within the trace is expired. Every case of DESIGN.md's expiry tests passes:
  - a previously unheard update, sent before expiry and arriving after it, is dropped by the expiry horizon;
  - a word arriving after its actor's departure is dropped;
  - every repeat of a departure is lost;
  - a late repeat of a departure that does arrive carries its original tick, and removes neither a re-entered actor nor a new occupant;
  - 32 replacements the client never saw are taken as a new actor, also when the wrapped replacement is the first packet after complete silence: the old actor and its light are retired before incarnations are compared;
  - a freed slot is held back past E_t.

  Beyond the trace, the only effect is a counted pop.
- **Consumers.** Every consumer of the actors frame takes partial snapshots:
  - the client's receive path;
  - remotes;
  - placement judgement, conservative on incomplete or overloaded told sets;
  - the test view;
  - the replica's actor lights.

  Each has a regression test written before the sender changed.
- **Identity.** The server's actor handle is generational end to end (desk, hunt targets, wander streams), and the wire keeps the slot as its id.
- **Scale gate.** On the reference machine:
  - The measured world scenario runs R128, concentrated and spread. The busiest of eight concurrent full-view clients holds a steady downlink of at most 500 kbit/s, and tick CPU p99 is at most 8 ms.
  - The frame scenario holds D128, told by the server, by day.
  - D-CBCY4M2MH23FPM7A says 500, and `world.steady` holds the horde figure.

  If tick CPU at 128 fails before tiers, or the frame fails before crowd-draw, the slice closes on the tracer, the wire and the figures, so the frontier is not held. The failed gate moves by name and binds its new slice:
  - slice 5 reruns R128's tick;
  - after slice 2, the D128 server-told frame is rerun, at the latest as part of slice 8. The bench alone cannot close it.

### Steps
Each step is one task with its tests, in order.
1. **Measure first: extend the existing hunt, on today's sender.**
   - The scenario's `capacity.actors` rises to 136 (128 hunters and eight players).
   - After `stand8`, the desk spawns 32 hunters within the 16 m reach of the crowd while the players walk, despawns them, then spawns 128 the same way and despawns them at the end. Spawning at runtime keeps `world.mobs` out of the earlier phases and the control.
   - Report:
     - tick CPU p99 and p95;
     - active hunters and stalled mobs;
     - world-light floods, counted apart from light computations that reused the cached world light;
     - actors in interest against actors told a tick.
   - Add a phase of eight concurrent full-view (128/48 m) clients standing, and record the busiest connection after settling. The crowd's reduced-view figure stays as the control.
   - Amend D-CBCY4M2MH23FPM7A to 500 kbit/s at this step's start (B-2A7BOWBMRMBGMAOP). Record that the owner's edit-burst limit is applied by B-JSYFN2YQEJG2PN7A and B-JSKIPV35F4COEEVF, not here.
   - Run: `scenario-world`. This is the unchanged-sender baseline. The post-wire figures are step 6's.
2. **Handle and kind.**
   - The server keys actors, hunt targets, desk handles and wander streams by a generational handle (B-DB445PHF25GQVI2G; owner, 2026-12-08: before mobs churn). This runs on the defaults.
   - Gorehorn gains the hunt and sight content of call 2, once call 2 is answered. The 48-zombie demo does not need it.
3. **Consumers and wire, design first** (the wire's decision waits on call 4, whose answer sets expiry).
   - Make a decision record for the wire: parts of a tick, the class guarantees, the loss trace with E_t derived from it, departures, per-slot ordering with the expiry horizon, and the server's slot reuse bound.
   - Write regression tests for each consumer DESIGN.md lists, the replica's lights included.
   - While the server still sends one part, change:
     - the receive path;
     - `FrameActors` and the placement judgement;
     - the test view;
     - the replica's light membership and its bounded slot assignment, with slots sized apart from `MAX_ACTORS` (within the ABI's mask, or with the ABI changed).
4. **Sender and remotes.**
   - A static per-seat priority table over `capacity.actors`, and the byte budget a tick from content.
   - The actor table holds a freed slot back from reuse for more than E_t ticks, with its headroom stated in the footprint.
   - The client's remote table moves into the session block, sized from the actor capacity the announcement carries and indexed by id, with the per-slot watermarks beside it (B-YPZKNWQ6F4WOIWVI's remote half).
   - Remotes keep a silent actor until the decision's E_t in server ticks, then expire it and raise its watermark to the horizon, and snap a teleport (B-NOR756USZ5J22677).
5. **Demo.** A 48-zombie horde set on the clean and impaired demo servers, for the owner's play. This comes before the scale gate.
6. **Scale gate.** Run `scenario-world` with R128, concentrated and spread, and the frame scenario with D128 told by the server.

## 2. crowd-draw: the approved mix drawn within the actors' share [1]

Goal: 256 actors of the approved mix, drawn and posed on the reference machine within the 4 ms GPU share and the
3 ms actors-pump, by day and at night.

Done when:
- **Frame.** D256 holds the actors' GPU share and every frame limit on the bench, by day and at night with a glowstick and a flashlight carried in view, its counts checked as drawn.
- **Pump.** The pump spikes at 256 are explained or bounded (B-Y2USTBOURUFGQ3NX).
- **Comparison.** The comparable bogling bench is kept as it is. Moving D-NDLPFZEBKPAENHEZ's reference is the owner's call.
- **Moved gate.** If slice 1 moved its D128 server-told gate here, that frame is rerun on the merged code once both have landed.

Steps:
1. The crowd's content gains a count per kind. Measure D128 and D256. Other rungs run only when they answer a named blocker.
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
- **Tick.** With L512, the measured world scenario holds tick CPU p99 at most 8 ms.
- **Reduced tier.**
  - A reduced-tier mob moves beyond the 16 m reach instead of freezing, on column-top candidates.
  - Every promotion to the full tier passes DESIGN.md's verification: support and body clearance against held blocks. A module test covers a top over a cave, a non-solid opaque top, and a gap too low for gorehorn. The scenario counts promotions that were moved or held back.
- **Determinism.** Tiers and staggering follow tick, id and position only, and replay identically on the same build.
- **Perception.** Perception is staggered or cached (B-YHZKS4NJBEIHOW4T).
- **Pursuit at scale.** P256 holds the tick (criterion 2's scale).
  - Its edit burst reuses the roof phase's edit volume and cadence, but lays walls across the pursuers' active routes, not above the followed chunks.
  - The run shows that route rebuilds occurred.
- **Downlink at scale.** With R256, concentrated and spread, the busiest of eight concurrent full-view clients holds 500 kbit/s (criterion 4's scale).
- **Moved gate.** If slice 1 moved its R128 tick gate here, R128 is rerun too.

## 6. hordes: unwatched regions stay alive [3]

Goal: actors outside every player's volume fold into abstract regional hordes that keep moving, and unfold under
the approved catch-up policy when a player comes near.

Done when:
- **Policy.** The catch-up policy is the owner's (call 5). Its pieces are:
  - a reference position: where the horde's abstract motion puts it at the unfold tick;
  - an observation boundary;
  - legality, always required:
    - verified support and body clearance against held blocks (DESIGN.md's ground rule), with column tops as candidates only;
    - outside every player's observation;
    - a member whose candidate cannot yet be verified stays pending;
  - a deterministic admission order;
  - a displacement that widens after a set time;
  - indefinite deferral when no legal place or capacity exists, with pending members and their ages counted;
  - the count conserved across pending unfolds and restarts.
- **Scenario tests.** Fold a horde, move it with no player near, and unfold it under that policy, including:
  - with no legal ground near the reference position;
  - with two players approaching from opposite sides;
  - with the live table full.
- **Save.** Abstract hordes and pending unfolds are in the save image and survive a restart (D-REPCQO4RHZF3I3F3's rule extended).
- **Seeding.** Seeded hordes are placed from content at world creation.
- **Tick.** The tick holds with A2048 beside L512.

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
- **Frame.** On the reference machine, the frame scenario holds criterion 1 with D256 told by the server and in view, by day and at night with a glowstick and a flashlight. It also holds D128 server-told, if that gate was moved and not yet closed.
- **Play.** Two clients play against a horde at night, with tiers and abstract hordes beyond.
- **Figures.** Slices 5 and 6's figures still hold on the merged code.
- **Owner.** The owner has played it with a second player, and the numbers are recorded.

A join into a scene of players already standing (B-6PXRH67DW35AI4PP) is measured only if play exposes a join
blocker.

## Owner calls

Each call has a recommended default first, and each says what waits on it. The criteria in STATE.md are
provisional on these.

**Settled, for the record.** Criterion 1's "instanced GPU skinning" was reworded to D-BRIC4XEFD4VCJ7SO's instanced
rigid bones, which that decision specifies.

**Confirmations,** which need only a yes:
- **C2. Hordes move on an empty server.** *Default:* deadvox's abstract hordes move while a server runs, with or without players, and never while it is stopped. D-ACRGUUGY43XFEXGW settles the clock. D-JVZKFAZKHJMQBQBJ lets hordes move on an empty server but does not require it, so requiring it is the proposed deadvox behaviour. *Gates:* slice 6.
- **C3. Horde records the prediction verdict only.** Building it is a later unit. The original milestone criterion asks only to decide from measurements whether prediction widens, and the owner's ruling of 2026-12-04 left only that to horde.

**Calls.**
1. **Scale targets.** *Default:* 256 in view, 512 live and 2,048 abstract, as proposed targets and not measured capacity. *Why:* 256 is the most the single-kind GPU share held, and is "hundreds". 512 leaves the tiers room beyond view, and abstract hordes are records. *Gates:* the judged runs of slices 2, 5 and 6, not their building.
2. **The workload behind the counts.** *Default:* the workload table at the top of this plan.
   - About three zombie_1 to every gorehorn, the players' dolls counted in view.
   - Concentration and spread apply to replication only. Pursuit and live workloads are distributed over four sites, so no interest holds more than 256.
   - Gorehorn becomes the second hunter, with this content:
     - sight: 16 m, 90°;
     - hunt: give up after 8 s;
     - wander: 0.5 m/s, 3 to 6 s pauses, 8 m radius;
     - its chase at its walk speed of 1.4 m/s.

   *Why:*
   - Zombies are deadvox's horde, and the doll is the costliest mesh, so a mix without it flatters the draw.
   - Gorehorn is a slower, larger walker in the pinned bestiary: a second body class, which also tests routes per body.
   - Only hunters can be spawned by the desk today, so the second kind needs hunt and sight content.

   *Alternative:* a zombie-only horde, with the mix left to survival-loop's content. *Gates:* the same judged runs as call 1, and gorehorn's content in slice 1, step 2.
3. **The night workload.** *Default:* judged by day and at night with a glowstick and a flashlight carried in view, not eight beams. *Why:* `frame-beams` already has its own exception round, and crowded light per fragment is the risk night's tracer named. *Gates:* slices 2 and 8's judged runs.
4. **Refresh and overload.** *Default:*
   - The own actor, and the 16 highest-priority others, every tick.
   - Every other told actor at least every 0.5 s.
   - When that does not fit 500 kbit/s, the lowest-priority actors leave the told set, told as departures and counted, so no told actor ages past 0.5 s and the client can expire by it.
   - Expiry follows from it: a client drops an actor unheard for E_t = (L + 1) × 15 + 3 ticks, which is 48 ticks (1.6 s) with L = 2 consecutive losses covered.

   The expiry horizon and the slot reuse bound (DESIGN.md) are engineering requirements, not choices asked here.

   *Alternative:* every told actor ages evenly past 0.5 s under overload. That changes the expiry contract too: E_t must then grow with the overload, or living actors are expired.

   *Why:* a hard ceiling keeps expiry fixed and sound, and the farthest actors are the ones a player misses least. At about 400 actors at the floor, 256 fits either way.

   *Gates:* slice 1, step 3's wire decision.
5. **Catch-up when its aims conflict.** *Default:*
   - **Legality, always required.**
     - **Verified placement.** A member is placed only where solid support and room for its whole body have been checked against held blocks. Column tops only propose candidates, and a member whose candidate cannot yet be verified stays pending.
     - **Unobserved.** A member is placed only outside every player's observation. Observation means inside a player's horizontal field of view with its margin, and in line of sight from the eye, so visible terrain beyond the interest edge does not forbid every place behind a ridge or a wall.
   - **Within legality:**
     - members are placed within 8 m of the reference position, in a deterministic order (by id);
     - after 10 s pending, the permitted displacement widens to 32 m, each such placement counted as an exception;
     - if no legal ground or no live capacity exists even then, the members are deferred indefinitely, staying abstract, with pending members and their ages counted;
     - the count is never dropped.

   *Why:* a zombie appearing in sight, or inside a wall, breaks the game. A late or displaced one is only counted. Waiting forever is honest where the world gives no place.

   *Alternatives:*
   - after a cap, place members in view at the observation edge;
   - permit provisional, unverified placement on column tops. This would need criterion 3 amended, since a top can sit over a cave or under a ledge too low for the body.

   *Gates:* slice 6's design.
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
