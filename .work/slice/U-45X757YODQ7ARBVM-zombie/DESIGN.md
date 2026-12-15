# Design

## Problem
Milestone criterion 6 asks for the first enemy that plays by the server's rules: it sees a player only where that player is lit and in its sight, chases the player it sees, and loses one that goes dark. Today nothing but a seat steps (B-AKJYSKDQR6PKSYQO). The server has no light: no caller of `perceived`, no column tops, no carried lights. The client poses mobs only through the crowd bench's direct calls (B-TMKXP2T44GQ4IJ27; retired in task 4, D-SMS3YQGY5HXLLELU). What this slice builds is the base the horde builds on later: the mob tables, the step order, perception and replication. It must not close off the horde's needs: many mobs, activity tiers, flow fields and per-entity wire state.

## Approach

### What the server simulates, and where perception lives
- **A mob is an actor.** It is spawned into the same `ActorTable` and stepped by the same `movement::step` from a `MoveInput`, which its brain writes where a pilot writes a player's (D-PEN2IMC2LDAPWBO2, all actors play by the same rules). What a mob has beyond an actor lives in a server mobs table keyed by actor slot and sized from `capacity.actors`: its kind's sight and hunt values, its brain's state (target id and incarnation, last seen position, ticks since seen), and its optional idle wander state (`server/src/mobs.rs#Mob`). Why: D-JVZKFAZKHJMQBQBJ's plain data in fixed mechanism tables keyed by actor handle. The horde adds tiers and flow-field steering as more tables and systems, not as a rewrite.
- **One way to spawn a mob, two callers.** `Sim::spawn_mob(kind, column, heading)` stands the mob as `spawn_state` stands a player. Its callers are:
  - the server content's spawns, on world creation only, which is how a new played world gets its zombie;
  - the operator desk, which is how a scenario phase places a mob when it needs one and removes it after.

  On restart, restoration registers saved survivors directly from the checkpoint without standing-position search or respawning removed mobs (`server/src/block.rs:187–191`, `Sim::restore`).
- **The desk's mob requests keep the desk's contract.**
  - They are two more `Request`s, queued and served like the edits:
    - oldest first;
    - within `desk_requests_per_tick` a tick, a spawn weighing `desk_spawn_weight` edits;
    - one place per caller from request to reply;
    - the sim never waits on the desk.
  - **Spawn** (`Server::spawn_mob(kind, x, z, heading)`) replies with the mob's id and incarnation, or with a typed error:
    - an unknown kind;
    - a kind without `hunt`;
    - no room;
    - no place to stand within the stand search, or a column outside the world.
  - **Room for mobs.** Mobs may hold at most `capacity.actors` less `capacity.players` slots, so a mob never takes the place a joining player needs. Content spawns count against the same room.
  - **Remove** (`Server::despawn_mob(id, incarnation)`) acts only on a mob whose id and incarnation both match. A player's actor, a free slot or a stale incarnation is refused with its own error, so the desk can never unseat a player.
  - **Cost.** Standing a mob searches seed tops and reads blocks on the tick, as standing a player does, never generating a chunk. A desk spawn searches as widely as a seat of spacing 0 does, the whole of `spawn_state`'s window: its own column, then neighbouring columns up x before down, each searched down under what is built over it to the seed top.
    - **What a tick can hold.** The desk serves a budget of 24 edits a tick, one request after another, first in first out (16 actors, 8 players). A request weighs one edit, except a spawn, which weighs content `desk_spawn_weight` (D-6SOY4R5SXJMLFWWL); the first request that does not fit waits for the next tick.
      - A spawn that finds no place takes no slot, so every spawn the budget admits can search the whole window and fail.
      - A removal frees a slot for the next request in the same batch. A batch whose removals name handles known before it can therefore hold more than 8 successful spawns.
      - A spawn with no room replies before any search, and a removal is a slot write. Both are cheap.
    - **The fixture, deep and wide.** Every voxel column of the window carries solid layers from the world's top down to the seed top, spaced so that none leaves the box headroom.
      - Then `movement::stand` never stands on the stack: it descends layer by layer to the seed top in every column, and every place of the window is tried. A stack of ordinary overhangs is not enough, because `stand` takes the highest surface with room.
      - The spacing, the reach to the seed top and the opening at the last place are not assumed. A module test lays the fixture into a store and asserts the search's own tally: every place of the window tried, the steps taken, every column read down to its seed top, and no place found. With the room opened at the window's last place only, it asserts the spawn stands there.
      - The running server has no bulk path for laying voxels, so the scenario lays the fixture through the desk. For a 1.8 m box of reach 1 (a 27-column window), that is about 250 layers over 27 columns, some 6,750 edits: at least 9.4 s at 24 a tick and 30 Hz. That setup is laid before the measured rounds and is not counted in them.
    - **What is measured: stress shapes, not a bound.** The world scenario's `desk` phase runs rounds of each shape, its requests made together as the existing desk phase makes its edits, so that they share ticks:
      - as many failing spawns at the fixture as the budget holds at the spawn's weight;
      - those spawns together with the fresh-chunk edits the budget has left;
      - beside the existing budget's worth of fresh-chunk edits.

      It reports each shape's CPU per request over the phase, and a tick of the shape (spawns times the per-spawn cost; the mix as a whole per round), as the existing `desk.full_tick.cpu` is reported. The weight is chosen from the ratio of a failed spawn's cost to an edit's, and kept when the shapes it admits are judged inside `world.tick`. These are what the named shapes cost on the reference machine. They are not a bound on every tick the desk admits, and they leave out:
      - a successful placement at the window's end, and a batch of successful spawns with removals between them;
      - edits whose cost depends on the world's state, such as an edit that changes the terrain a later spawn in its tick searches;
      - the tick's work outside the desk, which the other phases measure.
    - **A batch with removals between spawns.** A module test serves the sim one prearranged batch: 8 spawns, then 8 removal and spawn pairs whose handles follow from the table's first-free-slot and incarnation rules. It asserts each reply and the table after. The scenario cannot submit this batch, because `Desk::call` waits for each reply, so it does not measure it.
