# Design

## Problem
Milestone criterion 6 asks for the first enemy that plays by the server's rules: it sees a player only where that player is lit and in its sight, chases the player it sees, and loses one that goes dark. Today nothing but a seat steps (B-AKJYSKDQR6PKSYQO). The server has no light: no caller of `perceived`, no column tops, no carried lights. The client poses mobs only through the crowd bench's direct calls (B-TMKXP2T44GQ4IJ27). What this slice builds is the base the horde builds on later: the mob tables, the step order, perception and replication. It must not close off the horde's needs: many mobs, activity tiers, flow fields and per-entity wire state.

## Approach

### What the server simulates, and where perception lives
- **A mob is an actor.** It is spawned into the same `ActorTable` and stepped by the same `movement::step` from a `MoveInput`, which its brain writes where a pilot writes a player's (D-PEN2IMC2LDAPWBO2, all actors play by the same rules). What a mob has beyond an actor lives in a server mobs table keyed by actor slot and sized from `capacity.actors`: its kind's sight and hunt values, and its brain's state (target id and incarnation, last seen position, ticks since seen). Why: D-JVZKFAZKHJMQBQBJ's plain data in fixed mechanism tables keyed by actor handle. The horde adds tiers and flow-field steering as more tables and systems, not as a rewrite.
- **One way to spawn a mob, two callers.** `Sim::spawn_mob(kind, column, heading)` stands the mob as `spawn_state` stands a player. Its callers are:
  - the server content's spawns, at start, which is how a played world gets its zombie;
  - the operator desk (`Server::spawn_mob`, `Server::despawn`), at a tick boundary like the desk's edits, which is how a scenario phase places a mob when it needs one and removes it after.
- **Tick order.** Players step first. Then each mob, in actor-id order: perceive, think, step. Then the tell. Why: perception sees this tick's player positions, and a fixed order keeps the sim deterministic per build (D-276Z5EFVMZJ73CIW). The tracer draws on no randomness. Wander, when it comes, draws from its own seeded stream.
- **Every actor steps only where residency holds around it.** A mob outside every player's sim reach stalls, counted apart from the players' stalls. Why: residency is held only around players. D-4CXQJOFPTWSCCYRH's rule, widened from players to every actor, keeps a mob from stepping into ground the sim does not hold. The horde's abstract tier is what later moves mobs beyond reach.
- **Perception is a pure function in core** (`mork_core`, beside the light it reads), held by module tests. The server only gathers its inputs. A viewer sees a target when some voxel of the target's body meets all four tests:
  1. it is within the viewer's sight range;
  2. it is within the viewer's field of view, around its yaw;
  3. the line from the viewer's eye to it is clear;
  4. it is lit at or above the shared `seen_from_level` (D-IKUFEJPLYD5D3JUI).

  The tests run cheapest first.
- **The light is the client's light, by the same code.**
  - Sky and block light come from an `ActorBox` flood over the target's box, read through `perceived_with` at the day's `SkyLevels` for the tick.
  - Point lights carried within the box are flooded as sources of one flood, the target's own included. The maximum of single-source floods equals one multi-source flood, so this is the light the client merges.
  - Cone lights come from `Beam::light_at` with residency's opacity.

  Why: D-DN5S2O3ILYK6OQWP holds one sim light model in core and the picture never darker than the sim. If the server ran a light model of its own, it would drift from what players see, and a player would be hunted while the screen shows them hidden.
- **Cone perception is built and module-tested, but not yet played.** Task/beam has not finished lighting actors by beams or its never-darker checks for beams. Until it does, `Beam::light_at` agreeing in code does not yet show that perception agrees with the picture. The flashlight stays out of content until beam's owner gate resolves, so the tracer is hunted by glowstick light only. Playable cone hunting comes with beam's remaining work, not in this slice.
- **Line of sight is the beam's own walk, behind a narrow shared query.**
  - `cone.rs` keeps `Walk` where it is and gains one public function. Given a frame and two points in it, the function says whether the segment between them is clear, walking as `Beam::light_at` walks.
  - `OpacityBox::walk`, the beam's coarse-skipping walker, keeps using `Walk`'s state and stepping directly, unchanged, as do its equivalence tests.
  - Why: perception gets the beam's traversal and tie rule without a second walker. The beam's optimised path is not reshaped while its unit waits on the owner. A shared module for both consumers, coarse skip included, becomes worth building only if perception later wants the opacity box's speed.

