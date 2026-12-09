# Design

Slice 10 of shared-world (U-BGHIMD6A7ESFRYR4): night, then the first light a player carries. Written on main at
7550d478 (2026-12-10). The words follow D-WBK5FRXWG7ZVCJJW; see Terms.

## Problem

The game rests on darkness (D-DN5S2O3ILYK6OQWP: night is black without light and moonlit blue under open sky), and
nothing in mork has a time of day. The criteria ask for five things that do not exist:

1. Server time drives day and night from content values (D-ACRGUUGY43XFEXGW), reaches every client, and the sky's
   light follows it.
2. Night is black where no light reaches and moonlit blue under open sky; the sim's light model and the picture
   agree, and the picture is never darker than the sim.
3. A spawn kit, from content, holds a glowstick: the first item a character has in hand and the first light that
   moves, seen by every client.
4. The shadow-casting flashlight (D-ZS43UVPNS5JBWJAV) as the other light a player carries.
5. Night shots with and without the glowstick pass the never-darker check; scenario tests prove the server's time,
   the kit and the carried light; the frame budget is measured on the reference machine for the night scene.

And a sixth, the tracer first (CLAUDE.local.md's Drive): a narrow increment of full quality merges and goes to the
owner's play before the slice deepens.

### What already exists

| Piece | Where | State |
|---|---|---|
| The sim's tick, numbered by wall-clock periods since the sim began, missed periods numbered too | `server/src/sim.rs#Clock` | Game time can be a function of the tick alone. Nothing reads it as time of day. |
| The tick on the wire | `protocol::Message::Welcome { tick_hz, tick }`, `ActorsHeader::tick`, `Message::Tick` | Every client knows the server's tick rate and hears its ticks. |
| The light model: sky and block light, 0..=15 a channel, falling one per open voxel | `core/src/world/light.rs#LightVolume` | Lights one chunk's neighbourhood in a mesh job; light is never stored or sent (D-X64KZJS6PXJEYSZI). |
| Perception's arithmetic | `core/src/world/light.rs#perceived` | Already takes a sky level: sky scaled by it, rounded down, the brighter channel. Nothing calls it with anything but full sky. |
| The sky's level and colour | `content/local/view.libsonnet` `sky.level`, `sky.colour` (`ViewContent`, local) | A constant, and local: each client may set its own sky level, so a client can draw darker than the sim (see Records). |
| The picture's light curve | `client/src/terrain.c#TERRAIN_FS`, `view.json` `light` | `max(falloff^(15 - level), floor)`: level 0 draws at `floor` (4 %), a grey, not black. |
| The never-darker check | `core/src/world/mesh.rs#every_face_is_drawn_once_and_no_darker_than_the_sim_in_front_of_it` | A CPU test of mesh corners against the sim; the GPU check is backlog (B-3KNEWSGNVUHM32VD), the spike's at 06f11ca. |
| Actors' light | `client/src/actors_render.c`, `view.json` `actor_light` | Lit by a fixed sun and sky, not by the light levels; drawn the same by day, by night and in a cave. |
| The kit | `server/src/characters.rs#Kit` | An empty struct in each character, waiting for this slice. |
| Items | none | No content type, no number on the wire. D-KXNRJ3JUHPPXMNEZ already names items among what peers number. |
| The actor on the wire | `protocol::ActorWire { id, incarnation, kind, state }` | No field for what an actor has in hand. |
| A flashlight | the spike only (06f11ca: `sim.rs#Cone`, a shadow pass, the GPU check) | D-ZS43UVPNS5JBWJAV budgets its shadow pass (1.1 ms on rob1); nothing in mork. |
| Frame runs | `scripts/frames.sh#frames_run`, `frames_watched` | A run with a second, headless player the windowed client draws: what a night run with a carried glowstick needs. |

What is missing, per criterion:

1. A content clock (the game-time factor, the day's phases), a game-time function of the tick that both ends
   compute alike, the game time at the sim's start sent in the welcome, and a sky the picture draws from it.
2. The sky level from the clock in `perceived` and in the shader; level 0 drawn black; the sky's colours moved where
   the sim's level is (shared content); moonlit phases in content.
3. Items in content, a kit table on the server, the spawn kit, the item in hand on the wire, carried lights in the
   core's light model, and the picture drawing them.
4. A cone light in the model and the picture, a shadow pass, and choosing what is in hand.
5. The GPU check back, night shots, a night frame run.

## Terms

D-WBK5FRXWG7ZVCJJW gives "held" to the chunks alone (the held volume, held chunks), so the criteria's "held item"
and "held light" take plain words of their own here and in code:

- **kit**: what a character has, slot by slot (`Kit`, already named).
- **in hand**: the kit slot a character's actor has in hand, and the item in it (`in_hand`).
- **carried light**: a light whose source moves with the actor that has its item in hand (`CarriedLight`).
- **point light** and **cone light**: the two shapes a carried light takes, in the engine's words, not deadvox's
  (D-3POLEMZNRYHNLS6C); "glowstick" and "flashlight" are content names.
- **game time**, **time of day**, **day cycle**: D-ACRGUUGY43XFEXGW's game time; the day cycle is the content that
  says what the sky is at each time of day, named as skelly's `skelly.day-cycle` (D-BAKQADQCDHI5VPAG).
- **sky level**: as today (`perceived`'s `sky_level`), now a function of the time of day.

A no in this slice uses the verbs of D-WBK5FRXWG7ZVCJJW: an input asking for an empty kit slot is refused
(malformed input, `Input`'s `refused_seq`); a full kit table rejects.

## Shape

Everything that decides how lit a point is lives in the core and runs alike on server and client; the server owns
only the inputs (its tick, its game time at start, each actor's kit and hand), and clients derive the rest. Light
stays derived and never travels (D-X64KZJS6PXJEYSZI): what travels is the game time at the sim's start, once, and
the item each actor has in hand, as actor state.

```
content (shared)          server                       wire                    client core                 C client
time.json ─────────┐      Clock tick ──────────────┐   Welcome                 day::sky(tick) ──────────┐  terrain, actors,
items.json ──┐     │      game time at start ──────┼─► + game_time_at_start ─► MorkView.sky ────────────┼─► fog, backdrop
             │     └────► (both ends: day::sky)    │                                                    │
             └──► kit table, spawn kit, in hand ───┴─► ActorWire.in_hand ────► actor rows ─► carried     │
                                                                               lights: flood on workers │
                                                                               into grids ──────────────┴─► shaders sample
```

### Part 1. Time of day: the server's tick, one integer function, the sky

**Content.** A new shared file, `time.json` (`core/src/content/time.rs#TimeContent`, `Identified`, tunable, not
structural: nothing stored depends on it; the save keeps the game time itself, in game milliseconds, which no content
change misreads):

- `game_time_factor`: D-ACRGUUGY43XFEXGW's GameTimeFactor, a whole number of game seconds per wall second (call
  `day-length`). A value of the game, so it comes from the game's own composition (`mork.deadvox`), as `actors.json`'s
  `player` does.
- `day`: from a new content pack `mork.day-cycle` (named after `skelly.day-cycle`, D-BAKQADQCDHI5VPAG):
  - `start_hour`: the time of day a new world begins at.
  - `phases`: a keyed map (D-KXNRJ3JUHPPXMNEZ), `<content pack>:<name>` to `{ at_hour, sky_level, sky_colour,
    light_colour }`. Between two phases, in the order of `at_hour` around the day, every value goes linearly.
    `sky_level` is 0..=`MAX_LIGHT`, the moon's level at night; `sky_colour` is the backdrop and what fog fades to;
    `light_colour` is the hue of sky light on faces and actors, a full-value colour (its brightest channel 255,
    checked at load), so that it changes hue and never the level the check compares (Part 5).

`view.json` loses `sky.colour` and `sky.level`: the sky's level is the sim's (perception reads it), so it cannot be
one client's setting. The sun's direction, which only shades actors, stays local and moves into `actor_light`.

**The function.** A new `core/src/world/day.rs` holds the day's arithmetic, in integers only, so a client and a
server of different builds and platforms compute the same level at the same tick (the integer rule D-276Z5EFVMZJ73CIW
sets for worldgen, for the same reason: two peers compute it apart and must agree):

- `game_ms(tick) = at_start_ms + tick × game_time_factor × 1000 / tick_hz`, in `u128` before the division, from tick
  0. Taking every tick from 0, not from the welcome's, keeps integer division from splitting differently on the two
  ends.
- `sky(game_ms) -> Sky`: the phase pair around the time of day, the level as a fixed-point interpolation in
  thousandths, the colours likewise. `Sky::sim_level()` is the thousandths rounded down: what `perceived` takes. The
  picture's level is the thousandths unrounded, never below it.

**The server.** The sim's game time at tick 0 is `start_hour`, until slice 11b saves and restores it (it then comes
from the save; D-ACRGUUGY43XFEXGW's "a stopped server does not advance" holds by construction, since game time is
only ever a function of ticks run). `Message::Welcome` gains `game_time_at_start_ms`. The sim does not use the sky
this slice: perception is slice 12's, and calls `day::sky(clock tick)` then.

**The client's core.** `MorkView` gains `sky: MorkSky { game_ms, level, sky_colour[3], light_colour[3] }`, computed
each pump from the last server tick heard. A client hears the server late, so at dawn a picture of the tick it heard
is darker than the server's sky now. The picture's level is the brightest the sky is over the ticks from the last
heard to `input_lead_ticks` past it, the lead the server allows an input (Welcome), so it is never below the
server's while the client lags it by less than the lead; the colours are those of the tick heard. Before a welcome,
`sky` is the day's start, so a loading screen draws what the world will look like.

**The C client.** The terrain's and actors' uniforms, the fog colour and the backdrop's clear colour come from
`view->sky` each frame, not from settings at init (`terrain.c#light_of`, `actors_render.c`, `world_target.c`,
`window_main.c`). Sky light on a face is drawn in `light_colour`; actors' sun and sky shares are scaled by the
picture's level over `MAX_LIGHT` and drawn in `light_colour`.

**Black.** The curve draws level 0 black: `brightness = level > 0 ? max(falloff^(15 - level), floor) : 0`. A
voxel no light reaches is black, day or night, as D-DN5S2O3ILYK6OQWP says (call `unlit-black`: it darkens unlit
caves by day too, a look the owner has played). Level 0 has no light by definition, so the 0 is a limit of the
mechanism, not a value.

### Part 2. The kit and the item in hand

**Content.** A new shared file, `items.json` (`core/src/content/items.rs#ItemsContent`):

- `kinds`: a keyed map, `<content pack>:<name>` to `{ light: null | { shape, level, colour, cone } }`. `shape` is
  `point` or `cone`; `level` is 1..=`MAX_LIGHT`; `colour` full-value as above; `cone` (`half_angle_degrees`,
  `range_m`) only for a cone. Items are numbered by their rank among the names (D-KXNRJ3JUHPPXMNEZ), from 1, 0
  being an empty slot, up to a bound of the mechanism (`MORK_MAX_ITEM_KINDS`, 255, a byte on the wire).
- `kit_slots`: how many slots a kit has, bounded by the mechanism (`MAX_KIT_SLOTS`).
- `spawn_kit`: the item names a new character's kit starts with, in slot order, the first in hand. An ordered list of
  names that is one value of the file, which D-KXNRJ3JUHPPXMNEZ allows; checked at load against `kinds` and
  `kit_slots`.

The names and `kit_slots` are structural (a saved kit is item numbers in slots); every light value is tunable.
The glowstick enters a new content pack `mork.chemical-lights` (as `skelly.chemical-lights` holds skelly's), and the
flashlight `mork.light-sources`; the spawn kit is the game's choice, in `mork.deadvox`'s composition.

A light is a value of its item, not a mechanism: a mod adds a road flare as one entry, no code (PILLARS.md, content
holds the values). The engine knows a point light and a cone light, which a second game uses as they are
(D-3POLEMZNRYHNLS6C: a lantern, a miner's lamp).

**The server.** `Kit` stops being empty: a character's kit is a row of a kit table in the server's block, sized
`characters × kit_slots` from content at start and frozen (D-PSG42SGCEEZ762OS, D-NQZOY45L24TQMRQ7), indexed by the
character's id, so `Character` stays plain data of fixed size and a saved character is its row (slice 11b). A
character made new is given the spawn kit, its first slot in hand; a character taken up again keeps its kit and its
hand (the milestone's 11a: "its kit does once slice 10 gives it items"). The actor table gains `in_hand: u8`, the
item number of the slot in hand or 0, set when the character's actor enters the world and when the hand changes
(Part 4); actors that are not players hold 0 until a kind is given a kit.

**The wire.** `ActorWire` gains `in_hand: u8`. The actor's pitch is already in its state, which a cone needs.

**The client's core.** Each actor row carries its `in_hand`, its own player's too, from the server's actors frame,
not predicted (prediction is slices 8 and 9).

### Part 3. Carried lights: the light model, extended to lights that move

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
(`LightVolume`'s chunk neighbourhood and a carried light's grid), so there is one implementation of the rule.

**The grid.** A point light of level `L` reaches `L - 1` voxels, so its levels fit a cube of side `2 × (MAX_LIGHT -
1) + 1` (29) around its source: `CARRIED_GRID_SIDE`, a bound of the mechanism (24,389 bytes). The core fills a grid
per carried light as a worker job, from the chunks the replica holds, treating a chunk it does not hold as the
column tops make it, as `LightVolume::begin` does. A grid is filled again when its carrier's eye voxel or a chunk
under it changes version, never every frame.

**Static capacity.** The client's session block holds one grid per actor row the client may draw (`remote_actors`
and its own), sized at the session's freeze (D-VJ4AJBXXRDPTBKNA); a light is never left out for want of a grid,
because a light left out draws darker than the sim. The worker's flood scratch sits where `LightVolume`'s does
today (B-YPZKNWQ6F4WOIWVI moves both). The GPU mirrors the grids one to one in a storage buffer, copying only the
grids that changed, as the mesh pages are mirrored (D-F63WDL4UOI764WSK).

**The C API.** `mork_core_carried_lights(core, out MorkCarriedLights *)`, a view borrowed until the next pump
(D-WAITJHUJJGGWCIPM): the count; per light its shape, colour, level, the grid's corner relative to the camera's chunk
(as the terrain's pages are camera-relative, D-ZS43UVPNS5JBWJAV), and, for a cone (Part 4), its origin and
direction; the grids' bytes and which changed. `mork_core_carried_lights_taken` marks the changes taken, as
`mork_core_terrain_taken` does. The C client only uploads and draws.

**The picture.** The terrain's fragment stage takes, for each carried light whose grid box meets the view, the level
of the voxel in front of the face and the blend of the levels around the point, and uses the brighter: smooth, and
never below the sim's level in front of the face. Each source, sky, block and every carried light, is drawn at its
own level in its own colour, and the picture takes the brightest channel by channel: with white light it is
today's picture, and it is never darker than the sim's brightest source drawn alone. Actors sample the same grids
at their fragments' voxels, so a player carrying a glowstick is lit by it on every client.

**The server.** The server needs no grid this slice. Perception (slice 12) asks the same core function for the
point it judges, over the chunks of the sim's reach, which cover a light's 7 m around every player.

### Part 4. The flashlight: a cone light, a shadow pass, and choosing the hand

**Choosing the hand.** `Message::Input` gains `hand: u8`, the kit slot the player wants in hand, applied at the
tick boundary like the rest of the input (D-NQZOY45L24TQMRQ7); a slot outside the kit or an empty one is refused.
The client's controls (`client.json`) bind a key to each slot; the client manual names them.

**The model.** A cone light is the spike's (06f11ca, `sim.rs#Cone`), in the core: from the carrier's eye along its
look (yaw and pitch, already on the wire), a point within the cone's half angle and range is lit at a level that falls
linearly from the item's to 0 at the range, if the straight line from the eye to it crosses no opaque voxel (a voxel
walk in the eye's chunk frame, D-NSOU4ADVCOQXUYOB). It answers for a point, not a voxel, as perception asks.

**The picture.** The shader draws the cone from the same values, with a soft edge outside the sim's cone, never
inside it, and shadows from a shadow map rendered from the light, biased toward lit, so a point the sim calls lit is
drawn lit; the GPU check (Part 5) proves it per pixel, as the spike's did. D-ZS43UVPNS5JBWJAV allows one
shadow-casting flashlight; with two players the other's beam, unshadowed, would light the near side of a wall it
points through and tell where they stand (call `cone-shadows`). The shadow pass draws only the pages within the
cone's range and frustum, so it costs a fraction of the 1.1 ms the spike paid for the whole view.

### Part 5. The never-darker check on the GPU, and the night's measures

**The check** returns (B-3KNEWSGNVUHM32VD, pulled by criterion 5): in a check run, the world pass also writes each
pixel's drawn level and its camera-relative point to a second target; the client reads both back and hands them to
the core (`mork_core_check_light`), which judges each point against `perceived` over the replica, lighting each
chunk's neighbourhood once per check, and returns the counts, the worst shortfall and its voxel. The comparison is
Rust's (D-WAITJHUJJGGWCIPM: the C client does the readback, the core the rule). Points within a hundredth of a voxel
of an edge are skipped and counted, as the spike's were; a tolerance of float noise, a named constant. The check is
on light levels; colour is hue at full value (Parts 1, 2), so a blue night is not darker than its level.

What it covers: every terrain pixel, in every shot the shot suite takes in a check run, by day and by night. Actors
are lit by their own shares, not by levels (`ActorLightContent`), so they are not judged by it; holding them to it
is backlog (Risks).

**Shots and frames.** The shot suite gains night viewpoints: open sky under the moon, a cave, and a watched player
carrying a glowstick (`frames_watched`), then the flashlight. A night frame run (`scripts/night.sh`, on
`frames_run` with a night content set) measures the frame on the reference machine: the glowstick on the watched
player, the own flashlight with its shadow pass, the night sky.

### Where each value and mechanism lives

| What | Where | Why there |
|---|---|---|
| GameTimeFactor | `time.json`, `mork.deadvox`'s composition | A value of the game (D-ACRGUUGY43XFEXGW); shared because both ends compute the sky from it |
| Day phases, sky level, sky and light colours, the start | `time.json`, `mork.day-cycle` | The sim's level and the look of one sky, in one entry, shared as a block's colour is (D-4LRBHAGACUTIZZP6) |
| Items, their lights, kit slots, spawn kit | `items.json`, `mork.chemical-lights`, `mork.light-sources`, `mork.deadvox` | Game rules and values in content; a new light is an entry |
| Key per kit slot | `client.json` controls | How one player plays is their client's |
| Curve, fog distances, actor shares, sun direction | `view.json` (local) | How one client shows the world, as today |
| Shadow map size, shadowed cones | `client.json` (call `cone-shadows`) | A cost the client pays, measured on the reference machine |
| Game time and sky arithmetic | `core/src/world/day.rs` | Both ends, integers, one function |
| Point flood, cone, `perceived` | `core/src/world/light.rs` | The one sim light model (D-DN5S2O3ILYK6OQWP) |
| Grids, the lights view | the core (replica, workers), capi | Every rule in the core (D-WAITJHUJJGGWCIPM) |
| Tick, game time at start, kit table, hand | `server/src/sim.rs`, `characters.rs`, `actors.rs` | The authority owns the inputs (D-B55FU43Y54ZJ5EEM) |
| Upload, shaders, shadow pass, readback | `client/src/terrain.c`, `actors_render.c` | Only what needs a GPU |

The cornerstones: game time is a function of ticks only, never of the wall clock, on either end
(D-276Z5EFVMZJ73CIW, D-B55FU43Y54ZJ5EEM); every table is sized from declared capacities and frozen
(D-PSG42SGCEEZ762OS); the engine's names are game-neutral and deadvox's are content (D-3POLEMZNRYHNLS6C); the
server sends data, never code (D-KLDRXVXUNT5YLWRL); the C client stays on its side of the API
(D-EXHBTKQYWWCHTYMC).

## The tracer

The narrowest increment that runs end to end and can be played: **night falls on the server's clock, and a player
spawns with a glowstick that lights the dark around them on every client.** Parts 1, 2 and 3, whole:

- time from content, the server's tick and game time at start, the welcome's field, the core's integer sky, the
  picture's sky with the lead, black for level 0, colours from the day cycle; `view.json` loses its sky;
- `items.json` with the glowstick, the kit table, the spawn kit, `ActorWire::in_hand`, kits kept across a reconnect;
- point lights in the core's model, grids on workers in the session block, the lights view, terrain and actors
  sampling them;
- tests: the core's day and flood tests, the CPU never-darker test extended to grids and the sky level, the
  scenario tests of time, kit and carried light (Tests), the allocation tests, shots by night with and without a
  glowstick.

For the owner's play, the base set starts its world at dusk (`start_hour`), so night falls within minutes of a
demo server's start.

What the tracer leaves for later, and why that narrows rather than cuts:

- **The flashlight and choosing the hand** (Part 4). With one item there is nothing to choose; the glowstick is in
  hand from spawn, which is the kit's rule, not a stand-in. Nothing built now is replaced: the input field, the cone
  and the shadow pass are added beside it.
- **The GPU never-darker check** (Part 5). Main holds the picture to the sim through the CPU test today
  (D-DN5S2O3ILYK6OQWP's consequence), and the tracer extends that test to every new source; the GPU check is the
  same standing promise made stronger, and the flashlight, whose per-pixel shadows the CPU test cannot see, is
  built against it.
- **The night frame budget** on the reference machine. The tracer's perf lines measure its own costs (grid jobs,
  the shader's light loop) on the frame run that exists; the night scene's judgement waits for the flashlight's
  pass, which dominates it.
- **What a carried item looks like.** The light is drawn; the stick in the hand is not, as no asset pack holds one
  yet. A missing model draws nothing wrong; it is backlog for the item models.

Nothing in the tracer is a placeholder to be replaced: each part is the final mechanism at the scope of one item.

## Tests

Core (unit):
- `day`: game time from tick 0 equals the sum of the ticks' steps for any welcome tick; a factor and tick rate that
  do not divide; the phases' interpolation in thousandths around midnight; the picture's level never below the sim's
  at any tick of the lead window, at dawn and at dusk; the sim's level is the same on every build (integers only, a
  golden table of tick to level).
- `light`: a point light's grid equals `LightVolume`'s flood of a block of the same level at the same voxel, by a
  reference search as `the_flood_is_the_light_of_the_nearest_sources` does; a grid around a wall does not pass it;
  `perceived` with the sky at night and a carried light.
- The CPU never-darker test: for faces in front of which a carried light reaches, the level the picture's rule
  (front voxel or blend, whichever brighter) gives is never below the sim's; and the sky's picture level against
  the sim's at the tick.
- Content: `time.json` and `items.json` load and refuse (phases out of range or not full-value, a spawn kit naming
  no item or past `kit_slots`, a level past `MAX_LIGHT`); item names and `kit_slots` move the structural identity,
  light values only the full digest.
- The cone (Part 4): lit inside, dark outside the angle, past the range and behind a voxel, in the eye's chunk frame
  far from the origin.

Server (scenario, `server/tests/scenarios/night.rs`):
- `the_clients_sky_is_the_servers_at_every_tick`: two clients joining at different ticks compute the server's game
  time and sim level at every tick both hear.
- `night_falls_on_the_servers_clock`: a set with a short day; the sky level reaches the moon's level and comes back.
- `a_new_character_spawns_with_the_kit_and_its_first_slot_in_hand`, and `a_character_taken_up_again_keeps_its_kit_and_hand`
  (a reconnect).
- `every_client_sees_the_glowstick_in_hand`: a second client's actor rows show the first player's `in_hand`, and
  its lights view a point light at that player's eye, its grid lit around them.
- `a_hand_of_an_empty_slot_is_refused` and `the_flashlight_in_hand_is_seen_by_every_client` (Part 4).
- `server/tests/allocation.rs`: the kit table counted in the block's footprint; no allocation across steady ticks
  with kits and a hand change. The client's session footprint counts the grids; no heap across steady pumps with
  carried lights moving.

C client: the C API test drives a session with a carried light and reads the view; the shots of Part 5, each under
the GPU check once it lands.

## Alternatives considered

- **The server sends the time of day** (a field in every `Tick` or actors frame). Bandwidth for a value both ends
  can compute, and a second source of truth beside the tick; the game time at start, sent once, keeps the tick the
  only clock.
- **Float arithmetic for the day.** Clients and servers of different builds and platforms must agree on the sim's
  level, or one draws darker than the other judges; integers make that a property of the code.
- **Relighting the chunks under a moving light.** A step of the carrier would remesh up to eight chunks and upload
  their pages, a frame or more behind it; a grid per light keeps the meshes static and costs 24 KiB.
- **An unoccluded point light in the shader.** Never darker than the flood (a straight line is never longer than a
  path), but it lights through walls, which shows players behind them: brighter than the sim by far more than the
  edge brightening D-DN5S2O3ILYK6OQWP tolerates.
- **Cones from grids too** (no shadow pass): one mechanism and exact agreement, but voxel-stepped beams; the spike
  showed per-pixel shadows can be held to the sim per pixel, and the criterion names the shadow-casting flashlight.
- **The kit as a fixed array in `Character`**, sized by the mechanism's bound: headroom in a frozen table is waste or
  a second limit (D-VJ4AJBXXRDPTBKNA); a table sized from `kit_slots` is exact.
- **The spawn kit in `server.json`**: a server-only value, but the kit is the game's rule, which mods change through
  content packs; `actors.json`'s `player` is the precedent.

## Risks & open questions

- **The light loop's GPU cost.** Each fragment tests every carried light whose box meets the view. Two players cost
  little; the bound is the actor rows. Measured in task 3 on the reference machine; if it shows, lights are binned
  by screen tile in the core.
- **Grid latency.** A grid is a worker job, so the light follows its carrier a pump late. The never-darker check
  judges the picture against the state it draws, so it holds; whether it reads as lag is the owner's eye in play.
- **The shadow map against the sim's voxel walk.** The spike held them per pixel with an edge skip and an outward
  soft edge; mork's terrain draws runs and coarse far meshes the spike did not. The beam's 20 m stays within the
  near part of the view distance, which is meshed voxel by voxel; the GPU check is built first so the flashlight is
  built against it.
- **Actors are not held to the sim.** Their shares light them by day in a cave and their back faces below the sim's
  level; the slice makes them follow the sky and the carried lights, which fixes the night's worst case, and records
  the rest as backlog ("hold actors' light to the sim's").
- **Fog in caves** (B-VRP67MFGP7V6DLPL) stays: by night the fog is the night sky's colour and reads dark; by day far
  cave walls still glow.
- **Brightness and gamma** (B-JY4HKYVLDYMUESVT) is untouched and matters more once night is black.
- **A client of another build** computes the sky with its own `day.rs`. The handshake does not compare builds
  (D-SD7M4DRPYS7VCG7N); the golden table makes a change to the arithmetic a visible test change.

## Decided in the design

- The sky's level and colours are shared content in `time.json`; `view.json` keeps how one client shows the world.
- Game time travels as the game time at the sim's start, once, in the welcome; the rest is derived from the tick.
- The day's arithmetic is integer; the picture's sky is the brightest over the input lead.
- Level 0 is black (subject to `unlit-black`).
- A point light floods from its carrier's eye voxel by block light's rule, through one generic flood; a grid per
  actor row in the session block; filled on workers on change.
- Colours are full-value hues; the check is on levels; sources combine channel by channel at their brightest.
- The kit is a table in the server's block, `characters × kit_slots`; the spawn kit's first slot is in hand.
- "In hand", "carried light", "point light", "cone light" in code and docs, never "held" (D-WBK5FRXWG7ZVCJJW).

Harvest candidates at close: a decision for the day's clock and its transport; one for carried lights (the model,
the grid, the combination by channel); one for the kit; the amendment of D-ZS43UVPNS5JBWJAV if `cone-shadows` is
answered for it.

## Calls for the owner

Taste values are content: each has a default here and the owner tunes it in play. The calls below are the ones a
default would decide for the owner.

**day-length: How fast does game time run?** Game time runs at a fixed multiple of real time (D-ACRGUUGY43XFEXGW),
and every timed thing in the game (reading, crafting, how long a glowstick burns later) is written in game time. The
multiple also sets how long a day and a night last.

- **8× (recommended): a game day lasts 3 real hours,** about an hour and a half of night. It is what skelly's day
  cycle runs at (`clockRatio: 8`), so the owner's earlier tuning carries over, and night is a long stretch to survive,
  not a flicker. The base set starts a new world at dusk so play meets night soon.
- 72×: a game day lasts 20 real minutes (Minecraft's), 7 of them night. Night comes often; long actions become
  very long in game time (30 real seconds of reading is 36 game minutes).
- 24×: an hour a day. Between the two.

**cone-shadows: Do other players' flashlights cast shadows?** The design allows one flashlight to cast shadows
(D-ZS43UVPNS5JBWJAV): a shadow costs drawing the world again from the light. Without shadows, another player's beam
lights whatever it points at, behind walls too, so a lit patch on your side of a wall tells you someone is there.

- **Every visible flashlight casts shadows (recommended),** each through its own pass limited to its beam's reach,
  up to a number the client sets after measuring on the reference machine; past that number a beam is drawn without
  shadows. With two players that is two passes, each far cheaper than a whole-world pass. Amends
  D-ZS43UVPNS5JBWJAV.
- Only the player's own flashlight casts shadows, as decided. Others' beams shine through walls.
- No shadow pass: every beam lit voxel by voxel by the core, as the glowstick is. Exact and cheap, but shadows are
  half-metre steps.

**unlit-black: Is a place no light reaches black by day too?** Today a cave by day draws at a dim grey floor. The
light decision says "black without light". The design makes level 0 black everywhere.

- **Black, day and night (recommended):** one rule; caves become pitch black without a light, which the glowstick
  then answers.
- Black only at night: the grey floor stays by day. A second rule, and a cave's look would change with the clock
  outside it.

### Defaults the owner tunes in play

| Value | Default | Source |
|---|---|---|
| New world's time of day | 18:00, dusk | So a demo meets night soon |
| Phases | dawn 05:00–07:00, day to 18:00, dusk to 20:30, night | skelly's day cycle, simplified |
| Moon's sky level | 4 of 15 | Enough to read roofs and the skyline |
| Night sky colour | `#0a0d12` | skelly's night |
| Moonlight colour | `#7d8ca8` lifted to full value, `#b8cef8` | skelly's night light |
| Glowstick | point light, level 8 (about 3.5 m), `#62ff81` | skelly's glowstick |
| Flashlight | cone light, level 15, half angle 30°, range 20 m, `#fff1d8` | skelly's flashlight |
| Spawn kit | glowstick in hand; the flashlight in slot 2 once it lands | |
| Kit slots | 4 | |

## Records

Where the design meets the records:

- **`view.json`'s local `sky.level` against D-DN5S2O3ILYK6OQWP.** A client can set its sky level below the sim's and
  draw darker than the sim judges; the code is wrong, and Part 1 moves the level to shared content.
- **The slice's criteria say "held item" and "held light"** (STATE.md), against D-WBK5FRXWG7ZVCJJW, which gives
  "held" to the chunks. The design writes "in hand" and "carried light"; the criteria's words are the lead's to
  restate.
- **D-ZS43UVPNS5JBWJAV's "one flashlight casts shadows"** is amended only if `cone-shadows` is answered for every
  visible flashlight.
- **`ActorLightContent`'s doc**, "actors are lit by the sun and sky, not by the terrain's light levels", becomes
  false for carried lights and the sky's level; task 3 rewrites it.