- **Tick order.** Players step first. Then each mob, in actor-id order: perceive, think, step. Then the tell. Why: perception sees this tick's player positions, and a fixed order keeps the sim deterministic per build (D-276Z5EFVMZJ73CIW). The hunt draws on no randomness; idle wander draws from a per-mob deterministic stream (`server/src/mobs.rs#WanderStream::for_mob`) seeded from the world's secret and terrain seeds and the mob's actor handle, isolating each mob's wander from other mobs' chases and stalls and keeping unseen wander unpredictable to clients (D-FM5HROUS7T3JWQNK).
- **Every actor steps only where residency holds around it.** A mob outside every player's sim reach freezes where it stands until the ground around it is held again, counted apart from the players' stalls; it is neither despawned nor given residency of its own (owner, 2026-12-11). Why: residency is held only around players. D-4CXQJOFPTWSCCYRH's rule, widened from players to every actor, keeps a mob from stepping into ground the sim does not hold. The horde's abstract tier is what later moves mobs beyond reach.
- **Perception is a pure function in core** (`mork_core`, beside the light it reads), held by module tests. The server only gathers its inputs. A viewer sees a target when some voxel of the target's body meets all four tests:
  1. it is within the viewer's field of view, around its yaw;
  2. it is lit at or above the shared `seen_from_level` (D-IKUFEJPLYD5D3JUI);
  3. it is within the viewer's sight range at that voxel's light (below);
  4. the line from the viewer's eye to it is clear.
- **Sight range shrinks with worse light.** A body voxel lit at level `L` (its perceived light, carried lights included) is seen out to
  - `range(L) = 0` below the threshold `t` (`seen_from_level`);
  - `range(L) = R × (s + (1 − s) × (L − t) / (MAX_LIGHT − t))` from `t` up, where `R` is the kind's `sight.range_m` and `s` the shared `seen_range_at_threshold`; at `t = MAX_LIGHT` the range is `R`.

  So the range runs linearly in level from `s × R` at the threshold to the full `R` at level 15, open ground at noon.
  - **Why linear in level:** the picture's curve draws equal steps on screen down to black (D-POPK6KKQKG2YHS3Z), so a step of level is a step of what a player sees, and the range falls with it. The curve's exponent is local to each client (D-IKUFEJPLYD5D3JUI), so the server cannot read the picture's brightness itself; the level is what both agree on.
  - **What it makes of the base night** (moon `sky_level` 4, `sky_floor` 2; `R` 12 m, `s` 0.4, provisional): a moonlit player in the open (level 4) is seen within 4.8 m; one under an overhang (the floor, 2) or in a cave (0) is not seen at all; a candle's carrier (5 at the eye) within 5.5 m; a glowstick's (8) within 7.4 m; by day in the open, the full 12 m. Carrying a light buys sight at the price of being seen from further, and never as far as by day.
  - **Data in content, cost bounded.** `t` and `s` are shared values in `actors.json`, `R` a kind's own. At load, core turns each kind's `R` with `t` and `s` into a table of 16 squared ranges, one per level, so the test is one lookup and one compare per voxel, with no float formula and no allocation on the tick. Nothing floods more than before (Scratch, below).