### What the sim does not hold, it neither sees through nor lights
One availability policy covers every input perception reads.
- **When a target can be lit.** Its light is computed only when two things are held:
  - every chunk of its actor box that lies within the world's vertical span is held by residency;
  - every column of the box has its tops held.

  Box chunks above or below the world's span are what the tops make of them, as `ActorBox::begin` lays any chunk not laid in, and as the client does.
- **When something is missing.** The target counts as unseen for that tick, and the miss is counted (`perception_unavailable`). A box column without held tops is never read as open sky, and a missing top is never generated on the tick.
- **Line of sight.** A walk that enters a chunk residency does not hold is blocked.
- **Tops and loads.** Residency holds the seed tops of each held column. The generation pool builds them as a load of that column, and they are published under residency's existing contract: held exactly `load_ticks` after they were sent, whatever the thread did. So what perception can read is a function of the sim's inputs, not of thread speed (`server/src/residency.rs`'s module contract).
- **Edits.** Read time applies the sky store's heights to the seed tops, as the client applies them to its own. An edit therefore reaches perception on the tick it lands, through the store and the resident chunk that `Residency::edited` already keeps.
- Why: a guess (open sky, solid ground) would make perception depend on load timing or disagree with the picture. Unseen is the one answer that is never a false sighting, and the count shows when the policy bites. Perception adds no repeated generation on the tick; that was the cost of asking `column_top` for every voxel column of a 37×37 box each tick.

### Scratch, the per-tick light, and memory
- **Scratch.** The sim keeps one perception scratch, made at start with the server's block: one `ActorBox` with its flood buffers, reused for every target. Carriers are gathered into a fixed array bounded by `capacity.actors`.
- **The per-tick light.** Each target's light is kept in a table keyed by actor slot, of `capacity.actors` entries. An entry holds:
  - the tick and incarnation it was computed for;
  - whether the inputs were available;
  - one bit per voxel of the body's span, set where the voxel is lit at or above the threshold, sized from `MAX_BODY_VOXELS`³ (92 bytes at most).

  A mob asking about a target whose entry is for an earlier tick or another incarnation computes it once; every later mob that tick reads the bits. No whole flood box is retained per target.
- **Memory.** The mobs table, the light table, the scratch and the residency tops are all counted in `heap_bytes` and in the block's size test. The counting-allocator test holds that ticks with a hunting mob allocate nothing (D-PSG42SGCEEZ762OS, D-NQZOY45L24TQMRQ7).

### Which values are content
Content holds every value; code holds every mechanism (PILLARS). Each kind selects its mechanisms by naming them (D-JVZKFAZKHJMQBQBJ).
- **Shared, structural:**
  - The zombie kind's key (`mork.bestiary:zombie`), numbered by sorted name (D-KXNRJ3JUHPPXMNEZ).
  - Which mechanisms a kind selects: optional `sight` and `hunt` entries on its kind. A kind with `hunt` must have `sight`. The player kind has neither.
- **Shared, tuning (full digest):**
  - `sight`: range in metres and field of view in degrees.
  - `hunt`: seconds to give up on a target lost from sight. The hunt stops at the habitus's `reach`.
  - The kind's habitus and model (D-X2RP3UPR2HQ62XAI). The model is `skelly.bestiary/shambler`, a humanoid mob the pinned bestiary already ships.
  - `seen_from_level`, one level for every viewer, at the top of `actors.json`.
- **Server-local:**
  - `world.mobs` is a keyed map of namespaced spawn names to a kind, a column and a heading, as D-KXNRJ3JUHPPXMNEZ asks of any entries a patch could target.
  - The spawns are made in sorted-key order, which is also their deterministic order.
- **Errors at load (PILLARS):**
  - a sight range beyond `MAX_SIGHT_METRES` (a new core bound) or beyond the server's `sim_reach.horizontal_m`;
  - a field of view outside (0, 360];
  - a give-up time below one tick;
  - a `seen_from_level` outside 1..=MAX_LIGHT;
  - a spawn whose kind is unknown or has no `hunt`;
  - more players and spawns than `capacity.actors`.

### How a zombie steps and replicates without breaking the horde
- **The brain writes a `MoveInput`.**
  - Each tick its target is the nearest player it sees, ties broken by id. The target is replaced when a nearer one is seen, and dropped when it despawns or comes back as a new incarnation.
  - While it sees a target, it steers yaw toward it and walks forward until within `reach`.
  - When no player is seen, it walks to the last seen position of its last target and stands there. It forgets that position after `give_up` seconds unseen.
  - With nothing to do, it stands still.
- **Replication needs nothing new.** `Interest::select` already tells every actor in the table within a player's interest, nearest first. The zombie reaches clients as an ordinary actor record of its kind, so MAX_ACTORS and the record's 36 bytes are unchanged (L-LV4XWVD3MPHJB3NI). Per-entity horde state later needs its own decision; this slice spends none of it.
- **The chase stance** (`Motion.chasing`) is the one thing a client cannot infer from the state. Task 2 carries it in the reserve D-WVI7RZ4E2DOVIKAN names, an idle bit of the last-build kind byte. That costs no byte but amends that decision. The tracer leaves it false, so the zombie walks with its ordinary gait.

### How the composer poses it on clients
Nothing on the client is new for the tracer. `capi/src/remotes.rs` already spawns a figure for whatever kind the wire names, and the kind's model in shared content makes it a `Figure::Mob`. The composer chooses its clips by role from `Motion::from_state` (D-BRIC4XEFD4VCJ7SO), and every client eases it as it eases any remote actor (D-ZCXI4AUT53R6AEKI: clients never predict remote actors). The tracer adds a test that a told actor of a mob kind is spawned as a mob figure and walks while it moves, so the criterion rests on a test.

### Where the tests live
Behaviour that needs a server is a phase of a shared scenario first.
- **The shared world** (`server/tests/world.rs`'s crowd and its measured `scenario::world`) runs on the test set's day, which stands at noon. Every player there is lit by the sky, which is exactly the case perception's cost is measured on. Its new `hunt` phase holds that measurement.
- **Darkness** needs night. The only clock that brings night in a test is the nightfall set's (`content/sets/test-nightfall.jsonnet`, night some five seconds after a noon start, lasting about 55 s of wall time). No shared scenario runs on it, since `night.rs`'s tests each start their own server. So the seen-and-dark phases are one test in `night.rs`, one server, listed in `servers.txt` with that reason. The test reuses the set's own clock and adds no new time control.

### What the tracer narrows, against what the criteria still need
- **The tracer:**
  - one zombie kind, spawned from server content and by the desk;
  - full perception from point lights, sky and block light, under the availability policy;
  - cone perception in code and module tests, not in play;
  - the hunt (nearest seen, last seen, give up, stand);
  - mobs stepping after players;
  - the night scenario;
  - the zero-allocation test;
  - the world scenario's measured tick;
  - a zombie the owner can meet on the demo server.

  No shortcuts: content is validated, allocation is static, the order is deterministic, and one code path serves client and server.
- **Narrowed out of the tracer:**
  - the chase stance on the wire (task 2);
  - wander and jumping when blocked (task 3);
  - contact and attack;
  - activity tiers and flow fields (horde);
  - a game spawn rule;
  - playable cone hunting (beam's remaining work);
  - retiring the direct mob calls from the public header (task 4).
- **What criterion 3 still needs:** the owner's verdict in play. The tracer makes it possible after task 1.

## Alternatives considered
- **A server light model of its own** (sky level from tops only, no flood). Rejected: cheaper, but it disagrees with the picture under overhangs and in caves, which breaks D-DN5S2O3ILYK6OQWP's purpose. If the flood costs too much, the remedy is computing it less often, not computing something else.
- **Lit is the target's actor light alone** (`ActorBox::actor_light`, the maximum over the body), with line of sight to the eye only. Rejected: a player whose lit hand is behind a wall but whose dark head shows would be seen. Seen has to mean the same voxel is both lit and in sight.
- **A missing input read as open sky or solid ground, as the client's `OPEN_TOPS` does for columns it does not follow.** Rejected for the server: the client draws what it has, but the server decides a hunt, and a guess there makes a sighting depend on load timing.
- **Retaining each target's flood box for the tick.** Rejected: 37³ voxels of light per player for an answer that needs one bit per body voxel.
- **Moving `Walk` into a shared module now.** Rejected for the first change: `OpacityBox::walk` uses `Walk`'s state and stepping directly, so a move must design for both consumers. A narrow query beside it gives perception the same walk at no risk to the beam.
- **A threshold for each kind.** Rejected for now: D-IKUFEJPLYD5D3JUI defines seen against the picture's curve, which is the same for every viewer. A night-sighted kind is a later mechanism that would scale the level it gets.
- **The threshold in `time.json` or a new file.** Rejected: it is a rule of perception, which only actors have.
- **Spawns as a positional list.** Rejected: D-KXNRJ3JUHPPXMNEZ allows no positional list of entries a patch could target.
- **Spawns only from content.** Rejected: a scenario phase needs a mob where and when its phase starts, and gone after it, so that the shared world's other phases measure what they measured before. The desk is how the server's own process already acts at a tick boundary.
- **A hunt module with its own server in the scenarios binary.** Rejected: a shared binary is not a shared scenario. The cost measurement belongs in the shared world, and the darkness needs the nightfall clock that only `night.rs` runs on.
- **Mobs stepping even where residency does not hold.** Rejected: it would need generation on the tick, or steps against a world the sim lacks.
- **A brain that reads the flow field now.** Rejected: there is no flow field until horde. D-T5XZ24HUDQ6WR2KP makes a dumb chase the zombie's whole mind until then.
- **A new byte for the chase stance.** Rejected: there is no room for one (L-LV4XWVD3MPHJB3NI), and the reserve is free and named.
- **Perceiving on the generation pool.** Rejected for the tracer: perception reads the sim's state between steps, and handing it off would add a tick of lag and a copy.

## Risks & open questions
- **Cost.** One perception light floods a 37³ box twice (sky and block, then carriers). With 8 lit players in a zombie's sight, that is up to 16 floods in the tick. Task 1's measured run answers whether that fits the standing 8 ms tick budget (D-NQZOY45L24TQMRQ7). If it does not, the next steps are, in order: caching a box's sky and block flood until an edit or a load changes it (the flood does not depend on the sky level), then staggering perception.
- **Memory.** Residency tops cost 1 KB per held column (25 columns per player at a 16 m reach). It is small, and counted.
- **The night window.** The nightfall set's night lasts about 55 s of wall time. If the phases do not fit in it on a loaded host, the set's overlay lengthens the night rather than the test running into dawn.

### Owner questions
Each question gives the options with the recommended one first, and the reason.

**Blocking task 1's coding:**
1. **What does seen mean in the dark?**
   - (a) `seen_from_level` 5, one level for every viewer. Recommended: moonlit open ground (level 4) draws near black under the shipped curve, so a moonlit player looks hidden and is; a candle (5) or glowstick (8) gives its carrier away. One level keeps seen tied to the one curve every player sees (D-IKUFEJPLYD5D3JUI).
   - (b) Level 4: moonlight in the open gives a player away, and only shade and caves hide.
   - (c) Level 6: a candle no longer gives its carrier away, only brighter lights do.
   - (d) A level for each kind, so a night-sighted kind is possible now.
2. **The zombie's name, model and starting values.**
   - (a) `mork.bestiary:zombie`, drawn as `skelly.bestiary/shambler`, walking 3.0 m/s (the player walks 5.0), seeing 12 m in a 120° field, giving up after 5 s, all provisional until you play it. Recommended: a walker slower than a player makes darkness a way out rather than a trap, and the values live in content, so play retunes them without code.
   - (b) The same, but nearly as fast as a player (4.5 m/s), for more threat.
   - (c) Another name or values you give.
3. **A zombie no player is near.**
   - (a) It freezes where it is until a player comes within reach, until the horde's tiers move it. Recommended: the sim holds no ground there to step on, and anything else is horde's work done early.
   - (b) It despawns after some seconds with no player near.
   - (c) Residency is also held around mobs, so they keep stepping, at the cost of memory and loads for every mob.

**For play, after task 1:**

4. **Zombies on the demo server.**
   - (a) One zombie at a fixed point near the spawn row. Recommended: one hunter is enough to judge sight, light and chase, and it is always found.
   - (b) A few (three) spread around the spawn area.
   - (c) None by default, spawned on demand by a developer tool (backlog).
5. **When it reaches a player.**
   - (a) It stops at reach and nothing happens; attack and damage stay in survival-loop. Recommended: the criterion is seen and chased, and damage pulls health and death into this slice.
   - (b) It plays its attack at reach with no damage. This is cosmetic but needs the attack on the wire.
   - (c) It damages now.

**For task 2:**

6. **The chase stance.**
   - (a) Show it, spending one reserve bit of the last-build byte. Recommended: the composer already has the aggravated stance, a player can then tell being hunted from being passed by, and it costs no byte.
   - (b) Not now: the ordinary walk is enough until horde.
