# horde: slices

Each slice can ship on its own. Frontier slices are tracers: narrow scope, full quality, played on the demo
servers as soon as they change what can be seen (AGENTS.md's Drive). Brackets name the milestone criteria a slice
proves: 1 in view, 2 pathing, 3 tiers and catch-up, 4 priorities and the prediction verdict. Every measured claim
is a bare `mise run deploy <unit> <run>` on the reference machine, using the smallest run that answers it. The
reference machine's lock is one serial queue: slices may be built side by side, but their runs there take turns.

**Order.** The frontier has two slots (owner, 2026-12-18), each with one slice active at a time, taken in this
order as their dependencies allow: 1 told, 3 flow, 4 ladder, 5 tiers, 5b bashing, 6 hordes, 8 horde-night; a blocked one may
be suspended. Ladder runs beside flow: it builds on flow's merged graph and pursuit, not on the pack. The depth slot runs 2 crowd-draw from the start, then 7 widen once
slice 1 has merged. Depth work runs alongside the frontier.

| # | Slice | Slot | After | Criteria | Absorbs |
|---|---|---|---|---|---|
| 1 | told | frontier | shared-world's zombie | 4 at 128 | B-AKJYSKDQR6PKSYQO (replication), B-2A7BOWBMRMBGMAOP (steady budget), B-DB445PHF25GQVI2G, B-YPZKNWQ6F4WOIWVI (remote table half), B-NOR756USZ5J22677 |
| 2 | crowd-draw | depth | none | 1 on the bench | B-H4A3HQP4RZLBSDJG, B-YQYKVBXID4UQALRM, B-Y2USTBOURUFGQ3NX |
| 3 | flow | frontier | 1's merged wire and tracer | 2 (walls, whole-block stairs), small pack | none (stair blocks moved to B-M2JZ2DIJE4SPQOWB) |
| 4 | ladder | frontier | 3's merged graph and pursuit (1a to 4a-i, met) | 2 (no pursuer up a ladder) | none |
| 5 | tiers | frontier | 4 | 3 (tiers); 2 (the straight walk); 2 and 4 at scale | B-AKJYSKDQR6PKSYQO (stepping) |
| 5b | bashing | frontier | 5 | 2 (what blocks it) | none |
| 6 | hordes | frontier | 5b | 3 (abstract, catch-up) | none |
| 7 | widen | depth | 1 | 4 (verdict) | none |
| 8 | horde-night | frontier | all | 1 in play, all together | none |

**Ladder.** The milestone's player-visible rungs, the critical path to the next playable (AGENTS.md's Drive). The
frontier takes the first unfinished, approved frontier rung in this order whose dependencies are met, never depth
work or a gate that only measures, and skips blocked rungs in the same pass. Navigation waits only for told's merged
wire and tracer, not its scale gate, and told's step 6 does not wait on impaired-own-feel (the owner, 2026-12-16,
drive-calls/2026-12-16-goal-alignment). The lead updates each rung's state as its units move.

