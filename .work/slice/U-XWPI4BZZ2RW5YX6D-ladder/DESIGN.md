# Design

## Problem

The horde milestone promises that a player can get away from a crowd. Its rung 3 makes a ladder that way out: a
player climbs, and zombie_1 does not follow (D-5QXBUJ72AO4XZ4JQ).

Nothing is climbable today:
- a block is solid or not;
- the movement modes are walk, fly and fly-through;
- generated buildings have no way between storeys (`worldgen::Building::block`).

So the only escape from a zombie is the devtools' flight.

The slice must keep these true:
- the same rules for players and mobs, with the server authoritative and the client predicting its own player;
- the ability lives in the body's habitus, not in `NavigationContent`, which flow is changing;
- static pools and a deterministic step (D-PSG42SGCEEZ762OS, D-276Z5EFVMZJ73CIW).

The owner ruled on three design sheets on 2026-12-18 (`drive-calls/ladder`, `ladder`, `ladder-2` and `ladder-3`).
Their rulings:
- **F attaches on a 0.5 s hold, and a press of F lets go.** As a general rule, a key's press and its hold are two
  binds that exclude each other.
- **Forward climbs and back descends**, whatever the camera faces. There is no strafe.
- **The climb ends standing on the ladder's top**, from which the player walks off.
- **One continuous shaft per building.** Walking off works only at the roof, and leaving partway up is a jump. Later,
  stairs will connect most floors, and ladders only the top one or two.
- **The ladder is a thin face against a wall, with rungs cut in the shader.**
- **On a ladder the body turns to the wall**, and the head turns where the player looks.
- **Every generated building gets a ladder shaft**, so the world's version moves. A roof that terrain covers is accepted.
- **Per-class graph edges leave the slice.**

## Approach

A ladder is a shape of block. A body whose habitus can climb, and whose player holds F on a ladder's face in reach,
enters the Climb mode. While in Climb, the shared step moves it along the ladder and lets it go.

At the ladder's top run, the top bears a body as a floor does. So the climb ends with the body standing, walking,
on the ladder, and it walks off.

The shared step decides all of this, and everything it reads is in the state the server sends the client about its
own player. So the server rules on the climb and the client's replay predicts it, with no new machinery.

The client resolves F's press and hold into two separate actions before anything reaches the step. An input that
carries one keeps its place, as a build does, so the sim never times a key and sees each action once, in order.

### The block's shape and facing

Every block gets a required, structural content field `shape`, either `cube` or `ladder`.
- Facing k is k quarter turns of yaw, with 0 facing +z. It is the way a climber on the ladder faces, toward the
  wall.
