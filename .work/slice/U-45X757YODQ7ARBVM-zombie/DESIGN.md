# Design

## Problem
Milestone criterion 6 asks for the first enemy that plays by the server's rules: it sees a player only where that player is lit and in its sight, chases the player it sees, and loses one that goes dark. Today nothing but a seat steps (B-AKJYSKDQR6PKSYQO). The server has no light: no caller of `perceived`, no column tops, no carried lights. The client poses mobs only through the crowd bench's direct calls (B-TMKXP2T44GQ4IJ27). What this slice builds is the base the horde later builds on: the mob tables, the step order, perception and replication. It must not close off the horde's later needs: many mobs, activity tiers, flow fields and per-entity wire state.

## Approach

### What the server simulates, and where perception lives
- **A mob is an actor.** It is spawned into the same `ActorTable` and stepped by the same `movement::step` from a `MoveInput`, which its brain writes where a pilot writes a player's (D-PEN2IMC2LDAPWBO2, all actors play by the same rules). What a mob has beyond an actor lives in a server mobs table keyed by actor slot, sized from `capacity.actors`: its kind's sight and hunt values and its brain's state (target id and incarnation, last seen position, ticks since seen). Why: D-JVZKFAZKHJMQBQBJ's plain data in fixed mechanism tables keyed by actor handle. The horde adds tiers and flow-field steering as more tables and more systems, not as a rewrite.
- **Tick order.** Players step first. Then each mob, in actor-id order: perceive, think, step. Then the tell. Why: perception sees this tick's player positions, and a fixed order keeps the sim deterministic per build (D-276Z5EFVMZJ73CIW). The tracer draws on no randomness. Wander, when it comes, draws from its own seeded stream.
- **Every actor steps only where residency holds around it.** A mob outside every player's sim reach stalls, and the stall is counted apart from the players' stalls. Why: residency is held only around players. D-4CXQJOFPTWSCCYRH's rule, widened from players to every actor, keeps a mob from stepping into ungenerated ground. The horde's abstract tier is what later moves mobs beyond reach.
- **Perception is a pure function in core** (`mork_core`, next to the light it reads), held by module tests. The server only gathers its inputs. A viewer sees a target when some voxel of the target's body meets all four tests:
  1. it is within the viewer's sight range;
  2. it is within the viewer's field of view, around its yaw;
  3. the line from the viewer's eye to it crosses no opaque voxel, a chunk the sim does not hold counting as opaque;
  4. it is lit at or above the shared `seen_from_level` (D-IKUFEJPLYD5D3JUI).

  The tests run cheapest first. The light is computed only for a target that passes range and field of view, at most once per target per tick, and shared by every mob that asks.
- **The light is the client's light, by the same code.**
  - Sky and block light come from an `ActorBox` flood over the target's box. The server builds the box from resident chunks and from the column tops, which are the seed's tops under the sky store's heights, as the client finds them.
  - The result is read through `perceived_with` at the day's `SkyLevels` for the tick.
  - Point lights carried within the box are flooded as sources, the target's own included.
  - Cone lights come from `Beam::light_at` with residency's opacity.

  Why: D-DN5S2O3ILYK6OQWP holds one sim light model in core and the picture never darker than the sim. If the server ran a light model of its own, it would drift from what players see, and a player would be hunted while the screen shows them hidden.
- **Line of sight is the beam's walk, lifted into a shared module** (`world::sight`). `Beam::light_at` and perception both call it. Why: one walk, one tie rule, and no second voxel traversal to keep in step.
- **Residency keeps column tops for its held columns,** built on the generation pool with the chunks it loads, and sized from capacities. Why: the sim thread must not generate (D-6SOY4R5SXJMLFWWL). Asking `column_top` for every voxel column of a 37×37 box each tick costs noise for 1369 columns per target per tick, where held tops cost one lookup.