| Rung | Slices | Slot | After | State (2026-12-26) |
|---|---|---|---|---|
| 1. Replication: two players follow a horde of more than 31 zombies and see them all | 1 told | frontier | none | done, 2026-12-21: tracer played and passed (8ebe72a6); wire, expiry, consumers and identity merged (steps 1 to 5); step 6b merged (f5190562): the D128 server-told frame holds every budget on the reference machine, all 128 drawn through the measured window; step 6a, R128, merged (a4c0d6e7): the downlink held at 295 kbit/s concentrated and 296 spread (of 500, `world.steady`'s horde figures), the spread horde is load-only (owner, 2026-12-17), and the concentrated tick, 18.9 ms p99, moved to slice 5. On the current defaults (BBR, the tick sent first, the final spread placement) the reference machine's `scenario-world` runs of 2026-12-18 hold it at 296 kbit/s concentrated and 302 spread (told's Evidence; review 69), so the gate is met; on the ladder's 66 B actors header it holds at 303 kbit/s concentrated and 309 spread (2026-12-19). `dp dig U-O6ZRFZEWIYDI3LLB` holds the slice's Evidence |
| 2. Drawing: 256 actors drawn within the frame (254 zombies, two dolls) | 2 crowd-draw | depth | none | done, 2026-12-22: the bench holds 256 drawn by day and at night (7124927f10; actors 1.28 and 1.30 of 4 ms), the owner judged the distance levels and the held far poses fine, and a base client draws all 48 zombies of a demo-horde server, a server past its most refused at join (D-PAK4L33SHA4XJCYR). That crowd stands far off. With half of it within 20 m of the eye (task/near-crowd, 1643a26c) the actors take 3.67 of the 4 ms by day and 3.61 at night, and every limit holds. The owner made that near density the horde to hold to (D-VP6ESNZQGZGOZOFU). With the player's beam on it at night the actors take 4.95 of the 4 ms, and since task/lit-draw (c7179537) 3.77, on flat ground. On ground that steps by half a metre they took 4.73, and since shadows on them are walked limb by limb (2a5f722e8) 3.07 with one flashlight and 3.68 with eight. The ground itself still takes 18 to 21 of its 7 ms under eight flashlights; that is not solved. `dp dig U-OU57ZJ47QSKW2V25` holds the slice's Evidence |
| 3. Navigation: a pack finds its way around walls and up stairs, and no zombie follows a player up a ladder | 3 flow, then 4 ladder | frontier | 1's merged wire and tracer (met) | done, 2026-12-22, and since e1d827614 no longer what the horde does: its zombie walks straight (rung 4; D-4CAVBY52XNUR55NB), and finding a way stays for a kind whose content asks for it. As it was built: 1a (the module), 1b (pursuit with the real body and corner anchors) and 1c (the tracer's demo: a zombie follows through a real doorway, content set `demo-doorway`) merged, and the owner played 1c credible on the clean and impaired links (drive-calls/2026-12-17-review-63), as staged; 1d (hearing) merged: a hunter that lost sight follows its target's steps, and a wandering zombie on ground already routed wakes on steps, its radii the owner's to tune in play; whole-block stairs (step 2) merged (9d450b1f); stair blocks left the milestone for B-M2JZ2DIJE4SPQOWB (owner, 2026-12-17, defer); replanning (4a-i) merged at 5103a749, proved in an isolated Arena course; the pack (4b, squeeze) merged at c8e59645 and the owner played `demo-pack` clean and impaired as described (play/demo-pack, 2026-12-18), and flow closed at a91648ee, its courses proving pursuit as the criterion has it; the ladder (slice 4) merged at c006e6b0 and 41299d9e: generated shafts, predicted climbing, and a pursuer that cannot climb staying below; the owner played it on both links and approved its look (ladder-play, 2026-12-21). `dp dig U-XWPI4BZZ2RW5YX6D` holds that slice's Evidence. Named follow-ups: cold-start pursuit (done, 68d6945e: `server/src/sim/doorway.rs` has a zombie that loses its player before its first route reach the place it remembers) and the horde's tick at 32 and 128 hunters (within the budget since slice 5's cuts: 1.9 and 2.6 of 8 ms) |
| 4. Activity tiers: 512 live, mobs moving beyond the players' ground | 5 tiers | frontier | 3 (met) | done, 2026-12-26: the design is on main, and so are its first two cuts, goal lookups and the short flood of light (48ed3df9). Steps on less held ground are on main too (4e27c976): no zombie near a player freezes once the ground its own step reads is there. A mob looks for players every fourth tick (61a20025). Routes stop at their followers (f6035526); graphs are built by the column (68d6945e). The tier for mobs beyond the players' ground is on main (4befeedf): they walk, go over edges and fall, the owner has seen a far crowd do it, and L512 holds on the reference machine (2.2 of 8 ms, the tier 0.33 of 1). A kind's spacing no longer needs routes (d5c82170). P256 with its edit burst holds the tick (a48e9dac, 5.6 of 8 ms), and a far hunter slides along a wall as a near one does (f4c09a35). The horde's zombie finds no routes and walks straight (D-4CAVBY52XNUR55NB), and steps sideways only to a door it is stopped beside (D-DWQJH3EAM7R2VTTS); both are on main (e1d827614), and the owner has played them. How many hunters the walls of P256's burst stop is reported and no longer asked for (the owner, 2026-12-25). The last gates are on main and hold with the straight walk (becfb54cc): L512 at its full load 2.1 of 8 ms, R256 425 kbit/s of 500 gathered and 382 spread. A zombie told of twice a second is drawn walking evenly between its words (b9d4e3869). The crowd round a player settles instead of trembling, and keeps its distance on the move, on main too (4df195f02; P256 4.4 of 8 ms). The whole load scenario passed on 318951ee5: P256 4.35 of 8 ms, L512 2.0. `dp dig U-QQ76ELLU6Y3NYRXD` holds the slice's Evidence |
| 5. Bashing: a wall between you and the horde breaks block by block | 5b bashing | frontier | 4 | done, 2026-12-26: the first version is on main (5008a668, 6e9b8bae0, b5be9a6fd, 131820b71): blocks have a toughness, zombies hit what holds them up, clients see the swings, and a zombie over or under its place breaks the floor or ceiling between. Its gate holds on the reference machine: 256 zombies at walls take 5.44 of 8 ms, the besieged download 430 of 500 kbit/s; no zombie was over or under its place in it, so what that costs in a horde is not measured. A damaged block cracks in three stages (122513603, dbffe653e), a wall of 64 of them at 3.7 of the ground's 7 ms. The owner has played it and taken the swings and the cracks as they are. By their word brick, concrete and stone now hold against an ordinary zombie and wood gives way, on main (ed42605da; 256 zombies at wood take 5.63 of 8 ms). The whole load scenario passed with it (318951ee5). The owner has looked at it on its stage and finds the walls right (2026-12-26). `dp dig U-X66PFEM7EX3253ZX` holds the slice's Evidence |
| 6. Hordes in content: seeded regional hordes that live on unwatched and unfold out of sight | 6 hordes | frontier | 5 | done, 2026-12-26: designed, reviewed and answered by the owner on 2026-12-25. Its step 1a, the table and where hordes begin, is on main (48567f3ce), and so are coming out (d1cab222d), the first a player sees of it, folding back (ce67c916c) and travel (8b04dbba3). The owner has met a horde, left it, come back and seen one pass, and it feels right (2026-12-26). Hordes on the new ground are task/hordes-on-facets, under slice/faceted-ground. The gate is met (318951ee5): a full server holds its tick with 2,048 zombies in hordes. Told step 5's 48-zombie `demo-horde` set is a demo, not this rung. `dp dig U-3UATDDE67HY2ODG7` holds the slice's Evidence |
| 7. Horde night: two players against a horde at night | 8 horde-night | frontier | all; 7 widen's prediction verdict (depth); 2's lit case on rough ground | in execute since 2026-12-26 (slice/horde-night): a night to play is on main (20fad1144, the set `demo-horde-night`); the frame of a horde the server tells holds every limit in the near framing (5fc980b6a), and is in the load scenario since 9ef265077; a horde at arm's length by night takes 3.09 of the actors' 4 ms with the new zombie, and is the scenario's last part (d8aeb9d69). What is left is the owner's night with a second player. Widen is done: no client predicts (D-RCY6ZJRXVPRCO5TQ), and slice/told-close (U-MGERTPVVG3WULZQS) tells close hunters more often and players first |

**Workloads.** The owner's call 2 made them zombie-only: every mob is zombie_1, and the players' dolls are counted
in view.
- Concentration and spread apply to the replication workloads only.
- The tick workloads are distributed, so that no player's interest holds more than 256 actors.
- "Interest" counts players too.

| Workload | zombie_1 | Players (dolls) | Placement | Judged in |
|---|---|---|---|---|
| D128 in view | 126 | 2 | framed in one client's view | slice 2 (bench), slice 1's gate (server-told) |
| D256 in view | 254 | 2 | framed in one client's view | slice 2 (bench), slice 8 (server-told) |
| R128 replication | 120 | 8 | concentrated: all 120 mobs within 16 m of player A, the seven others within A's interest; spread: the 120 mobs placed cell by cell through A's interest, evenness not judged | slice 1's gate |
| R256 replication | 248 | 8 | concentrated: all 248 mobs within 16 m of player A, the seven others within A's interest; spread: the 248 mobs placed cell by cell through A's interest and the evenness of that placement proved, which R128's load-only ruling (owner, 2026-12-17) does not relax here without a ruling of its own | slice 5 |
| P256 pursuit | 256 | 8 | four sites, two players and 64 pursuers at each, 66 in any interest; the edit burst lays walls in the hunters' way | slice 5 |
| L512 live | 504 | 8 | four sites, each with 2 players and 126 mobs, 128 in any interest | slice 5 |
| A2048 abstract | 2,048 | none | 16 hordes of 128, out of every interest, beside L512 | slice 6 |

**Sites.** Interest is tested on each axis apart, height among them (`server/src/actors.rs#Interest`). The sites are
separated on the ground, for an interest of 96 m each way:
- The four sites' centres lie on a grid 200 m apart, so every pair differs by at least 200 m on at least one horizontal axis.
- Each site keeps its players and mobs within ±48 m of its centre on each horizontal axis.
- Two actors of one site are then at most 96 m apart on each axis, so every one of them is inside each of its site's players' interest.
- A player's ±96 m interest reaches at most 144 m from its site's centre, short of the 152 m where another site's nearest actor can stand.
- Height is not in this proof. Interest reaches 48 m up and down, so each run asserts the number of actors in every player's interest, and a world whose ground breaks it is no workload.
- When interest follows each session's view distance (task/interest-view), the seats of P256 and L512 declare the reach they are run at, and the grid's spacing becomes that reach and 104 m more: 200 m at 96, 232 m at 128. The counts stay the owner's.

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
  - overload handled by the owner's policy (call 4: the lowest-priority actors leave the told set), and counted.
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
     - active hunters, and mobs that wait for their ground apart from those not wanted;
     - world-light floods, counted apart from light computations that reused the cached world light;
     - actors in interest against actors told a tick.
   - Add a phase of eight concurrent full-view (128/48 m) clients standing, and record the busiest connection after settling. The crowd's reduced-view figure stays as the control.
   - Amend D-CBCY4M2MH23FPM7A to 500 kbit/s at this step's start (B-2A7BOWBMRMBGMAOP). Record that the owner's edit-burst limit is applied by B-2A7BOWBMRMBGMAOP's edit-burst criterion, not here.
   - Run: `scenario-world`. This is the unchanged-sender baseline. The post-wire figures are step 6's.
2. **Handle.** The server keys actors, hunt targets, desk handles and wander streams by a generational handle (B-DB445PHF25GQVI2G; owner, 2026-12-08: before mobs churn). The workloads are zombie-only (call 2), so no second kind gains hunt content.
3. **Consumers and wire, design first** (call 4's answer, the lowest-priority actors leaving the told set, sets expiry).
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

## 2. crowd-draw: the zombie-only crowd drawn within the actors' share [1]

Goal: 256 actors of the zombie-only workload, drawn and posed on the reference machine within the 4 ms GPU share and the
3 ms actors-pump, by day and at night.

Done when:
- **Frame.** D256 holds the actors' GPU share and every frame limit on the bench, by day and at night with a glowstick and a flashlight carried in view, its counts checked as drawn.
- **Pump.** The pump spikes at 256 are explained or bounded (B-Y2USTBOURUFGQ3NX).
- **Comparison.** The bogling bench keeps its scenario, population, camera and timing, with its pre-LOD and post-LOD geometry baselines recorded apart (D-SMS3YQGY5HXLLELU). Moving D-NDLPFZEBKPAENHEZ's reference is the owner's call.
- **Moved gate.** If slice 1 moved its D128 server-told gate here, that frame is rerun on the merged code once both have landed.

Steps:
1. The crowd's content gains a count per kind. Measure D128 and D256. Other rungs run only when they answer a named blocker.
2. Mesh LOD by distance, derived deterministically from the pinned meshes (B-H4A3HQP4RZLBSDJG's candidates, biggest first).
3. Composer LOD: far actors posed every k frames, each on a stable phase taken on entering the far population (after its immediate first pose), with B-YQYKVBXID4UQALRM's cycle cuts.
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
- **Replanning.** An edit that closes the route is replanned.
- **Separation.** Soft separation in steering, with no hard collision between actors (call 9). Of a pack of eight, no two pursuers' centres come closer than a content minimum for more than a stated share of ticks, outside a door zone fixed around a one-lane passage, where the one bound for it moves by its own wish (owner, drive-calls/separation-criterion; flow's success criteria state the rule).
- **Data.** The walkability graph and the flow fields per remembered goal place and body class, shared by the pursuers of one goal from a bounded pool, are derived and server-only, sized at freeze and allocation-free in steady ticks. The graph leaves room for an edge that weighs a bash, for a kind that routes (D-3SOHCVQ423MB7P2D), and for ground that zombie corpses make (B-RMV4ODXLXYLFTNGH).
- **Play.** The demo has a walled and stepped course of whole-block steps for the owner's play.

The scaling gate is slice 5's, and so are regions and portals (owner, drive-calls/2026-12-17-flow-regions, slice-5:
they ship with their first consumer there). Stair blocks (call 6) left this slice and the milestone for B-M2JZ2DIJE4SPQOWB, their
own slice with ramps (owner, drive-calls/2026-12-17-stair-blocks: defer).

## 4. ladder: a ladder players climb and zombies cannot [2]

Goal: a player climbs a ladder, and zombie_1, which climbs neither ladders nor walls (call 7, D-5QXBUJ72AO4XZ4JQ),
does not follow, under the same rules for players and mobs: climbing is a body ability in content.

Done when:
- A ladder block from content is climbable by a body with the climbing ability, and a player climbs it with their own prediction holding.
- zombie_1's body cannot climb, so a pursuer whose player climbed a ladder stays below.
- The climb movement mode takes the spare value of the mode's two wire bits (D-WVI7RZ4E2DOVIKAN amended). Climb edges per body class left the slice (owner, 2026-12-18) for B-LONXPTJ2CS4VMFVE.

Settled by the owner: zombie_1 climbs neither ladders nor walls, and players climb ladders (the original scope).
The wall-climbing test kind the plan promised is dropped (owner, 2026-12-16, drive-calls/2026-12-16-followups,
horde-ladder-slice = drop-test): this slice tests that players climb and zombies cannot follow, and builds no wall
climbing, since no kind climbs walls until vaulting comes (B-5KNTTHYPVXJ4CNQU).

## 5. tiers: 512 live actors within the tick, and the scale gates [3; 2, 4 at scale]

Goal: actors near a player step fully, and those beyond step reduced and staggered, so 512 live actors of the
zombie-only workload fit the 8 ms tick.

Done when:
- **Tick.** With L512, the measured world scenario holds tick CPU p99 at most 8 ms.
- **Reduced tier.**
  - A reduced-tier mob moves beyond the 16 m reach instead of freezing, on ground read from the world itself (the owner, 2026-12-22, horde-tick; column tops, planned first, know no interior).
  - Every promotion to the full tier passes DESIGN.md's verification: support and body clearance against held blocks. A module test covers a top over a cave, a non-solid opaque top, and a gap too low for zombie_1's body. The scenario counts promotions that were moved or held back.
- **Determinism.** Tiers and staggering follow tick, id and position only, and replay identically on the same build.
- **Perception.** Perception is staggered or cached, staggered since 61a20025.
- **The straight walk.** The horde's zombie finds no routes; it walks straight, slides along what blocks it and goes over edges, near players and far from them (criterion 2; D-4CAVBY52XNUR55NB).
- **Pursuit at scale.** P256 holds the tick (criterion 2's scale).
  - Its edit burst reuses the roof phase's edit volume and cadence, but lays walls in the hunters' way, not above the followed chunks.
  - At least 200 of the 256 hunt on average before, during and after the burst, and the run says where every one stands. How many the new walls stop is reported and not asked for ("drop this requirement; there is no minimum or maximum", the owner, 2026-12-25).
- **Downlink at scale.** With R256, concentrated and spread, the busiest of eight concurrent full-view clients holds 500 kbit/s (criterion 4's scale).
- **Moved gate.** If slice 1 moved its R128 tick gate here, R128 is rerun too.

### Dropped: regions in the graph and a build's region prepass
Dropped on 2026-12-23 with the routes they were for (D-4CAVBY52XNUR55NB), after a prototype priced them as not worth building (slice/tiers, step 5b). What follows binds nobody; it is the starting design should a kind that routes ever need them.

Left out for good by the owner's word of 2026-12-25 (`regions-again` = `leave-out`, drive-calls/2026-12-25-horde-open). It settles the `build` they had answered on the regions sheet itself (drive-calls/2026-12-23-regions), minutes after ruling that the horde does not route.

Flow planned these as its steps 4a-ii and 4a-iii; the owner moved them here (drive-calls/2026-12-17-flow-regions,
slice-5), so that they ship with their first consumer and are designed for its shape. The text below is flow's plan
as carried, at 2592b966: "4a-i", "the 4a-i course", "this plan" and `flow/PLAN.md` mean flow's
(`.work/slice/U-XFKJDTOISW6S4YUI-flow/PLAN.md`, step 4a); "for slice 5's counters to ask for" means this slice's.
It is a starting design, re-planned with the consumer when this slice is planned, and the two open findings are
resolved before either step starts. Relative effort as flow estimated it, flow's 4a-i as 1: 4a-ii about 1.1, 4a-iii
about 1.6; 4a-ii does not merge without 4a-iii.

*Open findings before 4a-ii starts* (the plan's verification, word for word; its `flow/PLAN.md` lines are at
0fa9d128).
- **High — negative reachability.** `flow/PLAN.md:411–430,470–480`; `routes.rs:502–535,810–845`. The new position
  and invalidation tests address movement, but `find_cell` can substitute a lower or neighbouring cell when the actual
  graph is missing. Also, a dirty slot’s cohort can include followers whose current goal differs from the build’s
  goal. Refuse only unambiguous placements, and never cache a refusal for a different goal. Test both cases.
- **Medium — budget and footprint.** `flow/PLAN.md:364–383,445–467`. Sizing and reset tests are corrected. Equal
  time per paid unit does not establish that a prepaid atomic pass fits its execution tick: that tick can also spend
  nearly its full budget elsewhere. The proposed timing also uses the measuring host rather than the reference
  machine required by `AGENTS.md`.

- [ ] 4a-ii. **Regions in the graph.**
  - *What a region is.* The cells of one place joined by edges legal both ways inside that place. Every other edge,
    a one-way edge inside a place or any edge to another place (across a face or a chunk layer), is a portal: a
    directed link between regions. Why per place and from the graph's own edges: an edit already rebuilds a place's
    graph whole (`routes.rs:559-576`), so its labels are rebuilt with it and need no invalidation of their own; and a
    neighbour's labels never change with this place's, since no label reads across a face.
  - *Portals are edges, not a table.* A portal's ends are read through the cells' edges and their places' labels when
    a prepass crosses it. Why: a table of distinct region links has no tight bound (up to 8 edges a cell, 8,192 for
    a saturated place, about 16 MB a class at 1,000 places), would go stale whenever either side's place rebuilt, and
    cross-face links would need the neighbour's graph built, which graphs on demand do not promise. Reading them
    through edges inherits the edges' own invalidation (`edit_region`, a place's reuse), which review 62 proved.
  - *Per place, beside the cells, in `GraphPool`:*
    - a label per cell slot (u16, same index as the cell slab), the region numbered 0.. in the order of each region's
      first cell;
    - the region count (u16);
    - the boundary list (u16 cell indices, at most `cells_per_place`): the cells a portal can end in, grouped by
      region, with each region's start (u16, `cells_per_place + 1` of them). A cell is listed when it is on a column
      at the place's edge (x or z 0 or 15: an edge from a neighbouring place ends there), or rests where an edge from
      the chunk layer under or over can end, or receives a one-way edge from another region of its own place.
    - The rest band comes from the transition's contract (`graph.rs:350-395`), not from the step: an edge drops at
      most `drop_layers` in all (checked at its end), but its rise is held only per sample, each sample's lift within
      `step_height`. So its total rise is at most `rise_cap_layers` = ceil(diagonal samples × step_height /
      VOXEL_METRES), 6 × 0.6 m / 0.5 m rounded up to 8 for zombie_1, and a cell is listed when its rest is below
      `rise_cap_layers` (an edge up from the layer under) or at least `EDGE - drop_layers` (an edge down from the
      layer over). The rule is conservative: a listed cell no portal ends in costs a read, never a missed region.
    - Why a boundary list, and what it is not: the prepass walks a region's cells through it, grouped by region, so
      it is the iteration order the labels alone do not give. Its saving over listing every cell is an estimate,
      unmeasured, and may be none: with the band above, 11 of zombie_1's 16 rests are listed (below 8, and 13 to 15 for its 3 drop layers), and every floor cell of
      the Arena (rest 1) is. The price test prints the listed share of its generated chunks.
  - *Bounds, in `NavSizing`:* regions per place ≤ cells per place (a region is named by its first cell), so the slabs
    are `cells_per_place × 2` B of labels, `cells_per_place × 2` B of boundary, `(cells_per_place + 1) × 2` B of
    starts and 2 B of count a place: 6,148 B for zombie_1 (1,024 cells), against the graph's 10,520 B. `Slot` grows
    with `paid` widened to u16 (below), by its padding or by two bytes a place; the sizing test takes `size_of::<Slot>`
    as built, not as planned. At the demo's 1,000 places that is about 6.1 MB a class more, the footprint going from
    16.2 to about 22.3 MB: an estimate from the slab sizes, which the footprint test measures. Refused at load: a
    class whose `cells_per_place` passes u16 (a const assertion, since `EDGE` 16 and at most 8 levels give 2,048).
  - *How labels are made.* After a place's last edge is tested, the slot enters a labelling phase, paid in full
    before it runs, as a graph step is (`graph.rs:205-216`), at `REGION_UNIT_PER_CELL` = 8 units a cell (a tuning
    weight like `GRAPH_UNIT`: about a relaxation's work per direction read; priced by hand by extending
    `nav::tests::price`): union-find in the label slab itself (each root linked to the smaller, in column, level and
    direction order, the four forward directions only, so each pair is read once), one pass that renumbers to dense
    labels in first-cell order (a parent's index is never above its child's, so one ordered pass suffices), one that
    marks the boundary (bit 15 of the label while it runs) and a counting sort into the list. The slot is `Built` only
    after it, so every built graph has its regions. `Slot::paid` widens to u16 (16,384 units at most).
  - *Atomic or resumable, measured first.* Prepaying its units keeps a tick's paid work within the budget, but not
    its time. The first change of 4a-ii is the price test's timing of the saturated fixture's labelling (1,024 cells)
    beside a graph build's edge tests, as time per paid unit, on the build host and once on the measuring host. The
    pass runs atomically if its time per unit is no more than the edge tests'; the budget's units then still mean
    comparable time. If it is more, labelling resumes by a cursor in the slot (column and pass), paid a column at a
    time, and the plan's figures are revised before the rest is written. Unmeasured until then.
  - Module tests (`nav/tests/regions.rs`), each named for the fault it tells apart:
    - two-way edges join: a wall across a place splits its floor into two regions and a two-voxel gap in it joins
      them (counts 2 and 1, labels either side differing and equal); fails if a two-way in-place edge is not joined;
    - one-way edges do not: a ledge two blocks up within the drop limit, ledge and floor two regions, the floor's
      cells under the drop on the boundary list; fails if the drop joins them;
    - cross-place edges do not: a floor in a U across a face, place A's two arms joined only through place B: A has
      two regions and B one; fails if a label reads across a face;
    - pillars over nothing, each its own region: the counts and the starts hold several regions a place;
    - the rest band holds the contract: over every fixture of `nav/tests/proof.rs`, the chunk-layer fixtures and the
      generated chunks of `price.rs`, no admitted edge rises more than `rise_cap_layers` or drops more than
      `drop_layers`, and on a whole-block staircase climbing through a chunk layer's top and a ledge dropping
      through its bottom, edges cross into the layer over and under (asserted present), each ending in a listed
      cell; fails if the band is narrower than the contract or the fixtures cross no chunk layer;
    - boundary completeness, over the same fixtures: every edge whose ends are in different regions or places ends
      in a listed cell; fails if the band or the edge columns are too narrow;
    - labels the same on every run and over budget splits of 1, 7, 500 and u32::MAX, and no call spending past its
      budget;
    - sizing: the saturated fixture (`nav/tests/sizing.rs`) labels four regions a place and its allocated bytes,
      regions and the built `Slot` included, equal `NavSizing`'s, class by class and for eight classes; the
      footprint test prints the new figure.
  - Evidence: the tests; the labelling timing beside the edge tests'; the footprint at the demo's defaults; the price
    test's units a labelled cell and listed share.
- [ ] 4a-iii. **A build's region prepass.**
  - *What it does.* A build, once its goal's graph is built and the goal cell found, and before it seeds the bucket
    queue, walks the regions backwards from the goal's region over portals inside its box: for each visited region,
    each of its boundary cells, each direction, the predecessor column's cells in the three chunk layers whose edge
    ends in that cell (the read `read_predecessors` makes, `field.rs:382-431`); a predecessor in another region not yet
    visited is queued. Graphs it needs are built on demand, as the field's are, so a cold build pays for them once.
  - *What it is for, in 4a.* It answers whether the build's cohort can reach the goal before any cell is relaxed.
    Routing does not know where a pursuer stands today: `Pursuer.place` is its target's remembered place
    (`routes.rs:162-176`, `381-402`), and `Want` carries no position of the mob's own (`sim.rs:659-666`). So `Want`
    gains `at`, the mob's own position, which `step_navigation` passes from its actor, and each cohort member's own
    cell is found from it as `heading` finds it (`routes.rs:412-424`).
  - *When a build ends unreachable.* Only when every cohort member is positively placed: its `at` falls in a cell of a
    built graph inside the box, and that cell's region was not visited. A member with no cell (an unbuilt place, a
    lookup that finds none, outside the box) is unknown, and an unknown or a visited member keeps the build going: a
    mixed cohort builds the field as 1b does, and its unreachable members read `UNREACHED` and steer as they do now.
    An all-refused build ends as a new `Progress::Unreachable`, counted in `builds_unreachable`: the build is
    cancelled before any cell is relaxed, its slot, if it replaces one, is cleared, and its members' routes and cohort
    are dropped, as for a goal with no cell (`routes.rs:779-801`), but their goals are kept.
  - *The refusal, and what lifts it.* Each member then holds a refusal: the goal, the epoch (`routes.rs:201`, raised by
    every edit and every place reused, `routes.rs:296`, `314`), and its own region, as (chunk, label). While all three
    hold, `resolve` does not put its goal in the wanted table or a cohort, so a sealed-in pursuer costs nothing a
    tick. `refresh` looks its own cell up each tick from `at` and drops the refusal when its region differs, when no
    cell is found, when the epoch moved, or when its goal changed; it then wants the goal again. So a pursuer that
    walks or falls out of a refused region retries without any edit or target movement. Labels are renumbered only by
    a rebuild, which raises the epoch, so a stored label is never compared across a rebuild.
  - So a pursuer shut in a room a player walled, whose goal is outside, costs a prepass of the goal's side once, not a
    relaxation of the whole box per edit (`DESIGN.md`, Regions: an unreachable goal known before cells are expanded).
    And an edit that splits a region shows as a link the rebuild's prepass no longer crosses.
  - *What it does not do.* It does not prune the relaxation: a backward Dijkstra relaxes only cells that reach the
    goal already (`field.rs:416`), so the visited set adds nothing there. Pruning to the regions that both reach the
    goal and are reached from the cohort is the hierarchical step `DESIGN.md` defers (Alternatives, hierarchical
    field tiles), for slice 5's counters to ask for.
  - *Budget.* One unit per boundary cell and direction read, as a relaxation; `GRAPH_UNIT` for a graph built on
    demand. Counted in `work_units` and apart in a new `region_units`, so the scenario report splits graph, region
    and field work (`server/tests/support/world.rs` reports `nav.region_units_per_tick` beside the other two).
  - *Allocation.* No new slab: the prepass uses the build's `prev` slab as its visited marks and `next` as its FIFO,
    indexed by a region's number in the box (`place × cells_per_place + region`, inside the cells' index space). Why
    safe for Dijkstra: the prepass ends before the goal is linked, `link` writes both links of every cell it queues
    (`field.rs:436-447`) and `head` is reset at start (`field.rs:276`), so Dijkstra reads nothing the prepass left.
    Safe for the prepass: the visited marks are read before they are written, so `start` resets them, `prev` over the
    box's index range (`places × cells_per_place`, as it fills `cost`, `field.rs:275`), on every start, whether a new
    goal, a restart of a build the world changed under (`routes.rs:626-634`) or a start after `cancel`; the FIFO is
    written before it is read and needs no reset. The build's phases become Seeding, Regions, Running; `seed` finds the
    goal and links it only after the prepass. The cohort check needs the marks, so it runs when the prepass ends:
    `advance` returns `Progress::Reached` there, `Routes` asks `build.reaches(cell)` for each placed member, and
    either calls `advance` again with what is left of the budget or ends the build.
  - Module tests (`nav/tests/regions.rs`, beside 4a-ii's), each named for the fault it tells apart:
    - links are read backwards: on the ledge fixture, a prepass from a goal on the floor visits the ledge's region,
      one from a goal on the ledge does not visit the floor's; fails if links are read forwards or both ways;
    - the per-cell oracle: over the proof fixtures, the chunk-layer fixtures (edges up and down across a chunk
      layer), the ledge's one-way edges and the price test's generated chunks, for a goal in each region of each
      fixture, every cell of a built graph in the box has `cost != UNREACHED` in the build's field exactly when its
      own region is visited. The field is independent of the marks (its relaxation reads no label or mark, which the
      next test holds). Cell by cell, not region by region, so that two regions merged in error show as a reached
      cell beside an unreached one of one label; fails on a missing boundary cell (a route refused), a stray visit or
      a wrong merge;
    - the marks leave nothing behind: a field after a prepass equals 1a's field for the same goal;
    - the marks are reset: one build taken through consecutive different goals, through a cancel mid-prepass and a
      start, and through a restart, gives the marks and the field of a fresh build of each goal; fails if a mark
      survives a start;
    - the same marks over budget splits, and no call past its budget.
  - Routing tests (`nav/tests/edits.rs`, at `Routes`, positions given as `Want.at`), on a sealed fixture whose
    disconnection the oracle above shows:
    - a sealed cohort ends unreachable: `builds_unreachable` up by one, no field unit spent (`work_units -
      graph_units - region_units` flat across it), the slot it replaced cleared and `route_of` none;
    - a refused pursuer costs nothing: over many ticks with target, world and position unchanged, `builds_started`
      flat;
    - leaving the region lifts it: target and world unchanged, the pursuer's `at` moved from the refused region to
      one that reaches the goal; a build starts and its route is adopted with a heading;
    - an edit and a new goal lift it, each on its own;
    - a mixed cohort builds on: one member in the goal's region and one sealed; the build completes, the first
      adopts and gets a heading, the second reads Lost, `builds_unreachable` flat;
    - an unknown member builds on: one member sealed and one with no cell (in a place with no built graph, and
      outside the box); the build completes.
  - Arena (`sim/replan.rs`): the 4a-i course asserts `region_units` rising in the dirty slot's rebuild and the
    pursuer's region visited (the build was not ended); its sealed control now asserts the rebuild ended unreachable
    (`builds_unreachable` up by one) with no field units spent on it, the slot released and `route_of` none, and the
    pursuer steering without a route, counted, and not within reach of P.
  - The allocation window of 4a-i asserts `region_units` up from its snapshot after the edit.
  - Evidence: the tests; the price test's units a region read; no reference run of its own: 4b's scenario-world run,
    named up front, reports the region units beside the graph and field units (pull rule: the smallest existing
    run).

## 5b. bashing: a wall between a player and the horde breaks [2]

Goal: a horde breaks through a closed wall to the player behind it. Right after slice 5 (the owner, 2026-12-23,
straight-zombies), since until then any closed wall stops a zombie for good. Its criteria, design and steps are the
slice's own (U-X66PFEM7EX3253ZX).

## 6. hordes: unwatched regions stay alive [3]

Goal: actors outside every player's volume fold into abstract regional hordes that keep moving while the server
runs, with or without players (C2), and unfold under the owner's catch-up policy when a player comes near.

Done when:
- **Policy.** The catch-up policy is the owner's (call 5). Its pieces are:
  - a reference position: where the horde's abstract motion puts it at the unfold tick;
  - an observation boundary: the reach within which a player is told of others;
  - legality, always required:
    - verified support and body clearance on the world's own ground, edits included, by the reduced tier's check (DESIGN.md's ground rule);
    - outside that reach of every player;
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
- **Seeding.** Seeded regional hordes are placed from content at world creation (call 11).
- **Empty server.** Hordes keep moving while the server runs with no player on, and do not move while it is stopped (C2, D-ACRGUUGY43XFEXGW's clock).
- **Tick.** The tick holds with A2048 beside L512.

## 7. widen: the prediction verdict [4]

Goal: decide from measurements whether prediction widens to held items, and whether other actors' shown positions
need more than easing.

Done when, under rtt-100 with slice 1's horde:
- **Held items.** Switching a held item is measured against an immediate-feedback baseline: the latency a player sees, with its tail.
- **Other actors.** Their shown positions are compared, time-aligned, with the server's, by refresh class (every tick, and at the maximum age) and by controller (mobs, and other players), with the tail, against the current easing.
- **Verdict.** A decision records it. The owner leans toward predicting computer-controlled actors (C3, 2026-12-16), so the verdict says for mobs what a client would predict them from, and how that keeps what the secret seed drives, a mob's wander included, underivable by a client (D-FM5HROUS7T3JWQNK). A verdict for predicting other actors reverses D-ZCXI4AUT53R6AEKI and is the owner's call before any unit opens. Any other work it calls for is a backlog item.

## 8. horde-night: two players against a horde at night [1, all]

Goal: the milestone's figures together, in play.

Done when:
- **Frame.** On the reference machine, the frame scenario holds criterion 1 with D256 told by the server and in view, by day and at night with a glowstick and a flashlight. It also holds D128 server-told, if that gate was moved and not yet closed.
- **Play.** Two clients play against a horde at night, with tiers and abstract hordes beyond.
- **Figures.** Slices 5 and 6's figures still hold on the merged code.
- **Owner.** The owner has played it with a second player, and the numbers are recorded.

A join into a scene of players already standing is measured only if play exposes a join
blocker.

## Owner calls

The owner answered every call but C3 on 2026-12-15 (sheet drive-calls/2026-12-15-horde-and-backlog.ask.json), and
C3 and the follow-ups on 2026-12-16 (sheet drive-calls/2026-12-16-followups).
Each call below states its answer, then what it gates.

**Settled, for the record.** Criterion 1's "instanced GPU skinning" was reworded to D-BRIC4XEFD4VCJ7SO's instanced
rigid bones, which that decision specifies.

**Confirmations:**
- **C2. Hordes move on an empty server.** *Answered yes:* deadvox's abstract hordes move while a server runs, with or without players, and never while it is stopped. D-ACRGUUGY43XFEXGW settles the clock; D-JVZKFAZKHJMQBQBJ allowed it, and deadvox now requires it. *Gates:* slice 6.
- **C3. Horde records the prediction verdict only.** *Answered yes* (2026-12-16, horde-c3-prediction): horde measures and decides, and building it is a later unit. The owner added: "i think prediction of computer controlled actors makes better sense than not to predict them", which slice 7's verdict weighs. *Gates:* slice 7. The original milestone criterion asks only to decide from measurements whether prediction widens, and the owner's ruling of 2026-12-04 left only that to horde.

**Calls.**
1. **Scale targets.** *Answered:* 256 in view, 512 live and 2,048 abstract, targets and not measured capacity. *Why:* 256 is the most the single-kind GPU share held, and is "hundreds". 512 leaves the tiers room beyond view, and abstract hordes are records. *Gates:* the judged runs of slices 2, 5 and 6, not their building.
2. **The workload behind the counts.** *Answered: zombie-only.* Every mob is zombie_1, with the players' dolls counted in view; the mix of kinds is left to survival-loop's content. Concentration and spread apply to replication only. Pursuit and live workloads are distributed over four sites, so no interest holds more than 256. Gorehorn gains no hunt content in horde, and the workload table at the top of this plan is zombie-only. *Gates:* the same judged runs as call 1.
3. **The night workload.** *Answered:* judged by day and at night with a glowstick and a flashlight carried in view, not eight beams. *Why:* `frame-beams` already has its own exception round, and crowded light per fragment is the risk night's tracer named. *Gates:* slices 2 and 8's judged runs.
4. **Refresh and overload.** *Answered, the lowest-priority actors leave the told set:*
   - The own actor, and the 16 highest-priority others, every tick.
   - Every other told actor at least every 0.5 s.
   - When that does not fit 500 kbit/s, the lowest-priority actors leave the told set, told as departures and counted, so no told actor ages past 0.5 s and the client can expire by it.
   - Expiry follows from it: a client drops an actor unheard for E_t = (L + 1) × 15 + 3 ticks, which is 48 ticks (1.6 s) with L = 2 consecutive losses covered.

   The expiry horizon and the slot reuse bound (DESIGN.md) are engineering requirements, not choices asked here.

   *Why:* a hard ceiling keeps expiry fixed and sound, and the farthest actors are the ones a player misses least. At about 400 actors at the floor, 256 fits either way.

   *Gates:* slice 1, step 3's wire decision.
5. **Catch-up when its aims conflict.** *Answered, verified ground out of sight:*
   - **Legality, always required.**
     - **Verified placement.** A member is placed only where solid support and room for its whole body have been checked on the world's own ground, edits included (DESIGN.md's ground rule). A member whose candidate cannot yet be verified stays pending.
     - **Unobserved.** A member is placed only outside the reach within which any player is told of others, 96 m sideways in the base game. *Answered again on 2026-12-25* (sheet drive-calls/2026-12-24-hordes, come-out = beyond-96); the first answer also allowed places nearer, outside a player's field of view or hidden by a ridge or a wall.
   - **Within legality:**
     - members are placed within 8 m of the reference position, in a deterministic order (by id);
     - after 10 s pending, the permitted displacement widens to 32 m, each such placement counted as an exception;
     - if no legal ground or no live capacity exists even then, the members are deferred indefinitely, staying abstract, with pending members and their ages counted;
     - the count is never dropped.

   *Why:* a zombie appearing in sight, or inside a wall, breaks the game. A late or displaced one is only counted. Waiting forever is honest where the world gives no place.

   *Gates:* slice 6's design.
6. **Stairs.** *Answered: add stair blocks.* Staircases are both whole-block steps (0.5 m blocks under zombie_1's 0.6 m `step_height`) and stair blocks of two quarter-metre steps in one 0.5 m block, which read as stairs (D-4DJW22T654YXHX4K). B-H2OKIPFGUELPROWL's note was slice 3's stair-block work; on 2026-12-17 the owner deferred stair blocks out of horde to B-M2JZ2DIJE4SPQOWB (drive-calls/2026-12-17-stair-blocks), so slice 3's staircases are whole-block steps only. *Gates:* B-M2JZ2DIJE4SPQOWB.
7. **Who climbs.** *Answered: no zombie climbs* (D-5QXBUJ72AO4XZ4JQ). zombie_1 climbs neither ladders nor walls; some kinds will vault walls later (B-5KNTTHYPVXJ4CNQU). Zombie corpses have collision, so zombies climb mounds of their dead, which makes killing zombies below a player risky; corpses come with death in survival-loop (B-RMV4ODXLXYLFTNGH), and slice 3's walkability graph leaves room for them. Slice 4 keeps the ladder a player climbs and zombie_1 cannot. On 2026-12-16 the owner dropped the wall-climbing test kind (horde-ladder-slice = drop-test), made player corpses solid ground too (corpse-collision = same) and put every corpse on one lifetime (corpse-lifetime = same, D-HQ4LCC5R2F3YULII). *Gates:* slice 4.
8. **Bashing.** *Answered again on 2026-12-23:* back in horde as slice 5b, right after slice 5, with the block damage it needs (D-4CAVBY52XNUR55NB). *First answered:* out of horde, to survival-loop with block damage. Bashing is not a path through blocks: a zombie bashes blocks until they are destroyed, which gains it reach (D-3SOHCVQ423MB7P2D, amending D-ZCXI4AUT53R6AEKI's "measured in horde"). The walkability graph keeps room for its costed edge. *Why:* bash costs need block damage and tuning that survival-loop owns. *Gates:* slice 3's design.
9. **Actors against actors.** *Answered:* soft separation in steering and no hard collision between actors, so players and zombies may brush through each other until survival-loop's contact. *Why:* hard collision is a gameplay rule with consequences for feel, and adds a pairwise cost to every step. *Gates:* slice 3.
10. **Owner play.** *Answered:* the owner's play is slice 1's and slice 8's done-when, not a fifth criterion. *Why:* it keeps the milestone's four intents while still closing on play.
11. **Where hordes come from.** *Answered:* horde adds seeded regional hordes from content at world creation (density per region, from the secret seed). Night risers and per-player spawning stay in survival-loop. *Why:* abstract hordes need a source in a real world, and this is the smallest spawn rule that serves the criterion. *Gates:* slice 6.
12. **A gate on predicting other actors.** *Answered:* slice 7 may recommend predicting other actors, but adopting it reverses D-ZCXI4AUT53R6AEKI and waits for the owner's ruling before any unit opens. The owner leans toward predicting computer-controlled actors (C3, 2026-12-16); the reversal is still ruled on slice 7's verdict. *Why:* a settled call is the owner's to reopen. *Gates:* any unit after slice 7.

**Delegated, not asked:** how LOD meshes are derived. Deriving them deterministically from the pinned meshes is
engineering within the asset contract. The owner judges the look in play, and is asked only before a request to
skelly-assets for authored LODs.
