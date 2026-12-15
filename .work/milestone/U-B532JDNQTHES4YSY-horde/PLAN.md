# horde: slices

Each slice can ship on its own. Frontier slices are tracers: narrow scope, full quality, played on the demo
servers once they change what can be seen (AGENTS.md's Drive). Brackets name the milestone criteria a slice
proves: 1 in view, 2 pathing, 3 tiers and catch-up, 4 priorities and the prediction verdict. Every measured claim
is a bare `mise run deploy <unit> <run>` on the reference machine, using the smallest run that answers it.

**Order and slots.** The frontier runs 1 told, 5 flow, 3 tiers, 4 hordes, 6 climb, 8 horde-night. The depth slot
runs 2 crowd-draw from the start, then 7 widen. These can run in parallel:
- 1 with 2: slice 2 is client-only and measured on the crowd bench.
- 5 with 1 and 3: navigation is tested with a few pursuers. Only its scaling figure waits on 1 and 3.
- 7 with 3 to 6.

| # | Slice | Slot | After | Criteria | Absorbs |
|---|---|---|---|---|---|
| 1 | told | frontier | shared-world's zombie | 4, part of 1 | B-AKJYSKDQR6PKSYQO (replication), B-2A7BOWBMRMBGMAOP, B-DB445PHF25GQVI2G, B-IVCEKS322SZIR4NZ, B-YPZKNWQ6F4WOIWVI (remote table half), B-NOR756USZ5J22677 |
| 2 | crowd-draw | depth | none | 1 | B-H4A3HQP4RZLBSDJG, B-YQYKVBXID4UQALRM, B-Y2USTBOURUFGQ3NX |
| 3 | tiers | frontier | 1 | 3 (tiers) | B-AKJYSKDQR6PKSYQO (stepping), B-YHZKS4NJBEIHOW4T |
| 4 | hordes | frontier | 3 | 3 (abstract, catch-up) | none |
| 5 | flow | frontier | none (scaling after 1, 3) | 2 (walls, stairs) | none |
| 6 | climb | frontier | 5 | 2 (ladders, climbing) | none |
| 7 | widen | depth | 1 | 4 (verdict) | none |
| 8 | horde-night | frontier | all | 1 to 4 together | B-6PXRH67DW35AI4PP |

## 1. told: a horde of 128 told to and drawn by every client, within the downlink [4, 1]

Goal: 128 zombies around two players. Each client is told every one of them by priority within 500 kbit/s and
draws them all.

### Done when
- A scenario test (a horde phase of the shared world scenario, no new server) puts 128 mobs in a client's interest.
  Every one is told within 0.5 s, those within 16 m every tick, and a departure (despawn, or leaving interest)
  reaches the client within 0.5 s under the link conditioner's 2 % loss. No ghost survives and no living actor is
  dropped.
- The measured world scenario on the reference machine judges the horde phase: the busiest client's steady
  downlink at most 500 kbit/s, and tick CPU p99 at most 8 ms. D-CBCY4M2MH23FPM7A says 500, and `trials.json`'s
  `world.steady` holds it.
- The frame scenario with 128 server-told zombies in view holds the frame budget (the working reference,
  D-NDLPFZEBKPAENHEZ).
- The server's actor handle is generational end to end (desk, hunt targets, wander streams), and the wire keeps the
  slot as its id.
- A wander-only kind spawns and wanders.
- The demo server runs a horde content set, and the owner sees the horde in play.

### Steps
Each step is one task with its tests, in order.
1. **Measure first.** Add a horde phase to the shared world scenario. It stands N mobs (a test kind and zombie_1;
   hunt and wander) around the crowd's eight players through server content's `world.mobs` in a horde test set
   whose `capacity.actors` is raised. Run `scenario-world` on today's code at 32 and 128. Evidence: tick CPU p99
   and p95, per-mob cost (against the stand8 phase's figures), the busiest steady kbit/s, and actors in interest
   against actors told a tick. This is the baseline every later step is judged against, and the first figure of
   the tiers risk. Include B-IVCEKS322SZIR4NZ here if the phase uses a wander-only kind; otherwise make it step 2.
2. **Handle.** The server keys actors, hunt targets, desk handles and wander streams by a generational handle
   (B-DB445PHF25GQVI2G; owner, 2026-12-08: before mobs churn). The wire's slot and five-bit incarnation stay as
   they are.
3. **Priorities and departures (design first).** Per seat, a static table of per-actor priority over
   `capacity.actors`, filled deterministically by nearness and untold time, with a hunter of this player weighted
   up. The top of the table is sent within a per-tick byte budget derived in content from the downlink figure,
   across as many `Actors` datagrams as it fills. Departures are told explicitly and repeated as build outcomes are
   (D-6UTZ2BJ7UOSJJHUM). `Interest` stops being the 31 nearest. This needs a decision record for the wire, and
   D-CBCY4M2MH23FPM7A is amended to 500 at this step's start (B-2A7BOWBMRMBGMAOP).
4. **Client at scale.** The remote table moves into the session block, sized from the actor capacity the
   announcement carries, and is indexed by id (B-YPZKNWQ6F4WOIWVI's remote half). It eases actors told at under
   tick rate and snaps a teleport (B-NOR756USZ5J22677). Light slots are sized apart from `MAX_ACTORS`.
5. **Measure and play.** Run `scenario-world` and the frame scenario at 128 on the reference machine. Then a demo
   horde set on the clean and impaired demo servers, the owner's play, and the tracer note and direction review.

## 2. crowd-draw: 256 of the horde's kinds within the actors' share [1]

Goal: 256 actors of the horde's kinds, drawn and posed on the reference machine within the 4 ms GPU share and the
3 ms actors-pump.

Done when: the `actors` trial holds the actors' GPU share and every frame limit at 256 of the horde's kinds (mixed,
the player doll among them as one of eight) by day and at night with two carried lights. The pump spikes at 192
and 256 are explained or bounded (B-Y2USTBOURUFGQ3NX), and the D-NDLPFZEBKPAENHEZ reference is moved to what then
holds, which is the owner's call.

Steps:
1. Measure: the `actors` trial at 128, 192, 256 and 384 of zombie_1 alone, by day and at night.
2. Per-actor frustum culling.
3. Mesh LOD by distance (B-H4A3HQP4RZLBSDJG's candidates, biggest first).
4. Composer LOD: far actors posed every k frames, staggered by id, plus B-YQYKVBXID4UQALRM's cycle cuts.
5. Cheaper vertices, if still needed.

Each step is measured before the next one starts.

## 3. tiers: 512 live actors within the tick [3]

Goal: actors near a player step fully, and those beyond step reduced and staggered, so 512 live actors fit the
8 ms tick.

Done when: with 512 actors live and eight players, the measured world scenario holds tick CPU p99 at most 8 ms. A
reduced-tier mob moves outside the players' held ground (it no longer freezes), and every promotion to full tier
lands on standable ground, checked by a module test and counted in the scenario. Tiers and staggering follow tick,
id and position only, and replay identically. Perception is staggered or cached (B-YHZKS4NJBEIHOW4T).

## 4. hordes: unwatched regions stay alive [3]

Goal: actors outside every player's volume fold into abstract regional hordes that keep moving, and unfold when a
player comes near.

Done when: a scenario test folds a horde, moves it with no player near, and unfolds it on a player's approach with
the count exact and each actor within 8 m of the horde's abstract path. Each actor stands on standable ground, out
of every player's view. Abstract hordes are in the save image and survive a restart (D-REPCQO4RHZF3I3F3's rule
extended). Seeded hordes are placed from content at world creation. The tick holds with 2,048 actors abstract
beside 512 live.

## 5. flow: pursuers find their way around walls and up stairs [2]

Goal: a pursuer reaches a player where steering alone stalls.

Done when: scenario tests show a pursuer reach a lit player behind a wall, on a floor above by a staircase of
whole-block steps, and down again. Separation keeps a pack from stacking into one point. The walkability graph and
the flow field per pursued player are derived, server-only, sized at freeze and allocation-free in steady ticks.
With 256 pursuers of eight players (after slices 1 and 3), the tick holds 8 ms CPU p99, an edit burst's rebuild
included.

## 6. climb: ladders and climbing [2]

Goal: actors climb ladders, and a kind that climbs scales walls, under the same rules for players and mobs.

Done when: a ladder block from content is climbable, and a player climbs it with prediction holding. A pursuer
paths up and down a ladder to a player. A content kind with the climb ability paths up a wall. The climb movement
mode takes the spare value of the mode's two wire bits (D-WVI7RZ4E2DOVIKAN amended). The walkability graph carries
ladder and climb edges.

## 7. widen: the prediction verdict [4]

Goal: decide from measurements whether prediction widens to held items and other actors.

Done when: under rtt-100, two figures are measured with the horde from slice 1: the latency a player sees on
switching a held item, and the error of other actors' shown positions against the server's at the reduced refresh
rates. A decision records the verdict, and any work it calls for is a backlog item or a unit of its own.

## 8. horde-night: two players against a horde at night [1, 2, 3, 4]

Goal: the milestone's figures together, in play.

Done when: on the reference machine, two clients play against a horde at night. 256 are in view, 512 live, and
abstract hordes are beyond. The frame scenario, the measured world scenario and the downlink are within every
criterion's numbers. A join into a scene already full of actors is measured (B-6PXRH67DW35AI4PP). The owner has
played it with a second player, and the numbers are recorded.

## Owner calls

Each call has a recommended default, which is what the plan assumes. Nothing waits on them, apart from the counts
in slice 1's step 3 and slice 2's done-when.

1. **Counts.** *Default:* 256 actors in a client's view, 512 live in the server's table (eight players among
   them), and at least 2,048 in abstract hordes. *Why:* 256 is what the GPU share held (D-NDLPFZEBKPAENHEZ) and is
   "hundreds". 512 leaves the tiers room beyond view. Abstract hordes are records, so they are cheap.
2. **The frame's night condition.** *Default:* criterion 1 is judged by day and at night with the two players'
   carried lights, not eight beams. *Why:* `frame-beams` already has its own exception round, and crowded light
   per fragment is the night risk night's tracer named.
3. **"Instanced GPU skinning."** *Default:* the criterion means D-BRIC4XEFD4VCJ7SO's instanced rigid bones, and is
   reworded that way, as STATE.md's first criterion already is. *Why:* the old wording contradicts a structural decision
   (the whole-picture review noted it), and rigid bones are cheaper per vertex.
4. **Where LOD meshes come from.** *Default:* mork derives them deterministically from the pinned meshes at
   content build, by dropping and merging small rigid parts, and asks skelly-assets for authored LODs only if the
   look under-reads. *Why:* the pin and the fixtures stay unchanged, and nothing waits on another repo.
5. **Refresh floors.** *Default:* every tick within 16 m, and at least every 0.5 s anywhere in the interest.
   *Why:* at 3 m/s a 0.5 s gap is 1.5 m that easing hides. The arithmetic (DESIGN.md) fits 256 under 500 kbit/s
   with room to spare.
6. **Catch-up tolerance.** *Default:* the count is exact, each actor is within 8 m (one chunk) of the abstract path,
   and it lands on standable ground, never inside any player's view. *Why:* hordes must not pop in or teleport
   where a player can see it. A chunk is the coarse grid's cell.
7. **Hordes move on an empty server.** *Default:* yes, while the server runs, never while it is stopped. *Why:*
   D-JVZKFAZKHJMQBQBJ and D-ACRGUUGY43XFEXGW already say so, and the tier's cost is bounded by records.
8. **Stairs.** *Default:* staircases of whole-block steps (the 0.5 m auto-step), with stair blocks staying out
   (B-H2OKIPFGUELPROWL). *Why:* the owner marked stair blocks as a future note, not to be built before the owner
   picks it up.
9. **Who climbs.** *Default:* zombie_1 climbs ladders but not bare walls. A test kind proves wall climbing, and a
   climbing deadvox kind is a later content call. *Why:* this is taste. Wall-climbing zombies change every base's
   safety, so the owner should choose it knowingly.
10. **Bashing.** *Default:* out of horde. It goes to survival-loop with damage, and the walkability graph keeps room
    for a costed edge. *Why:* bash costs need block damage and tuning that survival-loop owns, and horde stays a
    scale milestone. D-ZCXI4AUT53R6AEKI's "measured in horde" then moves with it.
11. **Actors against actors.** *Default:* soft separation in steering, with no hard collision between actors.
    Players and zombies may brush through each other until survival-loop's contact. *Why:* hard actor collision is
    a gameplay rule with feel consequences, and it adds a pairwise cost to every step.
12. **Prediction scope.** *Default:* horde only records the verdict, and building any widened prediction is its own
    unit. *Why:* the 2026-12-04 ruling left horde only the question, and its answer depends on measurements this
    milestone produces.
13. **Owner play as a criterion.** *Default:* keep the four criteria, with the owner's play as slice 8's done-when
    rather than a fifth criterion. *Why:* it keeps the milestone's intent while still closing on play.
14. **Where hordes come from.** *Default:* horde adds seeded regional hordes from content at world creation
    (density per region, from the secret seed). Night risers and per-player spawn rules stay in survival-loop.
    *Why:* abstract hordes need a source to be tested in a real world, and it is the minimal spawn rule that serves
    the criterion.