- **The order of the tests.**
  - First, a cull without light: if no body voxel lies within the full range `R` and the field of view, the target is out of sight and its light is not computed.
  - Otherwise the target's light is taken from the per-tick table, computed at most once a tick per target (Scratch, below).
  - Then, per voxel, every test on that same voxel: in the field of view, lit at or above `t`, and within `range(L)`. The cull only says some voxel could pass; it never stands in for a voxel's own field test, so a target straddling the field's edge, dark inside it and lit outside it, is not seen.
  - Last, the line of sight, walked only for voxels that passed all three, as the walk is the dearest test.

  The cull keeps every target the old order left unlit unlit, except one within range and view but behind a wall, whose light is now computed. That stays within the bound of one light per target a tick, which the measured hunt phase already takes as its worst case (eight players lit every tick).
- **The light is the client's light, by the same code.**
  - Sky and block light come from an `ActorBox` flood over the target's box, read through `perceived_with` at the day's `SkyLevels` for the tick.
  - Point lights carried within the box are flooded as sources of one flood, the target's own included. The maximum of single-source floods equals one multi-source flood, so this is the light the client merges.
  - Cone lights come from `Beam::light_at` with residency's opacity.

  Why: D-DN5S2O3ILYK6OQWP holds one sim light model in core and the picture never darker than the sim. If the server ran a light model of its own, it would drift from what players see, and a player would be hunted while the screen shows them hidden.
- **Cone perception is built and module-tested; this slice's scenarios hunt by point lights.** Task/beam has since closed (2ae57f3a); the flashlight has been in content since night (82a90e40), while this slice's night phases stay on candle and glowstick light.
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
  - one 4-bit level per voxel of the body's span, its perceived light, sized from `MAX_BODY_VOXELS`³ (365 bytes at most; about 5.8 KB over 16 actors). A level rather than a lit bit, since the range a voxel is seen at depends on its level and on the viewer's kind;
  - the world's light of each voxel of the body, one byte each, `MAX_BODY_VOXELS`³ (729 bytes per actor), made by the sky and block flood before the sky level, carried lights and beams are laid over it, with a flag that says it is made and for which body;
  - the residency revision it was made at, which moves whenever a chunk is held or edited and whenever a sky edit moves a column's top.

  A mob asking about a target whose entry is for an earlier tick or another incarnation computes it once; every later mob that tick reads the levels. A target whose body and revision are those of its kept world light is relit from it, with no flood, and no box is laid unless a carried point light needs one. No whole flood box is retained per target.
- **What perception counts.**
  - `perception_lights` counts successful light evaluations: a target whose inputs were all held and whose light was computed.
  - `perception_unavailable` counts attempts that found an input missing.
  - **The denominator is `hunt_ticks`.** It counts every completed tick on which at least one mob is in the table, whatever that tick did: perceived, stalled, unavailable or nothing to do. A tick on which a hunter skipped its pass still counts, so it shows as a shortfall.
  - **One atomic word.** `hunt_ticks` and `perception_lights` are published together as one `u64`: ticks in the high 32 bits, lights in the low 32. Each field wraps on its own, and a reader takes each field's difference with wrapping subtraction. A window is valid while it holds fewer than 2³² of either. At 30 Hz with eight players lit each tick, the lights field wraps after about 207 days and the ticks field after about 4.5 years. Both are far longer than any measured window.
  - The word is new, written once per tick by the sim with a relaxed store, so the sim neither waits nor allocates. The existing lifetime counters are not narrowed to fit it.
  - **What it proves.** With the cache, a tick computes at most one light per player. Over a window, lights equal to the players times `hunt_ticks` therefore shows that every completed tick of the window lit every player.
  - **Its limits.** A window must hold a positive, stated minimum of ticks, so equality never passes vacuously. `perception_unavailable` is a separate counter, so a phase reads it at bounds that enclose the whole judged window: before the hunter is spawned and after it is removed.