- `MorkBlock` gains a `shape` byte: 0 means a cube, and 1 to 4 mean a ladder facing k−1.
- Shape is structural (D-4LRBHAGACUTIZZP6's test): the mesh, stored light and collision follow it.
- A ladder must be neither solid nor opaque, and load refuses one that is. The box has to enter its voxel, and light
  and sight pass through it. So climbability needs no separate flag: the ladder shape is the thing that is climbable.
- This follows the stair draft's contract (`draft/stair-blocks`, 0e76b35d), so stairs later add values 5 to 8 and
  reuse the expansion.

**Expansion**, done once at load:
- Each ladder entry `<pack>:<name>` becomes four keys, `<pack>:<name>_pz`, `_px`, `_nz` and `_nx`, before ids are
  ranked. An id is still a key's bytewise rank (`blocks.rs`), so the facings' ids do not follow facing order.
- Everything that needs a facing resolves it by name, through one mapping from (entry, facing) to id. That one
  mapping serves colours, identity, the save's palette and the worldgen role. After expansion the bare entry has no
  id.
- Load refuses an expanded key that collides with another entry. It also refuses a palette that exceeds 63 non-air
  ids once expanded.

The facing lives in the id because ids already reach every place a facing is needed: the replica, the save's
palette, the mesher and the step. Nothing new crosses the wire or enters the save. The four ids cost four of the
palette's 64, and the base set's packs use 7 today. The build kit already cannot place a ladder, because placing
needs a solid block (`block.rs` `placeable`).

### A ladder's run and its top

A run is the unbroken column of ladder voxels of one facing. Its top is the highest of them: the one with no ladder
of that facing above it.

**A run's top bears a body that is not in Climb, as ground does, from above only.** It is a one-way floor at the top
voxel's top face:
- a downward move stops there when the box's feet started at or above that face;
- upward and sideways moves ignore it, and so does the step-up.

This is the same rule for every body: a mob walking over a ladder's top stands on it too. A body in Climb ignores
it, so it can climb up through a top and down from one.

The top is what the owner's walk-off stands on. In a generated building the shaft is one run, so its only top is
at the roof (see Worldgen v3).

**Movement's probes and the graph's are kept apart.** The graph scans rests and edges with the same
`Collider::slide`, `walk` and `overlaps` as movement (`server/src/nav/graph.rs` `scan`, `transition`). A top in
those would give the graph rests that take no solid clearance. That breaks the capacity bound that
`found.get_mut(count).expect(..)` relies on (`BodyClass::levels`). So:
- `Collider::slide`, `walk` and `overlaps` stay solid-only. The graph calls only these, so it sees a top as air.
- The one-way floor is a separate downward probe, `Collider::fall`. It needs `S: Solids + Ladders`, and only
  `step`'s gravity move and its grounded check use it.
- Ladders are answered by a trait of their own, `Ladders { fn ladder(&self, voxel) -> Option<Facing> }`, not by a
  method on `Solids`. So the graph's `Solids` stay as they are.

`step` takes `S: Solids + Ladders`. Every `Solids` given to `step` implements `Ladders` explicitly, with no default
and no blanket impl. Navigation has one such caller: `server/src/nav/tests/proof.rs` steps the `Scene` of
`server/src/nav/tests.rs`. So that file is the one nav fixture edit: `impl Ladders for Scene`, answering none.
`server/src/nav/tests/price.rs`, `graph.rs`, `routes.rs` and `field.rs` are untouched.

### The thin face (look and light)

A ladder voxel draws none of its cube faces. It draws one panel in their place, built as the wall's face toward the
ladder would be:
- its plane is the wall's plane, which is its geometric origin;
- its normal points away from the wall;
- the ladder voxel is its lighting front, so its corner light and AO are sampled around the ladder voxel, as the
  wall's face would sample them.

A quad bit, taken from the free bits 26 to 31, marks the panel. The vertex stage pulls it a small gap off the wall,
toward its normal. The fragment stage cuts the rungs: it discards between rungs, from the panel's coordinates. The
fragment's carried light, sampled half a voxel out from the face, lands in the ladder's own voxel. So both the baked
light and the carried light match the wall behind the panel.

**Ladders are drawn apart from the rest of the terrain.** A fragment stage that can discard keeps the GPU from
writing depth before it shades, for every fragment it draws. Drawn in the one terrain pipeline, the cut cost all
terrain 0.6 to 0.8 ms of gpu-terrain p99 (11 to 16 %) on the reference machine with no ladder in the world, and
terrain's headroom is small. So:
- The mesher's ladder quads, already last, start a mesh page of their own, and the page header's free top bit marks
  it. A page is the split because the header has that one bit free, and a run would need padding quads that draw
  nothing; the draw cost is the same, as an empty run is never listed. A chunk with ladders takes at most one page
  more, and a worker's scratch is sized for it, as nothing grows once the core is frozen.
- The cull lists the runs of ladder pages apart from the others, in the same pass.
- The terrain shader is one source built twice. Without `LADDERS` it has no pull and no discard, and draws every
  other page. With `LADDERS` it draws the ladder pages, in a second draw after the terrain, made only
  when a ladder run is listed. So with no ladder in view, terrain costs what it did before ladders.

A run's top voxel also draws its top face, with the same rungs, lit from the voxel above. That shows a walker where
the ladder bears. Seen from below it is one-sided, so a climber looks up through it.

The mesher needs to know each voxel's shape. `LightVolume::lay` already takes the block table, so it records a shape
byte per voxel, as it records opacity. The fine mesh, the coarse mesh and `has_faces` read it from there.

Other details:
- `has_faces` counts the panel and the top.
- The coarse mesh treats a ladder as air, and never picks it as a cell's block. It is never opaque, so no far cover is
  lost.
- Only the front is drawn, so a ladder whose wall is removed shows nothing from behind. That is accepted for the
  tracer.
- The shader copy tests in `mesh.rs` follow the vertex and fragment changes.

### Climbing as a body ability

`MorkHabitus` gains an optional `climbing` part `{ speed, climb_speed, acceleration, reach }`. A body without the
part never attaches to a ladder, whatever its input says. That body rule is what makes the rule the same for players
and mobs. zombie_1 has no part.

It is a part of its own rather than a flight-shaped reuse, because the controls differ from flight's: forward climbs,
and yaw is ignored.

The values are tuned in play:
- speed 1.5 m/s, which is how fast the climber is pulled onto the ladder;
- climb_speed 2.0 m/s;
- acceleration 20 m/s²;
- reach 0.5 m, which is how far from the box a ladder can be taken.

`highest_speed` and `validate_against_tick` count the part. Only the player's body and the test pack's own player
get it.

### Climb, a movement mode

`MorkMovementMode::Climb = 3` takes the two mode bits' spare value, which amends D-WVI7RZ4E2DOVIKAN.

Unlike flight, Climb is entered and left by `step` itself, not by a mode the client asks for. That is what lets the
replay predict it: the replay applies no mode asks.
- `stepping_mode` keeps Climb while walking is asked. An admitted ask to fly leaves the ladder.
- `MorkModeAdmission` gains `ByMovement`, a value meaning "entered by movement, never asked". The welcome's
  admissions grow to four. A direct ask for Climb is refused and counted, like any other refusal.
- Climb is never grounded and never saved: a join re-enters walking (D-O6BDOCIVQ4Z5N5CU).
- `MODE_NAMES` in the client gains "climb".

### Press and hold: two binds on one key

Following the owner's general rule (see "Decision to record"), F carries two walk binds:
- **grab** is F held for `controls.hold_ms` (500 ms);
- **let go** is F pressed and released sooner.

**The client resolves them, once per physical key.** F has one row in `KEYS`, which pairs two targets, a press
target `WALK_LET_GO` and a hold target `WALK_GRAB`. The other rows keep their single level target. The count and
code assertions only say that the table names as many keys as the core holds, with sokol's codes. They would pass a
table with one key twice and another missing. So the table moves from `window_main.c` into the walk module, where
`walk_test.c` checks that each of the core's held keys has exactly one row.

`walk_event` hands a paired row's events to the resolver for that key, which decides before either target is
dispatched. The resolver is a small C module beside `walk.c`, and it keeps one clock, the frame's monotonic time, for
down, update and up alike:
- **Key-down** starts a pending press. A repeat-down, or a down while one is already pending or held, is ignored, as
  `walk_key_event` ignores repeats today. So a repeat that arrives after the panel took the first press starts
  nothing.
- **Update** fires the hold once the key has been down for the hold time. From then the press can no longer fire,
  and the hold's level (`grabbing`) is set until key-up.
- **Key-up** checks the time again:
  - past the hold time, it fires the hold if no update has yet, as skelly's `keyUp` does, so a release straddling a
    frame still fires exactly one hold;
  - before it, it fires the press.

  Either way it clears the level. An up with no down seen is ignored.
- **Cancel** clears the pending press and the level, and fires nothing. Focus loss, the devtools panel opening, and
  a new placement or session cancel it.

A key with only a press target fires on key-down, as now, so the deferral costs only the keys that pair targets.

**Why the client, not the step.** Timing the hold in the shared step would need a hold counter in the predicted
state. It would also turn every stale neutralisation and every folded input into a spurious release. Timing on the
client keeps key timing out of the sim, as skelly's `PressHoldInput` does. The step sees only resolved actions.

**A firing's path, end to end.** A firing is one press or hold the resolver fires. From there it either acts once, in
order, or is dropped. It is never repeated and never reordered.

1. **The client's queue.** A firing joins a small FIFO in the walk (`WALK_FIRINGS`, four). A hold then a tap can both
   fire before an input is sent, because a send can be skipped (`walk_step`: no attempt this frame, or the link's
   backlog). So one slot, like the build's, would lose one of them. A firing that finds the queue full is dropped
   and counted. Four is far more than a send gap of a few frames can fill, since each firing needs its own press.
2. **The send.** Each input carries the queue's head as its `action`, and the head is taken off only when the input
   is `Sent`, as the build's slot is cleared now. So one input carries at most one action, and a skipped send loses
   none.
3. **Receipt.** An input that carries an action keeps its place, as one carrying a build does: an overdue input does
   not fold into it (`Pilot::receive`). The existing queue rules stand. An input past the lead, or that finds no
   room, is refused with its action, and is told by `refused_seq`. The replay then fences to the server's word
   until that input is passed (`Predictor::note_refusal`), so a refused grab is shown as the server has it, not as
   predicted. An input made for an older placement is superseded with its action.
4. **The tick.** `held::applied_at` stops after the first input that keeps its place (renamed from "builds"). So
   the inputs a tick takes have at most one action, and it is on the last of them, which `folded` keeps. The pilot
   and the replay share this rule.
5. **The step.** `Held` keeps levels, not actions. `Held::apply` stores the input's levels and returns that tick's
   input with its action, and on that tick the pilot (`Due::intent`) and the replay (`advance`) pass the returned
   input to `step`. A quiet tick passes `Held::intent`, which has no action, so no tick repeats one.
6. **A residency stall.** A player whose chunks are not held does not step, and `Pilot::stall` folds its due inputs
   into one. A stalled player acts on nothing, as it builds nothing: the stall takes the actions out of its due
   inputs before folding, keeps their levels, and counts them as it counts dropped builds. The stalled branch of `Sim::step_player` also clears the actor's
   `grab_pending`, so a retry cannot outlive the stall. The held levels are frozen through it, as now, and the next
   applied input sets them afresh.

   The replay must fold the same inputs as the server, or a rebase during the stall would replay a stripped grab from
   its ring and attach where the server did not. A stall does not move `applied_seq`, so the replay cannot tell by
   that. A dropped build would also still stop the replay's `applied_at` until its `Dropped` outcome arrived on its
   own datagram (`Predictor::on_build_span`), so an action behind it would replay a tick late. So the pilot keeps
   `stalled_seq`, the newest input of any stall's due prefix, and the actors header tells it beside `applied_seq`
   and `refused_seq`. It is per placement, reset with them in `Pilot::restart`. Every unapplied input at or below
   it lost its action and its build, because a stall takes a prefix of the queue in sequence order. Before it
   replays, `rebase` clears the action and the build of every kept input at or below `stalled_seq`, and keeps its
   levels, so `applied_at` folds them as the server did. Their entries in the build table must stop writing too.
   Otherwise, once the server applies past them before `Dropped` arrives, `Builds::retire` would mark a build the
   last replay judged landed as `Applied` and writing, and the dropped block would return to predicted collision
   (`predict/builds.rs`). So `rebase` moves each pending entry at or below `stalled_seq` to a new state, `Stalled`,
   which never writes. Retirement and both restorations (`restore_untaken`, `restore_pending`) touch only `Pending`
   entries, so they leave it so. The `Dropped` outcome still settles and counts it, and `cover_and_expire` still
   covers and expires it as it does an `Applied` entry. `stalled_seq` rides in the header, not in the outcomes'
   datagrams, so the base and the word on what was dropped before it arrive together.
7. **Placement and rejoin.** Nothing outlives a placement:
   - relocation's `Pilot::restart` drops the waiting inputs with their actions, and holds the keys neutral,
     `grabbing` among them;
   - the state a placement gives has no pending grab, and is walking;
   - the walk's `restart`, and its not-placed reset, clear the firing queue and cancel the resolver, where they
     already drop the build and the mode asked;
   - a rejoin restores walking (D-O6BDOCIVQ4Z5N5CU), and Climb and `grab_pending` are never saved.

So exactly-once holds for every firing whose input the server accepts in its placement and steps. The others are
dropped, never repeated: at a full client queue, by a refusal, by a stall, or with a placement or a session. The
replay learns of the server's drops with the base, by `refused_seq` and `stalled_seq`. Only the full client queue
and the stall are counted, since a placement or session that ends drops everything of the old one, as it does
builds. A firing still in flight when a connection is lost ends with the session. An input behind an action
waits a tick, as one behind a build does. Actions are rare, so this is rarely felt.

`MoveInput` gains:
- `action`, one of none, grab or let go;
- `grabbing`, the hold's level.

`ActorState` gains:
- `grab_pending`, a grab that has not yet attached;
- `ladder`, the held facing in Climb.

Each tick:
- **let go** clears `grab_pending`, and lets go if the body is attached;
- **grab** tries to attach on its own tick, and sets `grab_pending` if that fails;
- **a pending grab** tries again on each tick while `grabbing` holds, so a hold that fired while falling catches
  the ladder as the body passes it. It clears on attaching, or on the first tick `grabbing` is false.

So a hold never lets go, and a press never attaches. A client that falls silent turns `grabbing` off through stale
neutralisation, which ends a pending grab, and a hold that resumes brings no new action.

The wire:
- **The input.** Its two flag bytes become one keys byte: jump, descend and grabbing, then a 2-bit action. The
  action's fourth value, and any unnamed bit, are malformed. The frame shrinks by a byte. The encoder, the decoder,
  the frame length and the malformed-value offsets follow, and the network reader delegates to that decoder.
- **The held intent.** `grabbing` takes a named spare bit of the held u16 (jump and descend use bits 0 and 1).
  remaining_ticks moves to shift 3, and its extraction is masked to its 9 bits.
- **The header.** It gains `stalled_seq` (u32), and one climb byte for the own actor: `grab_pending` and the held
  facing. The actor's flags
  byte is full, and no other actor is replayed, so this rides in the header alone. The replay seeds it into the told
  `ActorState` before it rebases (`walking.rs` `heard`).
- **The exact base.** The header also carries the receiving player's own offset and velocity as six little-endian f32
  (24 bytes, the header 42 to 66), after the climb byte. The reader refuses a value that is no body's: a non-finite
  one, an offset outside `[0, CHUNK_EDGE_METRES)` and a speed past `MAX_BODY_SPEED_METRES`, which is what the record's
  velocity field can tell. The server fills them per recipient from its full-precision state of that body, and the
  replay starts from them (`walking.rs` `heard`). The told budget derives from the header, so Q goes 770 to 746.
- The header-size and malformed-bit pins move.

F joins `MorkHeldKey` (as the walk's). The C API's walk and send-input arguments take the action and the level.
`controls.hold_ms` is new content in `content/local/client.ts`, validated in `ControlsContent`.

### Looking at a ladder

Capture needs the eyes to look at a ladder's face. Looking at its voxel is not enough, because the eyes sit inside
the ladder voxel at the hold line.

The ray runs from the eyes within `habitus.reach` and is cast inside `step`, from the input's yaw and pitch through
`heading_sin_cos`. Pitch fits the same steps as a u16, so the look is deterministic with no host trigonometry. At
each ladder voxel the walk visits, before the first solid voxel:
- it hits the panel only where the ray points toward the wall, which means its component along the facing is
  positive;
- the ray must cross the panel's plane within the voxel's square on that plane. A graze of the voxel's side does not
  cross it there.

The first panel hit gives the captured facing. Its voxel must lie within `climbing.reach` of the box. Starting inside
a ladder voxel counts if the ray then crosses that voxel's panel.

`build::aim`, which builds use, is unchanged and passes through ladders.

`Ladders::ladder` keeps `solid`'s contract:
- on the server, unheld terrain answers solid, so it has no ladder;
- in the replay, an unready chunk records the gap.

**The comparison frame.** The server steps a body from its full position, and the replay has to run the same
arithmetic from the same numbers, or it can come to another side of a face. Rounding to the snapshot's grid can put a
body a quantum inside a solid at a corner and lose which face it had cleared, and no rule on the told grid (deciding
on it, settling a start on it, a tolerance in the slide) can make a replay from the rounded state agree with the
server's exact one. So the own player's replay starts from the exact state the server holds, and the server and the
replay step identical numbers with identical code, climbing, walking and flying alike, and agree to the bit. The
step's decisions are therefore tolerant of the float's error only, so that changing the wire's precision cannot
change the game; what an onlooker is told rounded keeps a rounding allowance, because it reads a state that is not
exact (`movement::ladder_seen`). Builds are still judged from the told position, which is what the client aims
from; that is a separate frame and stays. A fallback to the server's pose shows the exact state too, as the replay
publishes it.

### The run held

A body in Climb holds the run of its held facing in the ladder's row at its feet, within `climbing.reach` of the box
across. The run's width across the row is the run's contiguous voxels there, bounded by the reach. Each tick reads
at most a few voxels: the row across the reach at the feet, and one voxel above and below.

- **Support.** The body holds while its feet are on the run. The collider rests feet `SKIN` above a surface, so the
  ends allow for it:
  - the feet's own row is read first. Feet resting on a floor sit `SKIN` above it, so a rule that read a skin below
    the feet would find the ground under a ladder's first rung, not the rung;
  - only where the feet's own row has no ladder of the facing is the row below admitted, and only when it is the
    run's top and the feet are within `SKIN` plus the float's error above its face (half a quantum for an onlooker,
    whose told feet are rounded). That is a body resting on a top.
- **No support.** It lets go into walking. That happens when an edit replaces the voxel at the feet with no
  neighbour of the facing in reach, and at an isolated panel the body has left.
- **Known limitation.** Which run holds a body is re-derived each tick from its exact feet and velocity, since the
  header carries the facing and not the run's identity; so a run collinear with the held one, further along the direction of a pull, cannot
  be told from it while the body is mid-pull. Generated shafts have one run and players cannot place ladders, so
  the tracer leaves it.
- **Gaps.** A missing voxel ends the run, so the climber is never carried across a gap.
- **Chunk edges.** On the server, unheld terrain has no ladder, so the body lets go. In the replay, an unready chunk
  records the gap.

### While attached

- **Capture.** It arrests the body: velocity goes to zero on every axis. So a catch at terminal speed (50 m/s)
  holds, and no lateral momentum carries over. Acceleration governs only the movement after capture.
- **The pull.** Depth is driven toward the hold line, where the box's wall-side face meets the panel. Across, the
  centre is driven to the middle of the run's width, so a two-wide ladder centres the box in a 1 m hatch. Both use
  `speed`.
- **Forward and back.** Forward climbs at climb_speed and back descends, whatever the camera faces. There is no
  strafe, and no gravity. The box collides with solids as always.
- **The top.** Climbing up is clamped with the feet `SKIN` above the run's top face, which is where the collider
  rests a walker on it. Only an upward climb that the top clamps completes the climb: the step returns the body to
  walking, grounded on the top, and it walks off in any direction its look and keys take it. In a generated building
  that is the roof. A body that is captured
  at the top, or idles there, stays in Climb until forward completes it or back takes it down.
- **The bottom.** Climbing down stops with the feet at the run's bottom face. Where ground meets the feet first, as
  at a ladder's foot, the collider rests them `SKIN` above it, and the body steps off into walking, grounded.
- **Going down from a top.** A walker standing on a top holds F looking down at the panel below its feet. Its feet,
  read a skin below them, are on the top voxel, so it attaches there without completing. Back then descends it.
- **A block placed in the way.** It stops the box by collision.
- **Mobs.** Movement has no actor-to-actor collision, so a mob can neither block a climber nor pull one off.

### Letting go

- **A press of F.** A plain release into walking with no vertical speed, so the body falls down the shaft to the
  ground floor, unless a new hold catches the ladder on the way.
- **Jump.** A hop off backward: vertical jump_speed, plus a push away from the wall at walk_speed (5 m/s, the owner's
  ruling, tuned in play).

The way off at the roof is the walk-off. The way off at an intermediate floor is the jump.

**The window for a jump onto a floor.** At the hold line the box's back face has 0.4 m of open hatch behind it
before the floor's edge. The hop lands on that floor only if the box has risen over the slab's edge by the time it
has crossed those 0.4 m. One from lower meets the slab's side, loses its push, and falls back down the shaft. The
step-up does not rescue it: the first horizontal move at 5 m/s is a sixth of a metre, so the step-up's probe sees no
ledge, and by the time the box meets the slab it is airborne, where step-up does not apply. So the design promises
only the window the shared collider proves:
- its lower end is the lowest feet height, below the floor's surface, from which the hop still clears the edge;
- its upper end was not found to be a head under the slab above, as first thought. Sampled against a generated
  building, the hop looking toward +z or +x lands from 0.43 m under the floor's surface through 1.22 m over it and
  misses at 0.50 m under and 1.29 m over; looking toward -z or -x it lands from 1.18 m under through 2.77 m over and
  misses at 1.25 m under and 2.84 m over. The tests state those brackets, which the samples make and no more, and no
  mechanism for them.

The climber's way to use it is to climb on until the feet are about at the floor, then jump, which the manual says.
No exit assist is added. Movement tests against a building that worldgen generates prove the window: hops from
several heights about each end, at an intermediate floor and below the roof, with forward held, and at several yaws.

### Noise and the fall

Hearing (`server/src/hearing.rs`) counts a climb as steps:
- In Climb, a step is heard when the speed in all three axes reaches step_min_speed (2.0 m/s). So a full-speed climb
  is just heard, and a slow one is not.
- A tick that begins in Climb is never a landing. So the change to walking at a top, or at the foot, is silent.
- A fall after a let-go lands as any fall does, because its landing tick begins in walking.

### The doll on a ladder

The doll in Climb faces the wall, and its head turns to the look. Today one heading does all of this
(`Motion::heading`): it is the look's yaw, which the first-person pump overwrites with the eye's (`table.rs`), and
it turns the placement, the posed eye's offset and the body together. A head yaw alone cannot keep the torso on the
wall, so the look and the body get separate yaws:
- `Motion` keeps `heading` as the look, and gains `body_heading`.
- **The body's yaw.** Outside Climb it follows the look, as now. In Climb it eases toward the ladder's facing at the
  lower body's turn rate (`lower_body.turn_rate_degrees_per_second`).
- **What the body's yaw turns.** It turns the placement's yaw (`MorkPlacement::yaw`) and the posed eye's offset, so
  the first-person eye stays where the turned body's head is. The camera still looks along the look.
- **The head.** `DollInput` gains `head_yaw`, the look less the body, applied through the mobs' existing
  `apply_head_yaw`, which holds the head to its joint's limits. A look behind the climber turns the head as far as
  the neck allows. Pitch bends the upper body as now.
- **The legs.** In Climb the travel-driven lower-body turn is held at zero, so the pull's sideways travel does not
  twist the legs.
- **The pose.** It is the existing airborne pose, holding idle, because Climb is never grounded.

Where the facing comes from:
- **For the own player,** it is the shown `ActorState`'s `ladder`. The replay predicts it from the step, from the
  base the header's climb byte seeds, so a capture the replay predicts turns the body before the server's word on it
  arrives.
- **For another player,** it is best effort. The flags byte has no room for it, and one byte per actor per snapshot
  for a rare state is not worth the bandwidth. The client picks, from its replica, the ladder of the told feet's run
  within reach, and where panels of several facings are within reach, the one nearest the look's yaw. Where the
  replica lacks the chunk, or finds no ladder, the body keeps the look's yaw. This can differ from the server's
  attachment where two facings meet within reach. Generated buildings never place two facings together, and players
  cannot place ladders, so in this slice that happens only in a laid scene. A wrong pick costs a mis-turned body,
  never a position.

### Worldgen v3: a shaft in every building

Every generated building gets one ladder shaft, as the owner chose (ladder-3):
- **The hatch.** A 2×2 hatch is cut through every slab above the ground floor, the roof included. It sits in the
  interior corner away from the door: x `max_x−3..max_x−2`, z `max_z−3..max_z−2`, against the two walls at `max_x−1`
  and `max_z−1` (the footprint's max is exclusive). The door is on the `min_z` wall at mid x, and the ceiling lamp
  hangs at the centre, so the corner is clear of both, and of the doorway course's route.
- **The ladder.** It is two wide, up the wall-side row of the hatch (z `max_z−2`, facing +z). It starts at base+1 and
  runs unbroken through every slab to the roof's level. So it is one run, and its only top is the roof's surface.
- **The roof.** Behind the roof's hatch the wall rises two voxels (1 m) above the roof, so a climber who keeps walking
  forward off the top meets a wall, not the building's edge. A building's height now has one bound, `Building::top`
  (the roof plus that rise), which `Building::block` and `column_bound` both use. The bulk chunk path, `block_at`,
  and both column-top paths then agree on the raised wall, including one that crosses a chunk boundary.
- **The ground.** The foundation and the ground slab stay whole, so the shaft ends at the ground floor.

The ladder is two wide because a 0.6 m box cannot pass a 1 m hatch centred on a single 0.5 m column. Centred on a
two-wide run, it clears the hatch by 0.2 m.

**The hatch is a hole.** Only the run's top bears a walker, and the run's top is at the roof. So on an upper floor
the whole 1 m hatch is open, and a walker who steps into it falls down the shaft to the ground floor, through every
hatch below. The game has no fall damage, so a fall costs the climb back up and the noise of the landing. A player
holding F as they fall can catch the ladder as they pass it, when they look at its panel within reach, because a
pending grab retries while the hold lasts. From
above, the shaft is a square hole in the floor with the ladder's panel running down its wall side, and the hatches
below it line up, down to the ground floor. Where the roof hatch is open, sky light falls down the shaft. A guard or
a trapdoor is the question of whatever slice brings fall damage.

The worldgen gains a `ladder` role. It names the ladder entry and resolves the one facing the shaft places, +z, and
`validate_against_blocks` checks that the resolved block is that facing. The pin test hashes a second box, around the
shaft's top, since the door's box does not reach the shaft. `WORLDGEN_VERSION` goes to 3 with a new pin. Saves and
demo data folders start fresh (owner's ruling).

Effects to expect:
- **The roof is not always open.** Above the roof the building stops shaping terrain, so a hill or an overhang can
  cover the hatch. Where it is open, the hatch gives a roof exit. Where it is covered, the upper storeys remain the
  refuge. The owner accepted this, with no tests to pin it.
- Glass windows can sit behind the ladder, which is only a look.
- zombie_1's generated graphs over buildings change, because the upper slabs have holes. zombie_1 stays on the ground
  floor, whose slab is whole, and a storey's drop is past its drop limit. The graph reads only solidity, so it sees
  the roof's top as air, which is a gap for the per-class edges backlog item.
- **Most floors will get stairs.** The owner's next iteration connects most floors by stairs and only the top one or
  two by ladders. That waits on stairs (B-M2JZ2DIJE4SPQOWB), and is a backlog item (PLAN, step 11).

### The proof

- **Prediction.** `server/tests/world/predicted_walk.rs`'s route lays a ladder against its course wall by server
  edits. It adds a climb leg: hold F, climb forward to the top, and walk off. `Manoeuvres::CLIMB` is counted only
  from authoritative Climb states that rise. TAKEOFF and LANDING still come only from walking, so a climb cannot pass
  for a jump. The leg does not depend on worldgen v3.
- **The replay's discontinuities.** These are tested directly, from encoded snapshots:
  - a capture at a reach or face boundary;
  - a rebase with a grab pending, and with none;
  - a stale stall during a pending grab, then the hold resuming with no new action;
  - a hold then a tap, and a tap then a hold, each arriving overdue together, through the pilot's receive fold and
    the tick's;
  - an unready chunk at the feet;
  - an overlaid edit that replaces the held voxel;
  - capture at a top from the collider's resting height, then back after a delay;
  - capture at a run's bottom from an encoded resting height, and a run whose bottom stands on nothing;
  - a predicted capture before the server acknowledges it, with the own doll's facing;
  - a refused input that carries a grab, which the fence shows as the server has it;
  - a residency stall over a grab then a neutral input, and over a pending grab, apart from quiet ticks;
  - a rebase during a stall, with the replay's terrain ready, that does not attach on the stripped grab, and a
    later action that survives and acts;
  - a stall over a build and an action, its `Dropped` outcome delayed past the rebase, after which a surviving
    action acts on the server's tick and the outcome, when it comes, is still counted;
  - a stalled build the replay had judged landed, its `Dropped` delayed past the next base that applies beyond it,
    whose block never returns to predicted collision;
  - the change to walking at a top;
  - a relocation, and a rejoin, after a pending grab.

  The measured route counts the corrections that play sees.
- **No follow.** `server/src/sim/ladder.rs` lays an arena in the staircase course's style: a floor, a wall with a
  ladder whose top is in a hatch, and an upper floor that runs on past sight and hearing. It has a single pursuer,
  the test navigator. A scripted player climbs, walks off, then walks out of sight and hearing. The course asserts
  that:
  - the loaded navigator's habitus has no climbing part;
  - the pursuer acquires the player;
  - the player's authoritative state climbs and stands, walking, on the upper floor;
  - the pursuer never enters Climb, and its feet never rise above the ground storey;
  - the pursuer senses the player on some last tick, and forgets them at exactly the configured tick count after it.
- **Body gating.** A movement test shows that a body without the part, holding F at a ladder, stays walking.

A laid arena, rather than a generated building, keeps the proof independent of worldgen v3. Worldgen's module tests
prove the generated ladders. The owner plays it on the demo-doorway set, whose building and zombie stand near the
spawn. Ladder's demo servers use the demo worktree (`.claude/worktrees/demo`, data under
`/scratch/agent2/mork/demo/`), on ports from 7784 up.

### Scope amendment

Climb's wire value and the zombie_1 no-follow proof are in this slice. Per-class graph edges are not.
- The lead reconciles STATE's criterion 3, the milestone's section 4 and flow's reference to it on main.
- A backlog item carries per-class edges to their first navigating consumer. It records the owner's preference for a
  content `climb_cost` on the edge over the graph's fixed rise surcharge. It also records that the graph sees a
  ladder's top as air.

## Decision to record

> **D-… Within an input context, a key's press and its hold are separate binds that exclude each other; the client
> resolves which one fired, and the action keeps its input's place**
>
> *Context.* Many of mork's binds will activate on a press held, beside a bind for a plain press of the same key:
> - F lets go of a ladder on a press and takes one on a hold;
> - C crouches on a tap and goes prone on a hold (D-Q444HUINPIEZKE4O).
>
> No key has tap-against-hold timing today. skelly's deadvox has it (`PressHoldInput`; `tap-or-hold` and `hold`
> commands on one binding).
>
> *Decision.* Within one active input context, a physical key carries either one level target, or at most one press
> target and one hold target, which exclude each other:
> - a hold never also fires the press;
> - a press never starts the hold.
>
> The hold fires once the key has been down for the hold time, and a release before then fires the press, both
> judged on one monotonic clock. A key with no hold target fires its press on key-down, without delay. Cancelling
> (focus loss, a panel taking the input, a new placement) fires nothing.
>
> Exclusivity is per context. A devtools tool key may still share a walking key, because the open panel is another
> context that takes the press (D-UHPSJ722ZYLIDYK3).
>
> The hold time is content, `controls.hold_ms`.
>
> The client resolves press against hold into firings, and a firing travels as the action of one input:
> - the client queues firings in a bounded FIFO, and takes one off only when an input carrying it is sent;
> - an input that carries an action keeps its place in the server's queue and the replay's, as one carrying a build
>   does, so a tick applies at most one action, on its input's tick;
> - a tick with no input, a quiet one, applies none.
>
> So a firing acts exactly once, in the order fired, when the server accepts its input in the placement it was made
> for and steps the player on that input's tick. Otherwise it is dropped, never repeated: at a full client queue,
> by a refused input, by a residency stall (as a stalled player builds nothing), or with a new placement or the
> session's end. The server reports its drops with each base, and after receiving a base reporting a drop, the
> replay no longer acts on it. A
> firing still in flight when the connection is lost is outside the promise. A hold that lasts while the key stays down also
> travels as a level, which stale neutralisation turns off.
>
> *Why.*
> - The owner's rule (2026-12-18): pressing a key and holding it are two binds that must work exclusively of each
>   other.
> - Resolving on the client keeps key timing out of the deterministic step, which then needs no hold counter in its
>   predicted state.
> - Keeping the place of an input that carries an action reuses the rule builds already have, and it keeps order
>   without counters that could wrap or outlive a placement. Its drops are the ones a build already has.
>
> *Consequences.*
> - A press on a key that also has a hold fires on release, later than a key-down would.
> - An input behind an action waits a tick.
> - For now the walking keys are a C table whose rows pair targets per physical key. A C test checks that each of
>   the core's held keys has exactly one row; the static assertions check only the count and sokol's codes. When the
>   walking keys move into content (B-VXMLRC5DXCKQLQL7), the content check takes over. It refuses two press targets
>   or two hold targets on a key in one context, and a level target beside either. There, a bind may also name its
>   own hold time.
> - Crouch and prone use the same resolver when they come.

## Alternatives considered

- **Timing the hold in the shared step.** It needs a predicted hold counter, and folding and stale neutralisation
  would read as releases (above).
- **F as a level with a press count** (revision 2). It cannot express the owner's two exclusive binds.
- **Wrapping counts for grab and let go** (revision 3). Two counts lose the order between a grab and a let-go
  that fold together, a 4-bit count aliases after sixteen actions, and acted counts would have to survive or reset
  across placements. An input that keeps its place has none of these.
- **One action slot on the client**, as the build has. A hold and a tap can both fire across a skipped send, and
  one slot would lose one of them or their order.
- **Keeping a stalled player's actions** until it steps. Each would hold a queue place through a stall of any
  length, where builds are already dropped; the player re-holds F.
- **Folding actions, the newest winning.** It is a fold rule of its own beside the build's, and a hold then a tap
  folded together would lose the hold. Keeping the place costs a tick behind a rare action.
- **`ladder` as a method on `Solids`.** The graph shares `Solids` and `Collider`, so it would have to answer
  ladders it never uses, and any probe reading tops would change its rests.
- **A voxel test for "looking at".** It catches a climber who looks away from inside the voxel.
- **Ladders in the one terrain pipeline.** Its reachable discard cost all terrain 11 to 16 % at p99, ladders or
  not (measured on the reference machine).
- **Ladder runs of their own within a shared page.** The header has one free bit, not one a run, and the gap before
  a fresh run would need quads that draw nothing. A page of their own costs the same draw.
- **One ladder a storey, in alternating corners.** Its top would be a landing on every floor, and the hatches would
  bear walkers. The owner chose the shaft (ladder-3), as stairs will later connect most floors.
- **A top that bears only climbers.** A walker would fall through a top it had just walked off. One rule for every
  body that is not climbing is simpler.
- **Strafe on the ladder.** It was ruled out.
- **Facing from the neighbours**, where a ladder faces the solid voxel beside it. This is brittle: placing a block
  beside the ladder flips it, and a ladder between two walls is ambiguous.
- **Facing in voxel state bits.** That is a format change through the store, the replica, the wire and the save, all
  for one shape. Ids already carry it.
- **The facing of other climbers on the wire.** The flags byte is full, and the replica already holds the answer.
- **Reusing `MorkFlight` for the climb.** The fields match, but `flying()` and its controls would then mean two
  things.
- **The server's mode ask for attaching**, like flight. The replay applies no mode asks, so the climb would
  mispredict on every catch and let-go.
- **A one-wide ladder.** A box cannot pass a 1 m hatch centred on one column.
- **An exit assist that lifts a hop onto a floor.** It is new movement for one geometry. The window is proven instead.
- **A generated building for the no-follow course.** It ties the proof to worldgen v3 and to flow's timing, and a
  laid arena proves the same rule.

## Risks

1. **Boundary disagreements after the base tick.** The exact base makes the replay run the server's numbers, so it
   agrees to the bit. A change to the step that the server and the replay do not share can still mispredict once. The boundary tests and the route's correction counts
   watch for this.
2. **The one-way top in `Collider::fall`.** It is new collision every stepped body meets, though not the graph. Its tests cover walking over a top,
   landing on one, and climbing up through and down from one. The scenario-world run covers its cost.
3. **The palette.** Each ladder costs four of 64 ids, and stairs will cost four more per block. The cap holds for
   now and is the stair slice's to revisit.
4. **Flow's scenario-world run.** v3 changes the measured world. Timing handles it (PLAN, step 4).
5. **The jump window may prove narrow.** If the tests show the window is too tight to hit in play, push and jump
   speed are content, and the owner tunes them in play.

## Open for the owner

Nothing.