### Which values are content
Content holds every value; code holds every mechanism (PILLARS). Each kind selects its mechanisms by naming them (D-JVZKFAZKHJMQBQBJ).
- **Shared, structural:**
  - The zombie kind's key (`mork.bestiary:zombie`), numbered by sorted name (D-KXNRJ3JUHPPXMNEZ).
  - Which mechanisms a kind selects: optional `sight` and `hunt` entries on its kind. A kind with `hunt` must have `sight`. The player kind has neither.
- **Shared, tuning (full digest):**
  - `sight`: range in metres and field of view in degrees.
  - `hunt`: seconds to give up on a target lost from sight. The hunt stops at the habitus's `reach`, a value the kind already holds.
  - The kind's habitus and model (D-X2RP3UPR2HQ62XAI). The model is `skelly.bestiary/shambler`, a humanoid mob the pinned bestiary already ships.
  - `seen_from_level`, one level for every viewer, at the top of `actors.json`.
- **Server-local:**
  - Where mobs spawn: `world.mobs`, a list of kind, column and heading.
  - Each spawn is validated at load: its kind exists, has `hunt`, and the players plus the mobs fit `capacity.actors`.
- **Errors at load:** a sight range beyond `MAX_SIGHT_METRES` (a new core bound) or beyond the server's sim reach, a field of view outside (0, 360], a give-up time below one tick, a `seen_from_level` outside 1..=MAX_LIGHT, and an unknown kind in a spawn are all load errors, never silent defaults (PILLARS).

### How a zombie steps and replicates without breaking the horde
- **The brain writes a `MoveInput`.** While it sees its target, it steers yaw toward the target and walks forward until it is within `reach`. It keeps the last seen position and walks to it once the target leaves its sight. It drops the target after `give_up` seconds unseen. With no target it stands still.
  - Seeing again picks the nearest seen player, ties broken by id.
  - A target that despawns or comes back as a new incarnation is dropped.
- **Replication needs nothing new.** `Interest::select` already tells every actor in the table within a player's interest, nearest first. The zombie reaches clients as an ordinary actor record of its kind, so MAX_ACTORS and the record's 36 bytes are unchanged (L-LV4XWVD3MPHJB3NI). Per-entity horde state later needs its own decision; this slice spends no bytes of it.
- **The chase stance** (`Motion.chasing`) is the one thing a client cannot infer from the state. Task 2 carries it in the reserve D-WVI7RZ4E2DOVIKAN names, an idle bit of the last-build kind byte. It costs no byte and needs that decision's amendment. The tracer leaves it false, so the zombie walks with its ordinary gait.

### How the composer poses it on clients
Nothing on the client is new for the tracer. `capi/src/remotes.rs` already spawns a figure for whatever kind the wire names, and the kind's model in shared content makes it a `Figure::Mob`. The composer chooses its clips by role from `Motion::from_state` (D-BRIC4XEFD4VCJ7SO), and every client eases it as it eases any remote actor (D-ZCXI4AUT53R6AEKI: clients never predict remote actors). The tracer adds a test that a told actor of a mob kind is spawned as a mob figure and walks while it moves, so the criterion rests on a test rather than on an assumption.

### What the tracer narrows, against what the criteria still need
- **The tracer:**
  - one zombie kind;
  - spawns from server content at start;
  - the full perception (range, field of view, line of sight, sky, block, carried and cone light, the threshold);
  - the hunt (chase, last seen, give up, stand);
  - mobs stepping after players;
  - the scenario test;
  - the zero-allocation test;
  - the world scenario's measured tick;
  - a zombie the owner can meet on the demo server.

  No shortcuts: content is validated, allocation is static, the order is deterministic, and one code path serves the client and the server.
- **Narrowed out of the tracer:**
  - the chase stance on the wire (task 2);
  - wander when idle (task 3);
  - jumping when blocked (task 3);
  - contact and attack;
  - activity tiers and flow fields (horde);
  - a spawn rule of the game (seeded placement, night risers);
  - retiring the direct mob calls from the public header (task 4).
- **What criterion 3 still needs:** the owner's verdict in play, which only the owner gives. The tracer makes it possible after task 1.