- **What each mob perceived is kept.** A verdict table holds one entry per viewer slot and target slot, `capacity.actors`² entries, made with the block. A mob's perception pass writes the entry of each target it evaluated:
  - the tick;
  - the viewer's and the target's incarnations;
  - the verdict, in the order of the tests: unavailable; out of sight (no body voxel within the full range and in view, so no light computed); dark (the light computed, no voxel lit enough for its distance); hidden (some were, none in line of sight); or seen;
  - the body voxels lit at or above the threshold, counted, where the light was computed.

  An entry is never cleared. One whose tick or incarnations do not match is simply not a verdict for that pair now.
- **A read of perception for tests and the operator.** The desk gains one more state read, beside `EditedState` and `ColumnState`: `Server::perception(mob, target)`, where each of the two is an id with its incarnation.
  - It takes a place in the desk's queue and counts against `desk_requests_per_tick`, as the other reads do.
  - The desk is served at the start of a tick, before any mob perceives. So the table holds the last completed tick's verdicts, and the read copies one entry. It never recomputes perception from the mob's current pose, which has moved since. The read adds no lock and never makes the sim wait; it is answered under the desk's existing non-blocking `try_lock`, as every desk request is.
  - It replies with the last completed tick's number and one of:
    - no such mob: the id is out of range, its slot is free or holds a player rather than a mob, or the incarnation differs;
    - no such target: the id is out of range, its slot is free, or the incarnation differs. Any actor is a valid target, a player above all, since players are what mobs hunt;
    - not evaluated: the entry is from an earlier tick or for other incarnations;
    - the entry's verdict and lit count.
  - A reused slot answers for the incarnation asked: a stale handle gets "no such mob" or "no such target", never the new occupant's verdict. The current 5-bit incarnation wrap is a known server-identity defect (B-DB445PHF25GQVI2G, against D-JVZKFAZKHJMQBQBJ and D-WVI7RZ4E2DOVIKAN), not an accepted server limit.

  Why: the server's inputs are the authority on whether a player was dark. The client's figure light is computed from the chunks that client holds, so it can miss an emitter the server holds (the test worldgen's buildings carry lamps), and it lags its own relighting.
- **Memory.** The mobs table, the light table, the verdict table, the scratch and the residency tops are all counted in `heap_bytes` and in the block's size test. The counting-allocator test holds that ticks with a hunting mob allocate nothing (D-PSG42SGCEEZ762OS, D-NQZOY45L24TQMRQ7).

### Which values are content
Content holds every value; code holds every mechanism (PILLARS). Each kind selects its mechanisms by naming them (D-JVZKFAZKHJMQBQBJ).
- **Shared, structural:**
  - The zombie kind's key (`mork.bestiary:zombie_1`), numbered by sorted name (D-KXNRJ3JUHPPXMNEZ). The name carries its variant, so later zombies sit beside it as `zombie_2` and on without a rename that would renumber kinds (owner, 2026-12-11).
  - Which mechanisms a kind selects: optional `sight`, `hunt`, and `wander` (`core/src/content/actors.rs#WanderContent`) entries on its kind. A kind with `hunt` must have `sight`. Selecting `wander` is structural so worlds agree on which kinds roam (changing it alters the content's structural identity and requires a fresh save). The player kind may have none of `sight`, `hunt`, or `wander` because players are pilot-driven.
- **Shared, tuning (full digest):**
  - `sight`: range in metres at full light, and field of view in degrees.
  - `hunt`: seconds to give up on a target lost from sight. The hunt stops at the habitus's `reach`.
  - `wander`: `pace_m_per_s`, `pause_min_s`, `pause_max_s`, and `radius_m` (all tuning so feel adjusts without invalidating saves). `mork.bestiary:zombie_1` selects `wander` for the owner's `speed-tells` rule (2026-12-13: slower idle travel and slack pauses distinguish wandering from the 3.0 m/s chase while moving, `content/packs/mork.bestiary.ts`), whereas `mork.test:hunter` omits `wander` so sight-and-light and allocation scenarios stay isolated (`content/packs/mork.test.ts`).
  - The kind's habitus and model (D-X2RP3UPR2HQ62XAI). The model is `skelly.bestiary/shambler`, a humanoid mob the pinned bestiary already ships.
  - `mork.bestiary:zombie_1`'s values (owner, 2026-12-11, provisional until played): walking 3.0 m/s (the player walks 5.0), seeing 12 m at full light in a 120° field, giving up after 5 s; wandering slowly with slack pauses within its home radius (`content/packs/mork.bestiary.ts`).
  - At the top of `actors.json`, one pair for every viewer:
    - `seen_from_level`, 4 in the base set (owner, 2026-12-11);
    - `seen_range_at_threshold`, the share of a kind's range at which a voxel lit exactly at the threshold is seen, 0.4 in the base set (provisional).
  - The test pack sets both itself, so that retuning the base set moves no test.
- **Server-local:**
  - `world.mobs` is a keyed map of namespaced spawn names to a kind, a column and a heading, as D-KXNRJ3JUHPPXMNEZ asks of any entries a patch could target.
  - The spawns are made in sorted-key order, which is also their deterministic order.
- **Errors at load (PILLARS):**
  - a sight range beyond `MAX_SIGHT_METRES` (a new core bound) or beyond the server's `sim_reach.horizontal_m`;
  - a field of view outside (0, 360];
  - a give-up time below one tick;
  - a `seen_from_level` outside 1..=MAX_LIGHT;
  - a `seen_range_at_threshold` outside (0, 1], since at 0 a voxel lit at the threshold would never be seen;
  - the player kind selecting any of `sight`, `hunt`, or `wander` (`core/src/content/actors/validate.rs#ActorsContent::validate`);
  - invalid `wander` values (`core/src/content/actors/validate.rs#WanderContent`): non-positive `pace_m_per_s` or `pace_m_per_s` past `habitus.walk_speed`; `pause_min_s` outside `(0, MAX_WANDER_PAUSE_S]`, below one tick at `tick_hz`, or shorter than the ticks a mob needs to brake to rest from `habitus.walk_speed` (so every leg starts from rest and stall detection does not false-trigger); `pause_max_s` outside `[pause_min_s, MAX_WANDER_PAUSE_S]`; `radius_m` outside `(WANDER_ARRIVAL_M, MAX_WANDER_RADIUS_M]`, or leaving `radius_m` after braking or `goal_radius_m` at `tick_hz` at or below `WANDER_ARRIVAL_M`;
  - a habitus whose gravity is too small to reduce a positive `jump_speed` in one tick at `tick_hz` (`core/src/content/habitus.rs#MorkHabitus::validate_against_tick`), because `movement::jump_clears_step` traces a jump's apex tick by tick and such a jump would never fall back;
  - a spawn whose kind is unknown or has no `hunt`;
  - more spawns than the mobs' room (`capacity.actors` less `capacity.players`).

### How a zombie steps and replicates without breaking the horde
- **The brain writes a `MoveInput`.**
  - Each tick its target is the nearest player it sees, ties broken by id. The target is replaced when a nearer one is seen, and dropped when it despawns or comes back as a new incarnation.
  - While it sees a target, it steers yaw toward it and walks forward until within `reach`, where it stops and nothing happens: attack and damage are survival-loop's (owner, 2026-12-11).
  - When no player is seen, it walks to the last seen position of its last target and stands there. It forgets that position after `give_up` seconds unseen. When a chase ends (target despawned, incarnation changed, or `give_up` elapsed), a wandering mob re-anchors its home at its current position in a fresh slack pause (`server/src/mobs.rs#WanderState::reset_at`), avoiding cross-map treks back to spawn while making give-up readable.
  - With nothing to hunt, a kind selecting `wander` alternates slack pauses and slow legs to goals drawn within `goal_radius_m` of its home anchor from its own seeded stream (`server/src/mobs.rs#WanderState::step_intent`), abandoning a leg that stalls against an obstacle (`after_step`) or times out; a kind without `wander` stands still.
  - While chasing and driving forward on the ground, a mob jumps only when a horizontal step is blocked past `step_height` and its habitus's bounded jump apex clears the ledge with headroom within the held neighbourhood (`core/src/movement.rs#jump_clears_step`, `server/src/sim.rs#Sim::step_mob`). Idle mobs never jump, keeping calm shambling distinct from chasing. Under `D-4DJW22T654YXHX4K`, `mork.bestiary:zombie_1` (`content/packs/mork.bestiary.ts`) has `step_height` 0.6 m so it auto-steps 1-voxel rises without jumping, while its `jump_speed` 6.0 at `gravity` 24.0 reaches an apex of ~0.65 m (< 1.0 m), so 2-voxel walls stay unclimbable and `zombie_1` never jumps on whole-voxel terrain. The climb is for kinds whose jump apex clears two voxels, and for kinds with a sub-voxel `step_height`, which jump a 1-voxel rise rather than step it.
- **Replication needs nothing new.** `Interest::select` already tells every actor in the table within a player's interest, nearest first. The zombie reaches clients as an ordinary actor record of its kind, so MAX_ACTORS and the record's 36 bytes are unchanged (L-LV4XWVD3MPHJB3NI). Per-entity horde state later needs its own decision; this slice spends none of it.
- **The chase stance** (`Motion.chasing`) is the one thing a client cannot infer from the state, and it is shown, so a player can tell being hunted from being passed by (owner, 2026-12-11). Task 2 carries it in the reserve D-WVI7RZ4E2DOVIKAN names, an idle bit of the last-build kind byte. That costs no byte but amends that decision. The tracer leaves it false, so the zombie walks with its ordinary gait.

### How the composer poses it on clients
Nothing on the client is new for the tracer. `capi/src/remotes.rs` already spawns a figure for whatever kind the wire names, and the kind's model in shared content makes it a `Figure::Mob`. The composer chooses its clips by role from `Motion::from_state` (D-BRIC4XEFD4VCJ7SO), and every client eases it as it eases any remote actor (D-ZCXI4AUT53R6AEKI: clients never predict remote actors). The tracer adds a test that a told actor of a mob kind is spawned as a mob figure and walks while it moves, so the criterion rests on a test.

### Where the tests live
Behaviour that needs a server is a phase of a shared scenario first.
No test adds a server.
- **The shared world** (`server/tests/world.rs`'s crowd and its measured `scenario::world`) runs on the test set's day, which stands at noon. Its new `hunt` phase does two jobs:
  - it measures perception's cost with every player lit by the sky;
  - it is the daylight control: the hunter closes on the nearest player by sky light alone, with every hand emptied, as the test set's spawn kit starts each player wielding a glowstick.
- **Eight players for the measurement.** The measured run seats seven crowd players until the viewer joins, after the `desk` phase.
  - The hunt is the scenario's last phase, on a crowd of its own: after the viewer's phases the viewer and the seven walkers leave, and eight fresh players join near the spawn and gather, so that every earlier phase keeps its setup. The walkers cannot be gathered for a sight shorter than their spread.
  - Two phases run on those eight players with empty hands: `stand8`, the baseline with no hunter, and `hunt`.
- **Darkness** joins `night.rs`'s `every_client_sees_the_glowstick_wielded` as phases after its own checks.
  - That test already sets up what the hunt needs: one server on the nightfall set, a watcher and a carrier who both wield the spawn kit's glowstick, the carriers' light slots, the figures' actor light, and a lamp placed by the desk.
  - Its constraints are met, not avoided:
    - the hunt phases begin by setting the lamp's voxel back to air, so it lights nobody;
    - the test is renamed to say both halves, with its `servers.txt` line following the name;
    - its existing light assertions stay, before the hunt phases.
  - **Lit and dark are judged on the server's inputs**, through the desk's perception read, not on the watcher's figure light. The watcher holds only some of a body's 64-chunk light box. A missing chunk is laid from tops with no emitters, and the test worldgen's buildings carry lamps. The figure light also trails its own relighting.
  - **Barriers.** A phase judges only reads taken after the change it waits on has reached the sim.
    - A move or a hand shows in the actors frames. Reads count only when their tick is later than the frame's tick.
    - A voxel edit (the lamp's removal) shows in no actors frame. The desk edit's reply acknowledges it: the edit was applied at the start of a tick, before that tick's perception. A perception read taken after that reply names a completed tick, the barrier, and only reads whose tick is later than the barrier are judged. Whichever tick served the edit, every judged read then comes from a tick that perceived the edit.
  - Each judgement also requires the target to have been evaluated with its inputs available, so "did not chase" cannot pass because perception had nothing to read.
  - The other `night.rs` tests are unsuitable: they watch the sky's fall, or a character's kit across sessions, or count the watcher's allocations, none of which a hunting mob may disturb.
- **What the test set's night shows.** The test pack's night is level 2 with floor 0, below its threshold of 4, so in these phases open ground is dark and only a carried light makes a player seen. The base set's moonlit open ground (level 4, seen at a shorter range) is held by core's module tests on the base night's `SkyLevels`, not by a phase.
  - Two carried lights of the test kit show the range rising with light: a carrier beyond the candle's range but within the glowstick's is dark with the candle and seen with the glowstick.
  - The test reads every distance it places players at from core's range table for the hunter's kind, not from a figure.
- **The night window, derived.** The nightfall set's night is a single phase at 14:00, which `Day::sky` interpolates back toward the noon phase from the moment it is reached. With `seen_from_level` 4, the open sky (sim level, floor 0) is below the threshold from about 4.2 s after a noon start, and back at it about 13.5 s after: some 9 s, too short for the phases with joins and walks.
  - The set's overlay therefore authors a second night phase at 10:00 at the night's level, before the noon day. Night then holds at level 2 from 14:00 to 10:00, and the level is below 4 for some 51 s of wall time.
  - The other night tests are unaffected:
    - `night_falls_on_the_servers_clock` finds the same first night tick, and the sky still never rises before it;
    - the sky watch's two seconds fall as before;
    - the kit tests and the figures' actor light do not read the level.
  - The test computes its window from `Day::sky_at` and the threshold rather than trusting a figure: the first and last ticks whose `sim_levels().level` is below `seen_from_level`.
  - Each phase starts only once the inputs it reads are settled: the players stand, and the server's perception read reports each target evaluated with its inputs available, at a tick after the last change. Each phase also checks that it ended before the window's last tick, so a slow host fails by name instead of running into dawn.

### What the tracer narrows, against what the criteria still need
- **The tracer:**
  - one zombie kind, spawned from server content and by the desk;
  - full perception from point lights, sky and block light, under the availability policy;
  - cone perception in code and module tests, not in play;
  - the hunt (nearest seen, last seen, give up, stand);
  - mobs stepping after players;
  - the night phases;
  - the zero-allocation test;
  - the world scenario's measured tick;
  - one zombie at a fixed point near the demo server's spawn row, for the owner to meet (owner, 2026-12-11).

  No shortcuts: content is validated, allocation is static, the order is deterministic, and one code path serves client and server.
- **Narrowed out of the tracer:**
  - the chase stance on the wire (shipped in task 2);
  - wander and jumping when blocked (shipped in task 3);
  - contact and attack;
  - activity tiers and flow fields (horde);
  - a game spawn rule;
  - playable cone hunting (task/beam closed at 2ae57f3a, outside this slice's night phases);
  - retiring the direct mob calls from the public header (shipped in task 4: the bench's crowd moved into the core, D-SMS3YQGY5HXLLELU).
- **What criterion 3 still needs:** the owner's verdict in play. The tracer makes it possible after task 1.

## Alternatives considered
- **A server light model of its own** (sky level from tops only, no flood). Rejected: cheaper, but it disagrees with the picture under overhangs and in caves, which breaks D-DN5S2O3ILYK6OQWP's purpose. If the flood costs too much, the remedy is computing it less often, not computing something else.
- **Lit is the target's actor light alone** (`ActorBox::actor_light`, the maximum over the body), with line of sight to the eye only. Rejected: a player whose lit hand is behind a wall but whose dark head shows would be seen. Seen has to mean the same voxel is both lit and in sight.
- **A missing input read as open sky or solid ground, as the client's `OPEN_TOPS` does for columns it does not follow.** Rejected for the server: the client draws what it has, but the server decides a hunt, and a guess there makes a sighting depend on load timing.
- **Retaining each target's flood box for the tick.** Rejected: 37³ voxels of light per player for an answer that needs one 4-bit perceived level per body voxel.
- **Moving `Walk` into a shared module now.** Rejected for the first change: `OpacityBox::walk` uses `Walk`'s state and stepping directly, so a move must design for both consumers. A narrow query beside it gives perception the same walk at no risk to the beam.
- **A threshold for each kind.** Rejected for now: D-IKUFEJPLYD5D3JUI defines seen against the picture's curve, which is the same for every viewer. A night-sighted kind is a later mechanism that would scale the level it gets.
- **One sight range whatever the light**, the design before the owner's answer. Rejected by the owner (2026-12-11): worse light should impair sight, not only switch it off at a threshold.
- **A table of 16 range shares, one per level, in content.** Rejected: it frees any shape, but its zeros restate the threshold, a second source for one rule, and a patch could only replace it whole. Two values give the owner's rule; a shape the line cannot give is a later change to the mechanism.
- **The range from the picture's brightness**, the level's share raised to the curve's exponent. Rejected: the exponent is each client's local view setting, which the server never has (D-IKUFEJPLYD5D3JUI), and levels are already even steps on screen.
- **A range curve for each kind.** Rejected for now, as the threshold for each kind is: the kind's `R` already scales it, and a night-sighted kind is a later mechanism.
- **The threshold in `time.json` or a new file.** Rejected: it is a rule of perception, which only actors have.
- **Spawns as a positional list.** Rejected: D-KXNRJ3JUHPPXMNEZ allows no positional list of entries a patch could target.
- **Spawns only from content.** Rejected: a scenario phase needs a mob where and when its phase starts, and gone after it, so that the shared world's other phases measure what they measured before. The desk is how the server's own process already acts at a tick boundary.
- **A hunt module with its own server in the scenarios binary, or a new night test.** Rejected: a shared binary is not a shared scenario. The cost measurement belongs in the shared world, and `night.rs`'s glowstick test already has the night clock, the two carriers and the light observations the darkness phases need.
- **Starting the night test's server at a chosen game time.** Rejected: the set's own clock, given an authored night plateau, needs no new support option, and it keeps one time control for every night test.
- **Judging lit and dark from the client's light** (`MorkActorLight` maxima and carried-grid samples). Rejected:
  - the maxima are not each voxel's combined light;
  - a watcher holding the whole light box of every body would need some 64 chunks a body;
  - even then, a result is only as fresh as the client's relighting.

  The server's own assembled inputs are the authority, and the desk already reads server state for tests.
- **Mobs stepping even where residency does not hold.** Rejected: it would need generation on the tick, or steps against a world the sim lacks.
- **A brain that reads the flow field now.** Rejected: there is no flow field until horde. D-T5XZ24HUDQ6WR2KP makes a dumb chase the zombie's whole mind until then.
- **A new byte for the chase stance.** Rejected: there is no room for one (L-LV4XWVD3MPHJB3NI), and the reserve is free and named.
- **Perceiving on the generation pool.** Rejected for the tracer: perception reads the sim's state between steps, and handing it off would add a tick of lag and a copy.

## Risks & open questions
- **Cost.** One perception light floods a 37³ box twice (sky and block, then carriers). With 8 lit players in a zombie's sight, that is up to 16 floods in the tick. Task 1's measured run answers whether that fits the standing 8 ms tick budget (D-NQZOY45L24TQMRQ7). It did not (13.4 ms at the 99th percentile on the reference machine), so the first step is taken: the sky and block flood is kept until an edit or a load changes it (the flood does not depend on the sky level). A target that moves still floods at each new voxel; staggering perception is the step after.
- **Memory.** Residency tops cost 1 KB per held column (25 columns per player at a 16 m reach). It is small, and counted.
- **The night window.** The authored plateau gives some 51 s of wall time below the threshold. If the phases do not fit in it on a loaded host, each phase's window check fails by name. The remedy is a longer plateau in the overlay.

### The owner's answers (2026-12-11)
The sheet drive-calls/2026-12-11-zombie, answered; the design above is written to them.
1. **seen-level: 4**, not the recommended 5, tunable in content. The owner: "this is ofc tunable; but we want to encourage use of flashlights etc, but thoughtfully. Nevertheless, sight range is impaired by worse lighting conditions wrt visibility too". So a moonlit player in the open is seen, at a shorter range; shade and caves still hide; a carried light makes its carrier seen from further away. The light-dependent range is new with this answer (Approach, Sight range shrinks with worse light).
2. **zombie-values: shambler-slow**, as `mork.bestiary:zombie_1`, drawn as `skelly.bestiary/shambler`: 3.0 m/s, 12 m at full light, a 120° field, giving up after 5 s. The owner named it `zombie_1` because a bare `zombie` would confuse once variants are added; the repo's keys are `<content pack>:<name>` (D-KXNRJ3JUHPPXMNEZ), so the owner's `mork.bestiary.zombie_1` is read as the pack `mork.bestiary` and the name `zombie_1`.
3. **no-ground: freeze.** A mob without held ground around it stands where it is until the ground is held again.
4. **at-reach: stop.** It stops at reach and nothing happens; attack and damage stay survival-loop's.
5. **demo-zombies: one-fixed.** One zombie at a fixed point near the demo server's spawn row.
6. **chase-stance: show.** Task 2 carries the chase bit.

### Left to the owner's play
- `seen_range_at_threshold` 0.4 and the line's shape: a moonlit player in the open is seen within 4.8 m of a 12 m zombie, a candle's carrier within 5.5 m, a glowstick's within 7.4 m. The candle adds little over open moonlight; what it gives away is a player in shade or a cave, who would otherwise not be seen at all.
- Full range only at level 15 means daytime shade (under a roof, in a forest) also shortens the zombie's sight.
