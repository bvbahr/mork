# Design

Slice 10 of shared-world (U-BGHIMD6A7ESFRYR4): night, then the first light a player carries. Written on main at
7550d478 (2026-12-10), revised the same day after pi's design review (Review below). The words follow
D-WBK5FRXWG7ZVCJJW; see Terms.

## Problem

The game rests on darkness (D-DN5S2O3ILYK6OQWP: night is black without light and moonlit blue under open sky), and
nothing in mork has a time of day. The criteria ask for five things that do not exist:

1. Server time drives day and night from content values (D-ACRGUUGY43XFEXGW), reaches every client, and the sky's
   light follows it.
2. Night is black where neither sky light nor a light source reaches, no darker than the sky's floor wherever any
   sky light reaches, and moonlit blue under open sky; the sim's light model and the picture agree, and the picture
   is never darker than the sim.
3. A spawn kit, from content, holds a glowstick: the first item a character wields and the first light that
   moves, seen by every client.
4. The shadow-casting flashlight (D-ZS43UVPNS5JBWJAV) as the other light a player carries.
5. Night shots with and without the glowstick pass the never-darker check; scenario tests prove the server's time,
   the kit and the carried light; the frame budget is measured on the reference machine for the night scene.

And a sixth, the tracer first (AGENTS.md's Drive): a narrow increment of full quality merges and goes to the
owner's play before the slice deepens.

### What already exists

As the slice found the code before task 1, the rows the later tasks build on (the client's clock, perception) saying
where task 1 took them; the parts below say what each task changes.

| Piece | Where | State |
|---|---|---|
| The sim's tick: numbered wall-clock periods since the sim began, skipped periods numbered too | `server/src/sim.rs#Clock` | Game time can be a function of the tick number alone. Nothing reads it as time of day. |
| The tick on the wire | `protocol::Message::Welcome { tick_hz, tick }`, `ActorsHeader::tick`, `Message::Tick` | Every client knows the server's tick rate and hears its ticks; `MorkView::last_server_tick` is the highest heard. |
| The client's clock | `capi/src/sky.rs#Clock`, `MorkView::clock_tick` | Since task 1, the client's now: the newest server tick heard, of the welcome, a `Tick` or an actors frame, heard each pump; `client/src/walk.c#walk_step` stamps an input for `clock_tick + 1`, and `client/src/dig.c#dig_step` paces its script by it. The `Tick`s travel apart from the actors frames (`core/src/net/client.rs`'s `Message::Tick` arm). |
| The light model: sky and block light, 0..=15 a channel, falling one per open voxel | `core/src/world/light.rs#LightVolume` | Lights one chunk's neighbourhood in a mesh job; a chunk not held is what its column tops make it (`LightVolume::begin`); light is never stored or sent (D-X64KZJS6PXJEYSZI). |
| Perception's arithmetic | `core/src/world/light.rs#perceived`, `perceived_with` | Takes a sky level: sky scaled by it, rounded down, the brighter channel. Since task 1 the day's level is the one the sim perceives by (`core/src/world/day.rs#Sky::sim_level`); `perceived_with` adds a carried light. |
| The sky's level and colour | `content/local/view.libsonnet` `sky.level`, `sky.colour` (`ViewContent`, local) | A constant, and local: each client may set its own sky level, so a client can draw darker than the sim (see Records). |
| The picture's light curve | `client/src/terrain.c#TERRAIN_FS`, `view.json` `light` | `max(falloff^(15 - level), floor)`: level 0 draws at `floor` (4 %), a grey, not black. |
| How a drawn piece follows the replica | `core/src/replica.rs` (its module doc, `Replica::complete_mesh`) | A mesh is made on a worker from the chunk slots it pins and is drawn until its successor is done: the picture is always of a state the replica had, a job behind the newest. |
| The never-darker check | `core/src/world/mesh.rs#every_face_is_drawn_once_and_no_darker_than_the_sim_in_front_of_it` | A CPU test of mesh corners against the sim; the GPU check (Part 5, `core/src/replica/check.rs`, `client/src/light_check.h`) judges the shots of check runs. |
| Actors' light | `client/src/actors_render.c`, `view.json` `actor_light` | Lit by a fixed sun and sky, not by the light levels; drawn the same by day, by night and in a cave. |
| The actors a client is told of | `server/src/actors.rs#Interest`, `protocol::MAX_ACTORS` | Those within the server's interest (the content's `interest` extent), nearest first, at most `MAX_ACTORS`, as many as fit one datagram, its own always. |
| The actors a client draws | `capi/src/remotes.rs#Remotes` | At most `remote_actors`, its own among them, and only of kinds it has: an actor told of may be left undrawn (`Remotes::entry_for`). |
| The kit | `server/src/characters.rs#Kits`, `Kit` | A row of the kit table in the server's block for every character, with its wielded slot (D-P4LVRTC4GUFM4IHU); a character may be replaced by a stranger's (`Characters::create`). |
| Items | `core/src/content/items.rs#ItemsContent`, `LightShape` | Item kinds numbered as D-KXNRJ3JUHPPXMNEZ says, their lights, `kit_slots` and the spawn kit; a light is a point only until task 6 (B-7HLZBAHHXMOUANL6). |
| The actor on the wire | `protocol::ActorWire` | Each actor's last build and the item it wields, told every frame; the record is at its datagram's limit (L-LV4XWVD3MPHJB3NI). |
| A flashlight | the spike only (06f11ca: `sim.rs#Cone`, a shadow pass, the GPU check) | D-ZS43UVPNS5JBWJAV budgets its shadow pass; nothing in mork. |
| Frame runs | `scripts/frames.sh#frames_run`, `frames_seats`; the gate in `scripts/budget.sh` by `bundle-run.sh`'s lists | A run with a second, headless player the windowed client draws; a run measures only if `bundle-run.sh` lists it. |

What is missing, per criterion:

1. A content clock (the game-time factor, the day's phases), a game-time function of the tick that both ends
   compute alike, the game time at the sim's start sent in the welcome, and a sky the picture draws from it.
2. The sky level from the clock in `perceived` and in the shader; level 0 drawn black; the sky's colours moved where
   the sim's level is (shared content); moonlit phases in content; actors lit by the light where they stand.
3. Items in content, a kit table on the server, the spawn kit, the wielded item on the wire, carried lights in the
   core's light model, and the picture drawing them.
4. A cone light in the model and the picture, and choosing what is wielded.
5. The GPU check back, night shots, a night frame run.

## Terms

D-WBK5FRXWG7ZVCJJW gives "held" to the chunks alone (the held volume, held chunks), so the criteria's "held item"
and "held light" take plain words of their own here and in code (call `criteria-wording`):

- **kit**: what a character has, slot by slot (`Kit`, already named).
- **wielded**: the kit slot a character's actor wields, and the item in it (`wielded`). An empty wielded slot
  is an empty hand.
- **carried light**: a light whose source moves with the actor that wields its item (`CarriedLight`).
- **point light** and **cone light**: the two shapes a carried light takes, in the engine's words, not deadvox's
  (D-3POLEMZNRYHNLS6C); "glowstick" and "flashlight" are content names.
- **actor light**: the sim's light where an actor stands, by which it is drawn (Part 3).
- **game time**, **time of day**, **day cycle**: D-ACRGUUGY43XFEXGW's game time; the day cycle is the content that
  says what the sky is at each time of day, named as skelly's `skelly.day-cycle` (D-BAKQADQCDHI5VPAG).
- **sky level**: as today (`perceived`'s `sky_level`), now a function of the time of day.
- **published**: of a grid or an actor light, the one the picture draws, with the state it was made from; a job
  makes its successor (Part 3).

## Shape

Everything that decides how lit a point is lives in the core and runs alike on server and client; the server owns
only the inputs (its tick, its game time at start, each actor's kit and hand), and clients derive the rest. Light
stays derived and never travels (D-X64KZJS6PXJEYSZI): what travels is the game time at the sim's start, once, and
the item each actor wields, as actor state.

```
content (shared)          server                       wire                    client core                 C client
time.json ─────────┐      Clock tick ──────────────┐   Welcome                 day::sky(heard tick) ────┐  terrain, actors,
items.json ──┐     │      game time at start ──────┼─► + game_time_at_start ─► MorkView.sky ────────────┼─► fog, backdrop
             │     └────► (both ends: day::sky)    │                                                    │
             └──► kit table, spawn kit, wielded ───┴─► ActorWire.wielded ────► light slots, one per ─┐   │
                                                                               actor told of: jobs  │   │
                                                                               on workers publish ──┴───┴─► shaders sample
                                                                               grids, actor lights
```

### Part 1. Time of day: the server's tick, one integer function, the sky

**Content.** A new shared file, `time.json` (`core/src/content/time.rs#TimeContent`, `Identified`, tunable, not
structural: nothing stored depends on it; the save keeps the game time itself, in game milliseconds, which no content
change misreads):

- `game_time_factor`: D-ACRGUUGY43XFEXGW's GameTimeFactor, a whole number of game seconds per wall second, 1 to
  `MAX_GAME_TIME_FACTOR` (1440, a game day a real minute; a bound of the mechanism, which keeps the arithmetic below
  in range) (call `day-length`). A value of the game, so it comes from the game's own composition (`mork.deadvox`),
  as `actors.json`'s `player` does.
- `day`: from a new content pack `mork.day-cycle` (named after `skelly.day-cycle`, D-BAKQADQCDHI5VPAG):
  - `start_hour`: the time of day a new world begins at.
  - `phases`: a keyed map (D-KXNRJ3JUHPPXMNEZ), `<content pack>:<name>` to `{ at_hour, sky_level, sky_colour,
    light_colour }`, two to `MAX_DAY_PHASES` (16) of them at distinct hours. Between two phases, in the order of
    `at_hour` around the day, every value goes linearly. `sky_level` is 0..=`MAX_LIGHT`, the moon's level at night;
    `sky_colour` is the backdrop and what fog fades lit places toward, by their sky light (D-UHPLHWSKSBGO7K5L);
    `light_colour` is the hue of sky light on faces and actors, a full-value colour (its brightest channel 255, checked at load), so that it changes hue and never the level the
    check compares (Part 5).

**Full value after interpolation.** Two full-value colours need not interpolate to one: red and blue meet at
`(127, 0, 127)`. So the day's arithmetic normalises each interpolated light colour, in integers: with `m` its
brightest channel, every channel `c` becomes `(c × 255 + m / 2) / m`, which makes `m`'s channel exactly 255 and keeps
the hue; `m` is never 0, since two colours each with a 255 channel cannot both be 0 where their interpolation peaks.
`sky_colour` is a backdrop, not a light, and is interpolated without it.

`view.json` loses `sky.colour` and `sky.level`: the sky's level is the sim's (perception reads it), so it cannot be
one client's setting. The sun's direction, which only shades actors, stays local and moves into `actor_light`.

**The function.** A new `core/src/world/day.rs` holds the day's arithmetic, in integers only, so a client and a
server of different builds and platforms compute the same level at the same tick (the integer rule D-276Z5EFVMZJ73CIW
sets for worldgen, for the same reason: two peers compute it apart and must agree):

- `game_ms(tick) = at_start_ms + tick × game_time_factor × 1000 / tick_hz`, in `u128` and from tick 0, a closed form
  of the tick number; nothing is summed tick by tick, so no remainder is lost or carried. The tick is the number of
  wall-clock periods since the sim began, skipped periods included (`server/src/sim.rs#Clock`), so a sim that falls behind and
  skips a period skips its game time with it, as it skips its steps.
- `GameTime { day: u64, ms_of_day: u32 }`, `game_ms` split by `86_400_000`: the only narrowing from `u128`, and
  exact: `u64::MAX` ticks at the largest factor and the slowest tick rate (1 Hz) is under 2⁶⁴ days.
- `sky(ms_of_day) -> Sky`: the phase pair around the time of day; the level as a fixed-point interpolation in
  thousandths of a level, the colours likewise, the light colour normalised as above. `Sky::sim_level()` is the
  thousandths rounded down: what `perceived` takes. The picture uses the thousandths unrounded, so its sky is never
  below the sim's at the same tick.

**The server.** The sim's game time at tick 0 is `start_hour`, until slice 11b saves and restores it (it then comes
from the save). D-ACRGUUGY43XFEXGW's "a stopped server does not advance" holds because game time is a function of the
tick number and a stopped sim numbers no periods. `Message::Welcome` gains `game_time_at_start_ms` (a `u64`; a save
of more than 2⁶⁴ game milliseconds is refused at load). The sim does not use the sky this slice: perception is slice
12's, and calls `day::sky` of its clock's tick then.

**The client's clock: the newest tick heard.** Three messages carry a server tick: the `Welcome` (its `tick`), each
`Tick` datagram (`Shared::record_tick`, kept as a maximum) and each
`Actors` datagram (its header's `tick`, kept as `newest_actors` in core/src/net/client.rs). The two datagrams travel apart and either
may be lost alone, and chunks and column heights come on the control stream with no tick at all
(protocol.rs's module doc). The core's clock is `clock_tick = max(Welcome.tick, the highest Tick heard, the highest Actors
tick applied)`, kept on the API thread, reset when a session starts and set from the `Welcome` before any datagram
is read. `MorkView` gains `clock_tick` and `sky: MorkSky { day, ms_of_day, level_thousandths, sky_colour[3],
light_colour[3] }`, the sky of `clock_tick`, computed each pump. The input stamp (`client/src/walk.c#walk_step`) moves to `clock_tick`
too, so the client has one now. The contract:

- **What the picture's sky is.** The sky of `clock_tick`, exactly: no extrapolation and no window.
- **Loss and reordering.** `clock_tick` is a maximum over both datagrams: losing only `Tick`s, the sky follows the
  actors frames, and losing only actors frames, it follows the `Tick`s; a late datagram changes nothing, so the sky
  never steps back.
- **Staleness.** The sky is as fresh as the newest of the two datagrams, no fresher. When both are lost or held up
  (a burst of loss, a stalled server, a pump held up), the sky stays at the last heard tick, as the remote actors do
  (they stop after `carry_ms`), while chunks may still arrive on the control stream: the terrain can be newer than
  the sky. Nothing in the transport bounds this: a connection whose streams are acknowledged does not idle out
  while its datagrams are lost. The view says how stale the clock is (`clock_tick` beside `ticks_received` and the
  link's loss in `MorkView::link`), so the HUD and the log can tell it. What it costs: at the recommended factor the
  sky's level changes by one in about 80 real seconds at the steepest (dusk), so a second without a tick-carrying
  datagram moves the picture by about a hundredth of a level.
- **Why not the server's now.** A client cannot know the server's current tick; the input lead
  (`Welcome::input_lead_ticks`) bounds how far ahead an input may be stamped, not how late a
  tick may arrive, so it promises nothing about the sky; and extrapolating by wall time would draw a sky ahead of
  every subject the client holds. Perception (slice 12) judges the server's state at the server's tick.
- **Before a welcome**, `sky` is the day's start, so a loading screen draws what the world will look like.

**The C client.** The terrain's and actors' uniforms, the fog colour and the backdrop's clear colour come from
`view->sky` each frame, not from settings at init (`terrain.c#light_of`, `actors_render.c`, `world_target.c`,
`window_main.c`). Sky light is drawn in `light_colour`. Until Part 3's actor lights land (task 3, within the
tracer), actors are drawn at the sky's level through the same curve, as under open sky: the sim's light outdoors,
and in a cave today's behaviour, brighter than the sim and never darker.

**Black.** The curve draws level 0 black. A voxel neither sky light nor a light source reaches is black, day or
night (call `unlit-black`, revised by the owner's night-tune answer, D-XYRAJCMSOPZD7246: moonlight is not unlit);
wherever any sky light reaches, it is drawn and perceived at no less than the phase's sky floor. Level 0 has no light
by definition, so the 0 is a limit of the mechanism, not a value.

### Part 2. The kit and the wielded item

**Content.** A new shared file, `items.json` (`core/src/content/items.rs#ItemsContent`):

- `kinds`: a keyed map, `<content pack>:<name>` to `{ light: null | { shape, level, colour } }`. `shape` is `point`
  or `{ cone: { half_angle_degrees, range_m } }` (Part 4); `level` is 1..=`MAX_LIGHT`; `colour` full-value as
  above.
  Items are numbered by their rank among the names (D-KXNRJ3JUHPPXMNEZ), from 1, 0 being an empty slot, up to a
  bound of the mechanism (`MORK_MAX_ITEM_KINDS`, 255, a byte on the wire).
- `kit_slots`: how many slots a kit has, 1..=`MAX_KIT_SLOTS` (9, one key each).
- `spawn_kit`: the item names a new character's kit starts with, in slot order, the first wielded. An ordered list of
  names that is one value of the file, which D-KXNRJ3JUHPPXMNEZ allows; checked at load against `kinds` and
  `kit_slots`.

The item names and `kit_slots` are structural (a saved kit is item numbers in slots); every light value and the spawn
kit are tunable (the spawn kit decides only what a new character gets, nothing stored is read by it). The glowstick
enters a new content pack `mork.chemical-lights` (as `skelly.chemical-lights` holds skelly's), and the flashlight
`mork.light-sources`; the spawn kit is the game's choice, in `mork.deadvox`'s composition.

A light is a value of its item, not a mechanism: a mod adds a road flare as one entry, no code (PILLARS.md, content
holds the values). The engine knows a point light and a cone light, which a second game uses as they are
(D-3POLEMZNRYHNLS6C: a lantern, a miner's lamp).

**The server.** `Kit` stops being empty: a character's kit is a row of a kit table in the server's block, sized
`characters × kit_slots` from content at start and frozen (D-PSG42SGCEEZ762OS, D-NQZOY45L24TQMRQ7), indexed by the
character's id, with the wielded slot beside it, so `Character` stays plain data of fixed size and a saved character
is its row (slice 11b). The table has a row for every character, so it is never full on its own. A character made
new, and one put in the place of another (`Characters::create`), is given the spawn kit, its first wielded slot: the
row is written whole, so nothing of the replaced character's kit survives. A character taken up again keeps its kit
and its hand (the milestone's 11a: "its kit does once slice 10 gives it items"). The actor table gains `wielded: u8`,
the item number of the wielded slot or 0, set when the character's actor enters the world and when the hand changes
(Part 4); actors that are not players hold 0 until a kind is given a kit.

**The wire.** `ActorWire` gains `wielded: u8`: after slice/avatar's last build, `ACTOR_BYTES` 35 → 36 and `MAX_ACTORS`
32 → 31, exactly the assert's floor, so another actor byte needs a decision first (L-LV4XWVD3MPHJB3NI). The actor's pitch is already in its state, which a cone needs.

**The client's core.** Each actor told of carries its `wielded`, its own player's too, from the server's actors
frame, not predicted (prediction is slices 8 and 9).

### Part 3. Carried lights and actor lights

A carried light is part of the sim's light model in the core (D-DN5S2O3ILYK6OQWP: "the core carries a sim light model
that answers how lit a point is"):

```
perceived(point) = max( sky(voxel) × sky level / 15,  block(voxel),  each carried light's level at point )
```

**A point light is block light that moves.** It floods from its carrier's eye voxel by the same rule as an emitting
block: it falls one per open voxel it crosses and stops at opaque ones, so it bends round a corner and never shines
through a wall, and a lamp and a glowstick of one level light a room alike. The eye voxel is used because it is open
wherever the actor can be, where a hand point pushed into a wall would put the light out; at half a metre a voxel the
difference does not show. The flood is the one that lights blocks today, made generic over the box it floods
(`LightVolume`'s chunk neighbourhood, a carried light's grid and an actor light's box), so there is one
implementation of the rule. A chunk the replica does not hold is what its column tops make it, as in a mesh
(`LightVolume::begin`, `ActorBox::begin`), so a grid and the mesh it lights read the same world.

**The grid.** A point light of level `L` reaches `L - 1` voxels, so its levels fit a cube of side `2 × (MAX_LIGHT -
1) + 1` around its source: `CARRIED_GRID_SIDE`, a bound of the mechanism (`CARRIED_GRID_VOXELS` bytes). As built, a slot's one
job floods the actor's box (`world::light::ActorBox`, `ACTOR_BOX_SIDE` a side: the largest body, `MAX_BODY_VOXELS`,
grown by `CARRIED_REACH` each way), which holds both the body and the grid around its eye; it reads and pins at most
`ACTOR_BOX_CHUNKS` chunk slots and `ACTOR_BOX_COLUMNS` columns, more than a mesh job's neighbourhood, and up to
`LIGHT_SLOTS` such jobs are out at once. No chunk slots are reserved for them, as they are for cone jobs (Part 4): a
chunk replaced under a pinned job keeps its slot until the job is done (`Replica::retire`), and a chunk's build that
finds no free slot waits and is tried again (`Replica::request`). Whether the box keeps that size, and whether its
pins then need a reserve, is the owner's box-size call (drive-calls/2026-12-10-glow).

**Actor light.** An actor is drawn by the sim's light where it stands, not by a fixed sun: the core keeps, for each
actor the frame tells of, the brightest sky light and the brightest block light over the voxels its body spans, from a flood of
its body's box grown by `MAX_LIGHT - 1` (the same generic flood, in the same `ActorBox` as its grid). Its fragments are drawn at
`max(sky × the picture's sky level / 15, block, each carried light's level at the fragment's voxel)`: never below the
sim at any voxel of the body, so an actor in a cave by day is as dark as the cave, one under the moon is moonlit, and
one beside a glowstick is lit by it. `actor_light`'s sun and sky shares stay, as a shading of that light by the
surface's facing, as the terrain's `faces` and `occluded` shade a face (Part 5 says what the check judges).

**Light slots: what has a light, apart from what is drawn.** The client's session block holds `MAX_ACTORS` light
slots, one per actor the server can tell of in a frame, its own included: every actor told of whose wielded item has
a light, and whose kind the client's content has, gets its grid, whether or not the client draws its model (an actor
past `remote_actors` is undrawn, `Remotes::entry_for`, and its light still lights the ground). An actor of a kind the
client lacks is told to the slots as unlit, and shows no glow until the content is there (D-SQ2DTK2XMIEMFHXM, task
glow-draw): this changed from the design the owner reviewed, under which its light still lit the ground. The slots
follow the actors frame, not `Remotes`' entries. Light interest is actor interest: the server tells of every actor within its interest
(the content's `interest` extent), and every light told of is kept whatever the camera faces; a grid is drawn when its box meets the view,
so a carrier behind the camera lights the ground in front of it. An actor beyond the server's interest is not told
of, and neither its body nor its light is shown, by day or by night, as today.

**Jobs and publication.** A slot's grid, or a drawn actor's actor light, is made by a worker job, on the contract the
replica's meshes follow (`core/src/replica.rs`'s module doc):

- **Inputs are fixed when the job is listed**: the slot's identity (actor id, incarnation, item), the source voxel
  (or the body's box), the item's level, the chunk slots it reads, pinned as a mesh job pins them, and the columns'
  tops, which are not found again while a job reads them (the same module doc). The job writes only into its slot's
  second buffer, never into the published one.
- **Publication is whole**: when the pump takes the job back, and the slot still holds the identity the job was made
  for, the second buffer becomes the published one with its origin, its identity and the versions it was made from,
  in one swap on the API thread. A borrowed view (valid until the next pump, D-WAITJHUJJGGWCIPM) never sees a write.
- **At most one job a slot is out.** What changes while it is out marks the slot due; the job's completion lists the
  next. A job taken back for an identity the slot no longer holds is an orphan and is dropped (as `Replica::complete`
  drops one for a chunk let go).
- **A slot is due** when its carrier's eye voxel (or body box) changes, a chunk under its box is built anew (an
  edit, an install, a repair), let go or first held, a column under it changes its tops, or the item changes level.
- **Withdrawn at once**, not kept until a successor: when the actor leaves the frame, its incarnation changes, or its
  item has no light any more. The slot's grid stops being drawn in that pump.
- **Session release** cancels every job in flight as the session's end does today (`Replica::begin_end`, `Session::cancel_all`): each
  finishes as cancelled and gives back its pins.

What the picture agrees with: every published grid and actor light names the replica's state it was made from, and
the picture is never darker than the sim over that state. The CPU tests judge a publication against the state it
names by keeping that state in the test; the GPU check judges only frames whose publications are all of the current
state (Part 5), so it needs no past state kept.
That is the contract terrain has today: a mesh is drawn until its successor is built (`Replica::complete_mesh`), and a
remote actor is eased toward where it was told (`Remotes::advance`), so no picture equals the replica of this instant.
Between a change and its job's publication the picture shows the state before: a carrier's light a voxel behind it,
or for a pump a new wall lit from the side it now shuts off, which is brighter, never darker, than that state. A
light of a new item, or of an actor newly told of, is drawn once its first grid is published; until then the
picture lacks it, as it lacks a chunk not yet built. How long that is, a pump or two in the measured runs, is a perf
line of task 3 (publication latency, p99), so it is seen and not assumed.

**The C API.** `mork_core_light_slots(core, MorkLightSlots *out)` and `mork_core_light_slots_taken(core, uint64_t
through)` (the contract is in Storage and API, below). The C client only uploads and draws.

**The picture.** The terrain's fragment stage takes, for each published grid whose box meets the view, the level
of the voxel in front of the face and the blend of the levels around the point, and uses the brighter: smooth, and
never below the sim's level in front of the face. On a coarse mesh (D-ZNEPML7YU2PGJMU4, past the distance content
sets for fine meshes), a face takes the brightest level in its cell and in front of it, as `mesh_coarse` lights it,
from a max-pooled copy of the grid at that cell size, made by the same job (one level for each coarse step). Each
source (sky, block and every carried light) is drawn at its own level in its own colour, and the picture takes the
brightest channel by channel: with white light it is today's picture, and since every colour has a full channel the
brightest channel is never below the brightest source drawn alone.

**Merging: fewer lights for the GPU** (the owner's crowd call, crowd-fix = merge-on-cpu). Lights that overlap are
drawn as one, merged on the CPU, so the GPU shades fewer grids where carriers crowd. The rule
(`core/src/replica/lights.rs#Lit`, `#merge_lights`):

- **What overlaps**: carried lights of exactly one colour whose lit voxels together fit one grid. A light of level
  `L` lights the voxels within `L - 1` of its eye on each axis (its grid's centre), a box `2L - 1` across; lights
  overlap when the box holding all of theirs is at most `CARRIED_GRID_SIDE` (29) on every axis: glowsticks (level
  8, 15 across) merge while their eyes are within 14 voxels of each other on every axis. Lights of other colours are
  never merged, since the picture's brightest channel of two colours is not one colour's; a dark light is left
  alone.
- **Which merge**: a group grows from the light farthest from the middle of the lights left (the first slot on a
  tie), by the nearest light left (by the largest axis of the eyes' distance, then the first slot) whose lit box
  still fits with the group's, each tried once; then the next group from those left, until none is left. Growing
  from a crowd's edge leaves the rest of it whole, as covering a line from its end does, which is the fewest grids
  along a line; elsewhere it is greedy, not the fewest possible. Deterministic; the light a group grew from leads it
  and its slot holds the merged grid. (A first cut took the largest group first: it split the walkers' row into
  three grids where two fit.)
- **Position and intensity**: the merged grid is centred on the box its lights light (its lowest corner the box's,
  less half the spare voxels on each axis, rounded down), in the shared colour, at the brightest level of its lights.
  Its grid is, voxel by voxel, the brightest of the lights' grids, each shifted from its own corner to the merged
  one, and its pooled copies are pooled from that grid as a job pools its own. Within one colour
  the picture already takes the brightest of the lights' levels at each voxel, so at every voxel, and on a coarse
  face, which only takes maxima, the merged grid draws what its lights drawn apart draw. A fine face also
  interpolates between voxels, and the brightest taken before interpolating is never below the brightest of the
  lights interpolated apart: the merged picture is never darker, and can be slightly brighter between voxels where two
  lights overlap. A light that overlaps none is drawn as before. Whether that brightening is acceptable is the
  owner's call (drive-calls/2026-12-10-review-31, merge-brighter); a test sampling a merged grid against its lights
  apart is B-63OB62Q6TRLYZ7JJ.
- **When**: at the end of each pump that published or withdrew a light, on the API thread, into a third buffer of the
  lead's slot (`session::MERGED_BUFFER`) that no job writes. A lead is merged again when its lights changed, or any of
  them was published anew; a slot whose drawing changed is marked changed for the client. The C API's slots are the
  lights as drawn: a slot merged into another's is not live, and the lead's slot names the slots it holds
  (`MorkLightSlot::merges`). `Replica::light_slots` still tells of every light alone, for the tests and the check.

**The server.** The server needs no grid this slice. Perception (slice 12) asks the same core function for the
point it judges, over the chunks of the sim's reach, which cover a light's 7 m around every player.

### Part 4. The flashlight: a cone light, and choosing the hand

**Choosing the hand.** `Message::Input` gains `hand: Option<u8>`, the kit slot the player wants to wield, sent only
in the input made when the player chooses, so the hand a character keeps is the server's and outlives a session with
no client knowing it. It is applied at the tick boundary like the rest of the input (D-NQZOY45L24TQMRQ7); a refused
input's choice goes with it, as its build does. An empty slot is an empty hand, a choice a player may make like any
other, not a failure. A slot past `kit_slots` is never sent: the API refuses it (`MorkResult_BadArgument`, as a pitch
past straight up is), and a server that receives one treats it as the malformed input it is (Reporting). The
client's controls (`client.json`) bind a key to each slot, up to the most slots any kit has, as they are the client's
and the kit is each world's: a key past the joined world's kit chooses nothing, and a choice made before the join
that the joined kit lacks is dropped, never ending the run. Naming the keys in the client manual is left to a
backlog item task/hand harvests.

**The model.** A cone light is the spike's (06f11ca, `sim.rs#Cone`), in the core: from the carrier's eye along its
look (yaw and pitch, already on the wire), a point within the cone's half angle and range is lit at a level that falls
linearly from the item's to 0 at the range, if the straight line from the eye to it crosses no opaque voxel (a voxel
walk in the eye's chunk frame, D-NSOU4ADVCOQXUYOB). It answers for a point, not a voxel, as perception asks.

**Content.** Task 6 adds `cone` to a light's `shape` (B-7HLZBAHHXMOUANL6; until then content cannot name a light the
engine would ignore): `cone` (`half_angle_degrees` 1..=89, `range_m` up to `MAX_CONE_RANGE_M`, a bound of the
mechanism that sizes a beam's box, below) only for a cone, each refused at load past its bound.

**The beam's pose and its box.** A beam has two parts with different lives:

- **The pose** (the eye's point, yaw, pitch) is the carrier's state in the newest actors frame applied, not the
  eased drawing of it, and is written into the slot's header by the pump that applies the frame, with no job: turning
  in place and moving within a voxel move the beam in that pump.
- **The opacity box** (a bit a voxel) is centred on a voxel and reaches `MAX_CONE_RANGE_M` plus one voxel each way,
  `2 × (MAX_CONE_RANGE_M / 0.5 + 1) + 1` = 83 a side, rounded up to the coarse level's 4-voxel blocks, 84 (75,248
  bytes with the coarse level, `BEAM_BOX_WORDS`), so it holds every walk from any eye within its centre voxel. It is rebuilt by a job, on the contract above, when the eye enters another voxel or a chunk or
  column under it changes; the pose plays no part in it.
- **Coherence.** The pose is published only with an eye inside the published box's centre voxel: while the eye has
  left it and the new box is out, the beam keeps the newest direction and the last eye that was inside, so the walk
  never leaves its box; the new box and the new eye are published together. A box listed for an identity the slot no
  longer holds is dropped, as a grid is.

**The cone job's inputs.** A box of 84 spans at most seven chunks a side: up to 343 chunk slots and 49 columns, which
the job pins and reads as a mesh job does. They are frozen: the session block holds `MAX_CONE_JOBS_OUT` (2) input
tables of 343 slot references and 49 column references (no versions: the job builds from what is held), and at most that many cone jobs are out
(own beam first, then nearest); a due beam past it waits its turn. A chunk the client does not hold is what its tops
make it, as in a mesh; a column the client does not follow is open air (brighter, never darker, and over terrain the
client neither holds nor draws); a followed column whose tops are not yet known keeps the job unlisted until they
are, as a mesh waits for them. A chunk replaced under a pinned job keeps its slot until the job is done
(`Replica::retire`), so the session's chunk slots gain a reserve of `MAX_CONE_JOBS_OUT × 343` at freeze, stated
in its footprint: a cone job never takes a slot streaming needs.

**The picture: how a beam is shadowed (call `cone-shadows`).** Whatever the answer, every beam drawn is occluded as
the sim occludes it; no beam is ever drawn through a wall. The recommendation: each beam is walked per pixel through
its published box, the sim's own walk in the shader, from its published pose. A pixel is lit where the walk is clear, the walk's ends decided as the sim's are (a point on a face
is walked to from the voxel in front of it); the check skips a pixel too near a voxel's edge to say which voxel it
shows, instead of judging it, so the walk has no margin of its own; the outward soft edge stays outside the sim's cone. That holds on coarse
terrain too, where a shadow map of the coarse meshes would shadow more than the voxels do, and for every beam told
of, so there is no count of shadowed beams to overflow. The other answers keep the spike's shadow maps for some beams
and use this walk for the rest; the call lists them with what is measured and what is not.

### Part 5. The never-darker check on the GPU, and the night's measures

**The check** returns (pulled by criterion 5; task/check, D-YFHP4XFISQ2KNXGW): in a check run, the world pass and the actors'
pass also write, for each pixel, the brightest channel of its light factor before the face's shading and its
camera-relative point to a second target; the client reads both back and hands them to the core
(`mork_core_check_light`), which judges each point against the curve of `perceived` over the replica (the view
settings' curve, which the core is given at init from the same content the shader is), lighting each chunk's
neighbourhood once per check, and returns the counts, the worst shortfall and its voxel. The value judged is the
light factor the colour is built from, not a level carried beside it: a shader that darkens the light before it
fails. What is built from it after (the albedo, the shading by facing and occlusion, `faces`, `occluded`, the actors'
shares, the fog, the blit, the driver's colour path) is not judged, as the CPU test and the spike's check did not
judge it; the darkening on purpose proves the readback and the judging, not that. Nor is the arithmetic of a run that does
not check judged: a check run builds the colour from the light factor apart, a run that does not check from one fused
product with no such factor, so the check costs the standing frame run nothing, and a fault in the fused product alone
passes every check. The comparison is Rust's (D-WAITJHUJJGGWCIPM: the C client does the readback, the core the rule).
Points within a hundredth of a voxel of an edge are skipped and counted, as the spike's were; a tolerance of float
noise, a named constant.

**Settled frames only.** The oracle is the core's own, computed afresh at judging from the replica: each chunk's
neighbourhood flooded again, each slot's grid flooded again from its source, each beam walked from its pose; never
the published buffers the picture drew, so a darkened picture fails however its inputs were made. The replica it
reads must be the state the frame drew, so the check judges only a settled frame. The core keeps a settle epoch,
raised by every publication (mesh, grid, actor light, box, pose), every chunk or column change and every actors
frame that changes a slot's identity or an actor's body box; the view says `settled` when nothing in the held volume
or the slots is out or due. The C client hands the check the epoch and `clock_tick` of the view it drew from; the
core judges only if that view was settled and the epoch has not moved since, and judges the sky at that
`clock_tick`; otherwise it judges nothing and says `unsettled`. The shot suite tries the next frame, up to
`camera.check_settle_frames` (content, `view.json`), and a shot never settled fails as such. Shots are taken at standing
viewpoints with the watched player idle, so they settle; a carrier moving or an edit between drawing and readback
makes the frame unsettled, never passed. What moves is held to the sim by the CPU tests of Part 3, which keep the
states they judge.

What it covers: every terrain and actor pixel, in every shot the shot suite takes in a check run, by day and by
night. CI's scenarios draw in software (llvmpipe), so CI shows the check over Mesa's software path; a real GPU's
driver is shown by the same check runs on the reference machine (`mise run deploy`).

**Shots and frames.** The shot suite gains night viewpoints: open sky under the moon, a cave, and a watched player
carrying a glowstick (`frames_seats`), then the flashlight. A night frame run (`scripts/night.sh`, on `frames_run`
with a night content set, and listed among `bundle-run.sh`'s runs and measurements so the gate of `budget.sh` waits
for and judges it as it does the standing frame run) measures the frame on the reference machine: the glowstick on
the watched player, the own flashlight, the night sky.

### Reporting

D-WKXBE4UQWRSC7MZS: every failure an end user meets has a plain message on screen and its detail in the log, and a
test reads the detail. This slice adds no failure a player meets in play: an empty wielded slot is an empty hand. The
failures it adds:

| Failure | Who meets it | On screen | In the log | Test |
|---|---|---|---|---|
| `time.json` or `items.json` invalid (a phase out of range, a light colour not of full value, a spawn kit naming no item or past `kit_slots`; from task 6, a range past `MAX_CONE_RANGE_M`) | operator at start; player on join | the server does not start; the client declines with `ContentUnusable`'s text, as for any content it cannot run | `ContentError::Invalid` naming the file, the key and the value, as the content loads report today | the content tests assert the detail's file, key and value |
| A hand past `kit_slots` from a peer | operator | none (no player sees it) | the server's session log: the field, its value, the kit's slots, the peer; the session ends as a malformed input's does | a scenario test sends one through the raw protocol and reads the log line |
| The light slots' storage past what the GPU reads | player at start | the client stops with the plain message terrain's storage check gives (`client/src/terrain.c#terrain_init`) | the bytes asked and the limit | the C API test reads the message with a limit set low |

### Storage and API

Every table is sized from declared capacities and frozen (D-PSG42SGCEEZ762OS):

| What | Where | Size | Frozen |
|---|---|---|---|
| Day phases, frozen and sorted by hour | the content block, `TimeContent` | `MAX_DAY_PHASES` × a phase (≈ 16 bytes) | content load |
| Item kinds and their lights | the content block, `ItemsContent` | item count × a kind (≈ 24 bytes), at most `MORK_MAX_ITEM_KINDS` | content load |
| Kit table | the server's block | `characters × (kit_slots + 1)` bytes | server start (D-NQZOY45L24TQMRQ7) |
| Light slots: identity, origin, versions, due, a job out | the session block | `MAX_ACTORS` × a header | session freeze (D-VJ4AJBXXRDPTBKNA) |
| A slot's light, published, second and merged buffer | the session block | 3 × the slot's bytes: `CARRIED_LIGHT_BYTES` for a point grid with its pooled copies; a beam's box (75,248 bytes, 75,264 at the block's alignment) has two buffers a slot, published and second, as a beam has no merged one | session freeze |
| Actor lights | the session block | `MAX_ACTORS` × 2 levels, published and second | session freeze |
| A flood's scratch | each worker's scratch, beside `LightVolume`'s | the largest box flooded: an `ActorBox`, `ACTOR_BOX_SIDE` a side (B-YPZKNWQ6F4WOIWVI) | worker start |
| The check's samples, sorted by chunk | the process block, only when the client is started for checks | the render target's pixels × (a 16-byte sample + a 16-byte `Order`: its chunk and index + a 2-byte `BeamSides`, the beams' level on a face's front and behind sides): 31.3 MB at 1280 × 720 | process init |
| The check's oracle | the same | one `LightVolume` (a neighbourhood at a time, the samples sorted by chunk), `MAX_ACTORS` grids flooded afresh (829 KB), a fresh beam opacity box (75,248 bytes, built from the chunks held), the settle epoch | process init |
| Cone job inputs | the session block | `MAX_CONE_JOBS_OUT` × (343 chunk slot references, 49 column references; no versions, the box is built from what is held); the chunk slots' reserve of `MAX_CONE_JOBS_OUT × 343` | session freeze |
| GPU: the slots' mirror and its staging | `terrain.c`, as the pages' (`terrain_init`) | `MAX_ACTORS` × a slot's bytes, twice | renderer init |
| GPU: the check's target and readback | `world_target.c` and `light_check.c`, in check runs only | the render size × 16 bytes | renderer init |

Each footprint is stated at its freeze (`mork_core_session_footprint`, which the C API tests read), held to the memory budget, and counted by the
allocation tests, which also run a session's load, its release and worker completions, not only steady pumps.

The C API (D-WAITJHUJJGGWCIPM):

- `MorkResult mork_core_light_slots(MorkCore *core, MorkLightSlots *out)` (`capi/src/ffi.rs#mork_core_light_slots`):
  `*out` is written only on `MorkResult_Ok`, while a session's world is held; `MorkResult_BadState` while none is
  (`capi/src/state.rs#light_slots`), and `MorkResult_BadArgument` for a null `out`, each leaving `*out` untouched.
  `*out` is borrowed until the next pump; what it holds is `capi/src/lights.rs#MorkLightSlots` and `#MorkLightSlot`:
  a slot by slot number, its fields the carrier's identity, its light and its bytes, the masks of slots that hold a
  light and of slots changed since the last acknowledgement, and the sequence of publications. A slot's corner is the
  world voxel of its grid's lowest corner, not relative to the camera's chunk. Settled in task/glow-shade: it
  becomes camera-relative in the C client, as terrain does (D-ZS43UVPNS5JBWJAV): each frame `carried_seen`
  (`client/src/carried.c`) takes the camera's chunk times the chunk's edge from each listed light's corner in 64-bit
  integers, which a light within the server's interest leaves small, and hands the GPU that offset in voxels, with
  the eye's offset in its chunk as a float; no world coordinate reaches a float. A lead's slot holds the merged light
  (Part 3, Merging), its `merges` the other slots it draws, which are then not live. The slots hold point lights
  alone; a beam's pose and box come by `mork_core_beams`.
- `MorkResult mork_core_beams(MorkCore *core, MorkBeams *out)` (`capi/src/ffi.rs#mork_core_beams`): each light slot's
  cone light, its pose this pump and its box, valid until the next pump; a slot's box is new where
  `mork_core_light_slots` names the slot among its changes. No session's world held is `MorkResult_BadState`.
- `MorkResult mork_core_light_slots_taken(MorkCore *core, uint64_t through)`
  (`capi/src/ffi.rs#mork_core_light_slots_taken`): acknowledges the changes up to the sequence `through`, as
  `mork_core_terrain_taken` does; a `through` past the latest is `MorkResult_BadArgument` and acknowledges nothing,
  and no session's world held is `MorkResult_BadState`.
- The actors' rows gain `wielded` and their actor light (two levels).
- `MorkResult mork_core_check_light(MorkCore *core, const MorkLightFrame *frame, const MorkLightSample *samples,
  uint32_t count, MorkLightCheck *out)`: `frame` holds the settle epoch and `clock_tick` of the view drawn. A null
  `core`, `frame` or `out`, a null `samples` with `count > 0`, `count` past the render target's pixels, a core
  started without the check's storage, or any sample whose brightness is not finite or outside 0..=1 (a fine terrain
  face), 2..=3 (an actor's surface, marked by 2 added to its brightness) or 4..=5 (a face meshed coarse, marked by 4)
  or whose point
  is not finite or lies past the view distance from the camera's chunk is `MorkResult_BadArgument`; no session
  connected is `MorkResult_BadState`; either leaves `*out` untouched. On `MorkResult_Ok`, `*out` says whether
  the frame was settled, or that a carried light's box was not all held, and if it was judged, the counts (judged,
  lit, carried, beamed, actors, coarse, coarse-beamed, skipped at an edge or seen edge-on, outside what is held,
  darker than the sim), the worst shortfall and its voxel.
- `mork_core_send_input` gains `const uint8_t *hand`, null for no choice; a slot past `kit_slots` is
  `MorkResult_BadArgument`.

### Where each value and mechanism lives

| What | Where | Why there |
|---|---|---|
| GameTimeFactor | `time.json`, `mork.deadvox`'s composition | A value of the game (D-ACRGUUGY43XFEXGW); shared because both ends compute the sky from it |
| Day phases, sky level, sky and light colours, the start | `time.json`, `mork.day-cycle` | The sim's level and the look of one sky, in one entry, shared as a block's colour is (D-4LRBHAGACUTIZZP6) |
| Items, their lights, kit slots, spawn kit | `items.json`, `mork.chemical-lights`, `mork.light-sources`, `mork.deadvox` | Game rules and values in content; a new light is an entry |
| Key per kit slot | `client.json` controls | How one player plays is their client's |
| Curve, fog distances, actor shares, sun direction | `view.json` (local) | How one client shows the world, as today |
| Game time and sky arithmetic | `core/src/world/day.rs` | Both ends, integers, one function |
| Flood, point light, cone, `perceived` | `core/src/world/light.rs` | The one sim light model (D-DN5S2O3ILYK6OQWP) |
| Light slots, actor lights, jobs, publication, the check's rule | the core (replica, workers), capi | Every rule in the core (D-WAITJHUJJGGWCIPM) |
| Tick, game time at start, kit table, hand | `server/src/sim.rs`, `characters.rs`, `actors.rs` | The authority owns the inputs (D-B55FU43Y54ZJ5EEM) |
| Upload, shaders, readback | `client/src/terrain.c`, `actors_render.c` | Only what needs a GPU |

The cornerstones: game time is a function of tick numbers only, never of the wall clock, on either end
(D-276Z5EFVMZJ73CIW, D-B55FU43Y54ZJ5EEM); every table is sized from declared capacities and frozen
(D-PSG42SGCEEZ762OS); the engine's names are game-neutral and deadvox's are content (D-3POLEMZNRYHNLS6C); the
server sends data, never code (D-KLDRXVXUNT5YLWRL); the C client stays on its side of the API
(D-EXHBTKQYWWCHTYMC).

## The tracer

The narrowest increment that runs end to end and can be played: **night falls on the server's clock, and a player
spawns with a glowstick that lights the dark around them, and lights them, on every client.** Parts 1, 2 and 3,
whole:

- time from content, the server's tick and game time at start, the welcome's field, the core's integer sky, the
  picture's sky of the newest tick heard, black for level 0, colours from the day cycle; `view.json` loses its sky;
- `items.json` with the glowstick, the kit table, the spawn kit, `ActorWire::wielded`, kits kept across a reconnect
  and reset on a replacement;
- point lights in the core's model; light slots for every actor told of, with their jobs and publication; actor
  lights; the light-slots view; terrain and actors drawn by them;
- tests: the core's day, flood, slot and actor-light tests, the CPU never-darker test extended to grids, actors and
  the sky level, the scenario tests of time, kit and carried light (Tests), the allocation tests, shots by night with
  and without a glowstick.

For the owner's play, the base set starts its world at 19:00, in the dusk: at the recommended factor full night
(20:30) comes 11 minutes 15 seconds after a demo server starts, the glowstick showing against the falling light
before that.

What the tracer leaves for later, and why that narrows rather than cuts:

- **The flashlight and choosing the hand** (Part 4). With one item there is nothing to choose; the glowstick is in
  hand from spawn, which is the kit's rule, not a stand-in. Nothing built now is replaced: the input field and the
  cone are added beside it, and the light slots widen to the beam's box.
- **The GPU never-darker check** (Part 5). Main holds the picture to the sim through the CPU test today
  (D-DN5S2O3ILYK6OQWP's consequence), and the tracer extends that test to every new source and to actors; the GPU
  check is the same standing promise made stronger, and the flashlight, whose per-pixel walk the CPU test cannot
  see, is built against it.
- **The night frame budget** on the reference machine. The tracer's perf lines measure its own costs on the frame
  run that exists; the night scene's judgement waits for the flashlight, which dominates it.
- **What a carried item looks like.** The light is drawn; the stick in the hand is not, as no asset pack holds one
  yet. A missing model draws nothing wrong; it is backlog for the item models.

Nothing in the tracer is a placeholder to be replaced, and nothing in it is drawn darker than the sim: each part is
the final mechanism at the scope of one item.

## Tests

Core (unit):
- `day`: `game_ms` against a reference that adds whole ticks with the remainder carried (the closed form equals it
  at every tick, so the two can never drift); welcome ticks mid-run and after skipped periods give the closed form;
  a factor and tick rate that do not divide; `MAX_GAME_TIME_FACTOR` at `u64::MAX` ticks splits into a day that fits;
  the interpolation in thousandths across midnight; light colours of different brightest channels (red to blue, green
  to red) normalised to full value with the hue kept; a golden table of tick to sim level and colours, the same on
  every build.
- The client's sky: `clock_tick` starts at the welcome's tick; `Tick`s lost alone, actors frames lost alone, both
  lost, and either out of order give the sky of the newest tick heard on either, never stepping back; through a dawn
  the picture's sky equals `day::sky` of that tick exactly.
- `light`: a point light's grid equals `LightVolume`'s flood of a block of the same level at the same voxel, by a
  reference search as `the_flood_is_the_light_of_the_nearest_sources` does; a grid around a wall does not pass it;
  the pooled copies are the max of their cells; an actor light is the max of the flood over the body's voxels;
  `perceived` with the sky at night and a carried light.
- Light slots: a job finishing after its carrier moved, after another job's (out of order), after its actor left or
  its incarnation changed, or after the session ended is dropped or published as the contract says; a wall placed
  under a published grid marks it due and its successor does not pass the wall; an item changed to one without a
  light withdraws the grid in that pump; with `remote_actors` full and a seventeenth told actor carrying a glowstick,
  its grid is published; a carrier outside the camera's frustum has its grid drawn where its box meets the view.
- The CPU never-darker test: for faces in front of which a carried light reaches, fine and coarse, the level the
  picture's rule gives is never below the sim's over the state the grid names; an actor's level is never below the
  sim's at any voxel of its body; and the picture's sky level against the sim's at the tick.
- Content: `time.json` and `items.json` load and refuse with the detail (Reporting); item names and `kit_slots` move
  the structural identity; light values, the spawn kit, the factor and the phases move only the full digest;
  `view.json` changes move neither; each payload round-trips through the shared content's encoding. `time.rs` and
  `items.rs` join `PROTOCOL_SOURCES`, so a change to their schema moves the protocol digest.
- The cone (Part 4): lit inside, dark outside the angle, past the range and behind a voxel, in the eye's chunk frame
  far from the origin; the opacity box's walk equals the sim's at every voxel centre and at points on voxel faces,
  from any eye in its centre voxel. The pose: turning in place and moving within a voxel move the beam in that pump
  with no job; entering another voxel lists a box and holds the eye until it is published with the new eye; a box
  completing late or for a replaced actor is dropped; a chunk edited under a box marks it due.
- The cone job's inputs: a box across seven chunks a side pins 343 slots and 49 columns; a column not followed is
  open air; a followed column without tops keeps the job unlisted; a third due beam waits while two are out; the
  held volume streams at full slots while two cone jobs are out, and no slot is starved.
- The GPU check's oracle (task 5): an edit or a carrier's move between drawing and readback gives `unsettled`, not a
  pass; a settled frame from a shader darkened on purpose fails, for terrain and for actors.

Server (scenario, `server/tests/scenarios/night.rs`):
- `the_clients_sky_is_the_servers_at_every_tick`: two clients joining at different ticks compute the server's game
  time and sim level at every tick both hear; a client whose `Tick` datagrams alone are dropped by the conditioner
  follows the server's sky through its actors frames while chunks and actors keep arriving; one whose `Tick`s and
  actors frames are both dropped for a while shows the sky of the last it heard, then the server's again.
- `night_falls_on_the_servers_clock`: a set with a short day; the sky level reaches the moon's level and comes back.
- `a_new_character_spawns_with_the_kit_and_its_first_slot_wielded`; `a_character_taken_up_again_keeps_its_kit_and_hand`
  (a reconnect, after a hand change once task 4 lands); `a_replaced_character_starts_with_the_spawn_kit` (a stranger
  takes the place of a character with a changed kit and hand: the row is the spawn kit, its first wielded slot).
- `every_client_sees_the_glowstick_wielded`: a second client's actors show the first player's `wielded`, and its
  light slots a point light at that player's eye, its grid lit around them.
- `a_hand_of_an_empty_slot_empties_the_hand`, `a_hand_past_the_kit_ends_the_session_with_the_detail_in_the_log`, and
  `the_flashlight_wielded_is_seen_by_every_client` (Part 4).
- `server/tests/allocation.rs`: the kit table counted in the block's footprint; no allocation across steady ticks
  with kits and a hand change. The client's session footprint counts the light slots; no heap across steady pumps
  with carriers moving, nor across a session's load, release and the workers' completions.

C client: the C API test reads the slots' refusals, bounds and acknowledgement through the C API with no actor
told of (`capi/tests/c_api.rs#the_light_slots_are_read_and_taken_through_the_c_api_within_their_bounds`); a session
with a carried light is driven by `every_client_sees_the_glowstick_wielded`, above; the shots of Part 5, each under
the GPU check once it lands.

## Alternatives considered

- **The server sends the time of day** (a field in every `Tick` or actors frame). Bandwidth for a value both ends
  can compute, and a second source of truth beside the tick; the game time at start, sent once, keeps the tick the
  only clock.
- **Extrapolating the client's clock** past the last heard tick, by wall time. A sky ahead of the replica's chunks
  and actors, so a picture of no state the client holds, and a second clock to keep in step; the newest tick heard
  keeps one now, for the sky and the inputs alike.
- **Float arithmetic for the day.** Clients and servers of different builds and platforms must agree on the sim's
  level, or one draws darker than the other judges; integers make that a property of the code.
- **Relighting the chunks under a moving light.** A step of the carrier would remesh up to eight chunks and upload
  their pages, a frame or more behind it; a grid per light keeps the meshes static and costs 24 KiB.
- **An unoccluded point light in the shader.** Never darker than the flood (a straight line is never longer than a
  path), but it lights through walls, which shows players behind them: brighter than the sim by far more than the
  edge brightening D-DN5S2O3ILYK6OQWP tolerates.
- **Light slots per drawn actor** (`remote_actors` and the own). Fewer bytes, but an actor left undrawn would lose
  its light, which then draws darker than the sim (M3 of the review).
- **Actors lit by their shares scaled by the sky level.** It follows the clock but not the place: an actor in a cave
  by day would still be lit as under the sky.
- **The kit as a fixed array in `Character`**, sized by the mechanism's bound: headroom in a frozen table is waste or
  a second limit (D-VJ4AJBXXRDPTBKNA); a table sized from `kit_slots` is exact.
- **The spawn kit in `server.json`**: a server-only value, but the kit is the game's rule, which mods change through
  content packs; `actors.json`'s `player` is the precedent.
- **An empty wielded slot refused.** A refusal a player makes by pressing a key, which would need a reason on the
  wire and on screen for a choice the game can simply honour.

## Risks & open questions

- **The light loop's GPU cost.** Each fragment tests every light slot whose box meets the view. Two players cost
  little; the bound is `MAX_ACTORS`. Measured in task 3: seven carriers in view were over the budgets, and lights
  that overlap are now merged on the CPU (D-DM4OXZNMGQ7R2LQA, "Merging" above), which put seven at the budget line
  rather than inside it. Drawing actors first and terrain nearest first then brought seven inside it
  (D-U7L7SO3U36QOEKYE).
- **Publication latency.** A grid is a worker job behind the mesh jobs; while a join streams chunks it may wait
  longer. Task 3 measures it with carriers walking while the held volume streams; whether a pump or two reads as lag
  is the owner's eye in play.
- **The per-pixel walk's cost** (call `cone-shadows`): a walk of at most 40 voxels' length visits at most
  `1 + ⌈√3 × 40⌉ + 3` = 74 voxels (the eye's offset within its voxel adds at most one crossing an axis), unmeasured; task
  6 measures it first on the reference machine, against the spike's measured shadow pass.
- **Coarse terrain** under a beam or a light: a coarse face is as bright as the brightest light across the cells it
  stands for (`mesh_coarse`'s rule): the pooled grids follow it, the shader of a coarse face (its mesh level, past 0)
  walks to the voxel in front of it and to the one behind, each point with its own angle, range and walk, and takes the
  larger, and the check, told a face is coarse by its sample's mark, demands the brighter of the two open voxels'
  levels, a fine face being lit from the voxel in front alone (glass and lamps leave open voxels on both sides of a
  fine face too). The
  GPU check covers it in `glow-beam-coarse`, which needs coarse-beamed pixels to pass.
- **Fog in caves**: settled by task/cave-fog and task/fog-soften (D-UHPLHWSKSBGO7K5L). Short of the fog's
  last stretch (`view.json`'s `fog.to_sky`), fog fades a lit place toward the sky only as far as sky light reaches it,
  so cave walls fade into the dark by day as by night; over that stretch it turns a place the sky light reaches to the
  sky's colour, so the view's end melts into the sky. Places no sky light reaches stay dark to the end, lit or not.
- **Brightness and gamma** (B-JY4HKYVLDYMUESVT) is untouched and matters more once night is black.
- **A client of another build** computes the sky with its own `day.rs`. The handshake does not compare builds
  (D-SD7M4DRPYS7VCG7N); the golden table makes a change to the arithmetic a visible test change.

## Decided in the design

- The sky's level and colours are shared content in `time.json`; `view.json` keeps how one client shows the world.
- Game time travels as the game time at the sim's start, once, in the welcome; the rest is derived from the tick.
- The day's arithmetic is integer and closed-form in the tick; light colours are normalised to full value after
  interpolation.
- The client's clock is the newest tick heard on the welcome, a `Tick` or an actors frame; the picture's sky is the
  sky of that tick, as stale as those datagrams and no more.
- Level 0 is black (subject to `unlit-black`).
- A point light floods from its carrier's eye voxel by block light's rule, through one generic flood.
- A light slot per actor the server can tell of, apart from what is drawn; jobs publish whole, from fixed inputs,
  one out a slot; the picture is never darker than the sim over the state each published piece names.
- Actors are drawn by the sim's light over their body's voxels; their shares are shading.
- Colours are full-value hues; the check judges the brightest channel of the light factor; sources combine channel
  by channel at their brightest.
- The kit is a table in the server's block, `characters × kit_slots`; the spawn kit's first slot is wielded; a
  replaced character's row is the spawn kit; an empty wielded slot is an empty hand.
- "Wielded", "carried light", "point light", "cone light", "actor light" in code and docs, never "held"
  (D-WBK5FRXWG7ZVCJJW).

Harvest candidates at close: a decision for the day's clock and its transport (the newest tick heard); one for carried
and actor lights (the model, the slots, publication, the combination by channel); one for the kit; the amendment of
D-ZS43UVPNS5JBWJAV as `cone-shadows` is answered.

## Calls for the owner

Taste values are content: each has a default here and the owner tunes it in play. The calls below are the ones a
default would decide for the owner, on one sheet in this order. `day-length` and `unlit-black` gate task 1's merge;
`cone-shadows` gates task 6; `criteria-wording` gates nothing in code. The reference machine's frame, GPU and memory
budgets are confirmed on its Radeon (owner, 2026-12-10, D-CBCY4M2MH23FPM7A); task 7 judges this slice's
valid measured runs against them.

**day-length: How fast does game time run?** Game time runs at a fixed multiple of real time (D-ACRGUUGY43XFEXGW),
and every timed thing in the game (reading, crafting, how long a glowstick burns later) is written in game time. The
multiple also sets how long a day and a night last. With the default phases (dusk 18:00–20:30, night to 05:00, dawn
to 07:00):

- **8× (recommended): a game hour is 7½ real minutes; a day 3 real hours.** Dusk takes 18 min 45 s, night 63 min
  45 s, dawn 15 min. It is the factor skelly's day cycle runs at (`clockRatio: 8`), the owner's earlier tuning in
  another game; nothing in mork yet shows it fits, and the tracer's play is the first evidence. Night is a long
  stretch to survive, not a flicker.
- 24×: a game hour is 2½ real minutes; a day an hour. Dusk 6 min 15 s, night 21 min 15 s, dawn 5 min.
- 72×: a game hour is 50 real seconds; a day 20 real minutes (Minecraft's). Dusk 2 min 5 s, night 7 min 5 s, dawn
  1 min 40 s. Night comes often; long actions become long in game time (30 real seconds of reading is 36 game
  minutes).

**unlit-black: Is a place no light reaches black by day too?** Today a cave by day draws at a dim grey floor. The
light decision says "black without light". The design makes level 0 black everywhere.

- **Black, day and night (recommended):** one rule; caves become pitch black without a light, which the glowstick
  then answers.
- Black only at night: the grey floor stays by day. A second rule, and a cave's look would change with the clock
  outside it.

**cone-shadows: How are flashlight beams kept from shining through walls?** D-ZS43UVPNS5JBWJAV allows one beam a
shadow pass, the world drawn again from the light, measured at 1.1 ms of GPU on the reference machine for the whole view (the spike).
Every other beam would then light what lies behind a wall and show where its carrier stands, so each answer below
occludes every beam; they differ in how. Every answer amends D-ZS43UVPNS5JBWJAV, recorded after task 6 measures it.

- **Every beam walked through the voxels (recommended).** The shader follows each beam's light through the voxels it
  crosses, the same walk the game uses to judge who is lit, so what a player sees lit agrees with what the game
  counts lit, within the check's edge tolerance and subject to the publication contract (its latency measured in task 6), for
  every beam, on near and far terrain alike. Shadows are sharp and follow the blocks' edges. No shadow pass, and no
  cap on shadowed beams of its own: every beam the light slots hold (one per actor told of) is walked. Its cost is not measured: task 6 measures it first, and if it does not fit the GPU budget the
  call returns with the numbers.
- Shadow maps for the nearest beams, the walk for the rest. The own beam and the nearest others, up to a number
  measured on the reference machine, get the spike's shadow pass limited to their reach (its cost so limited is
  unmeasured); beyond that number and on far terrain, where a shadow map of the coarse meshes would shadow too much,
  beams are walked. Two ways of drawing one light, each held to the game by the check.
- Only the own beam shadow-mapped, as the decision has it; every other beam walked. The previous option with a
  number of one.

**criteria-wording: The slice's criteria say "held item" and "held light".** The naming decision gives "held" to the
chunks a client keeps (D-WBK5FRXWG7ZVCJJW), and the code and docs write "wielded" and "carried light". Answered 2026-12-10: restate, in the owner's word "wielded".

- **Restate the criteria (recommended):** criterion 3 "the first wielded item and the first carried light",
  criterion 4 "as the other carried light", criterion 5 "the kit and the carried light". One word for one thing
  everywhere.
- Keep the criteria as written: the owner's words stay, and the slice's evidence maps them to the code's.

### Defaults the owner tunes in play

| Value | Default | Source |
|---|---|---|
| New world's time of day | 19:00, in the dusk | Full night 11 min 15 s after a demo server starts, at 8× |
| Phases | dawn 05:00–07:00, day to 18:00, dusk to 20:30, night | skelly's day cycle, simplified |
| Moon's sky level | 4 of 15 | Enough to read roofs and the skyline |
| Night sky colour | `#0a0d12` | skelly's night |
| Moonlight colour | `#bed5ff`: skelly's `#7d8ca8` normalised to full value by the rule of Part 1 | skelly's night light |
| Day light colour | `#ffffff` | Today's picture by day |
| Glowstick | point light, level 8 (about 3.5 m), `#62ff81` | skelly's glowstick |
| Flashlight | cone light, level 15, half angle 30°, range 20 m, `#fff1d8` | skelly's flashlight |
| Spawn kit | glowstick wielded; the flashlight in slot 2 once it lands | |
| Kit slots | 4 | |

## Records

Where the design meets the records:

- **`view.json`'s local `sky.level` against D-DN5S2O3ILYK6OQWP.** A client can set its sky level below the sim's and
  draw darker than the sim judges; the code is wrong, and Part 1 moves the level to shared content.
- **The slice's criteria say "held item" and "held light"** (STATE.md), against D-WBK5FRXWG7ZVCJJW; call
  `criteria-wording`. STATE.md's criteria are not edited before the owner answers.
- **D-ZS43UVPNS5JBWJAV's "one flashlight casts shadows"** is amended by any answer to `cone-shadows`.
- **`ActorLightContent`'s doc**, "actors are lit by the sun and sky, not by the terrain's light levels", becomes
  false: actors are lit by the sim's light; task 3 rewrites it.
- **D-DN5S2O3ILYK6OQWP's "never darker than the sim"** does not say over which state. This design reads it as over
  the state the client holds, each drawn piece over the state it was made from, as terrain has met it since the
  replica (Part 3); the harvest states it in the light decision's successor.
- **D-CBCY4M2MH23FPM7A's frame and GPU shares** are the reference machine's, confirmed by the owner (2026-12-10); task 7 judges
  against them.

## Review

pi's design review (2026-12-10, verdict "revise first") and how this revision answers it:

- M1 (the input lead is no bound on clock lag): the input-lead window is gone; the clock is the newest tick heard on
  the welcome, a `Tick` or an actors frame, with selective loss, staleness and its lack of a transport bound stated
  (Part 1; after pi's verify, which found `Tick`s travel apart from the rest).
- M2 (moving grids lack publication and invalidation): Part 3's jobs and publication, Storage and API's buffers;
  after the verify (V3), the GPU check judges settled frames only, by an oracle it computes afresh (Part 5).
- V1, V2 (the verify's): the beam's pose and box, their coherence, and the cone job's frozen inputs (Part 4).
- M3 (draw capacity is not light capacity): a light slot per actor told of, apart from `Remotes`; light interest is
  actor interest (Part 3).
- M4 (actors deferred): actor lights in the tracer, judged by both checks (Parts 3, 5).
- M5 (the cone overflow): no unshadowed beam in any answer; coarse terrain covered; `cone-shadows` restated.
- M6 (full value after interpolation; the moonlight default): normalisation (Part 1), `#bed5ff`, the check on the
  lit colour (Part 5).
- M7 (reporting): an empty slot is an empty hand; Reporting lists the failures added with both layers and tests.
- M8 (gates): Calls for the owner and PLAN.md's steps; the reference budget left open.
- S1 to S4, N1 to N3: Storage and API; Tests; Part 1's clock wording and the closed form; PLAN.md's perf lines and
  the night run in `bundle-run.sh`; `refused_seq` is no longer used (an empty hand is not refused); the input stream
  is reliable (PLAN.md); the demo's wait (The tracer).