## Alternatives considered
- **A server light model of its own** (sky level from tops only, no flood). Rejected: it would be cheaper, but it disagrees with the picture under overhangs and in caves, which breaks D-DN5S2O3ILYK6OQWP's purpose. If measurement shows the flood is too costly, the remedy is to compute it less often (once per target per tick, later staggered by tier), not to compute something else.
- **Lit is the target's actor light alone** (`ActorBox::actor_light`, the maximum over the body), with line of sight to the eye only. Rejected: a player whose lit hand is behind a wall but whose dark head shows would be seen. Seen has to mean the same voxel is both lit and in sight.
- **A threshold for each kind.** Rejected for now: D-IKUFEJPLYD5D3JUI defines seen against the picture's curve, which is the same for every viewer. A night-sighted kind is a later mechanism that would scale the level it gets. The owner may rule otherwise (question below).
- **The threshold in `time.json` or a new file.** Rejected: it is a rule of perception, which only actors have.
- **Spawning through the operator desk** (`Server::spawn`). Rejected for the tracer: content spawns serve both the tests and the owner's play by one path, and the desk would be a second way in. The desk remains the natural home of a developer's spawn tool later.
- **Mobs stepping even where residency does not hold.** Rejected: it would need generation on the sim thread, or steps against a world it lacks.
- **A brain that reads the flow field now.** Rejected: there is no flow field until horde. D-T5XZ24HUDQ6WR2KP says a dumb chase is the zombie's whole mind until then.
- **A new byte for the chase stance.** Rejected: there is no room for one (L-LV4XWVD3MPHJB3NI). The reserve is free and named.
- **Perceiving on the generation pool.** Rejected for the tracer: perception reads the sim's state between steps, and handing it off would add a tick of lag and a copy. If the measured tick is over budget, the next step is staggering, and this choice comes back only if that is not enough.

## Risks & open questions
- **Cost.** One perception light floods a 37³ box twice (sky and block, then carriers). With 8 lit players in a zombie's sight, that is up to 16 floods in an 8 ms tick (D-NQZOY45L24TQMRQ7). Task 1's measured run answers whether that fits. If it does not, the remedy is caching the sky and block flood per box until an edit or a load changes it (the flood does not depend on the sky level), then staggering perception.
- **Residency tops cost memory.** At 1 KB per held column (25 columns per player at a 16 m reach), this is small but is counted in `heap_bytes` and the block's size test.
- **Merge risk with task/beam.** Task/beam (U-5DSCAMANDQYKV3QI) is open on `cone.rs`. Lifting the walk into `world::sight` should wait for its merge, or be agreed with it.
- **Sight range against sim reach.** Line of sight treats unheld chunks as opaque, so a range beyond sim reach would silently see less than its content says. The server refuses to start when a kind's sight range exceeds its `sim_reach.horizontal_m`, an error at load like any value out of bounds.

### Owner questions (scope, feel and budgets)
1. **The zombie's name and model.** Is it `mork.bestiary:zombie`, drawn as `skelly.bestiary/shambler`? And its feel values: walk speed (proposed 3.0 m/s against the player's 5.0), sight range (12 m), field of view (120°) and give-up time (5 s)?
2. **`seen_from_level`.** The proposal is 5: deadvox's moonlit open ground (level 4) stays unseen, while a candle (5) and a glowstick (8) give their carrier away. Should moonlight hide a player? Should the level be one for all, or each kind's?
3. **Contact.** What happens when it reaches a player? The tracer stops at reach and does nothing. Attack and damage belong to survival-loop, unless you want them here.
4. **Spawning.** For the tracer and the demo server, one zombie at a fixed point near the spawn row. Is that enough for your play, and what spawn rule should the game have (seeded places, rising at night, a count per player)?
5. **Beyond reach.** A zombie no player is near freezes until one comes near (until horde's tiers). Is that acceptable for this milestone?
6. **The chase stance.** Should it show (task 2, spending a reserve bit), or is the ordinary walk enough for now?
7. **Budget.** Is perception allowed a share of the 8 ms tick, and if so, how large? Task 1 measures the cost; the cap is your call.
