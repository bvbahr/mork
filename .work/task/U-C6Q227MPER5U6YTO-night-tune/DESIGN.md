# Design

task/night-tune (U-C6Q227MPER5U6YTO), slice/night's tune of the night look after the owner's play of main at
d75e88cb: "the pitch blackness is a bit too janky with a light source eg glow stick". Written on the branch from
main at 11bc1eda (2026-12-10). The options were shot on the build host in software (llvmpipe), so the shots judge
the look, not the cost.

## Why it reads janky

The picture's light curve (`client/src/sky.h#SKY_GLSL`'s `brightness`, values in `view.json`'s `light`) draws a
level `falloff^(15 - level)` bright, no lit level below `floor`, and level 0 black. With the shipped values
(falloff 0.8, floor 0.04) on an sRGB screen (encoded = brightness^(1/2.2)):

| level | 8 (the glowstick's eye) | 7 | 4 | 2 | 1 | 0 |
|---|---|---|---|---|---|---|
| encoded, today | 0.49 | 0.44 | 0.33 | 0.27 | 0.24 | 0 |
| encoded, even curve (option B) | 0.53 | 0.47 | 0.27 | 0.13 | 0.07 | 0 |

- **The last step is the cliff.** Across the glowstick's seven lit voxels the picture falls only from 0.49 to
  0.24, about 0.035 a voxel, then drops 0.24 to black in one step: about seven times the average step (the inner
  steps run from 0.026 to 0.048, so five to nine times each). The pool
  reads as flat blocks of one tone cut out of black, which is the owner's shot. The floor (0.04 linear) adds to it:
  any level above 0, an interpolated 0.01 too, draws at least the floor, so the cut lands where a level reaches
  exactly 0.
- **Plateaus on the carried light.** A fine face takes the brighter of the voxel in front and the blend of the four
  voxel centres around the point (`client/src/terrain.c#TERRAIN_FS`, `carried_light`), so the half of each square
  toward dimmer voxels is flat at the voxel's level and the light changes in the other half only: a staircase, and
  at the pool's edge a half-voxel strip at the floor, then black. The mesh's sky and block light do not have this:
  their corners are already the brightest of the voxels in front around them (`core/src/world/mesh.rs`, module
  docs), so they blend continuously.
- **Not the cause:** the never-darker rule (D-DN5S2O3ILYK6OQWP) only says the picture may not fall below the curve at
  the sim's level; it is the curve's shape that makes the cliff, and both looks below keep the rule. Nor the face
  shading (`light.faces`), which gives each facing its own tone as by day; nor coarse faces, which are far.

## Options

Each was prototyped as a patch on main at 11bc1eda (`looks/<look>.diff` beside this file, not code of the branch)
and shot in the same places. The shots are on the sheet (Owner's call, below). `looks/shots.diff` adds the shot
tooling, which is kept out of the branch: `scripts/night-tune-shots.sh` and `content/sets/night-tune-cave.jsonnet`.
For each look, apply its patch and the tooling, `mise run build`, then with `MORK_SOFTWARE_RENDER=1` run
`scripts/glow.sh glow` (the carrier on the pad, seen by another player) and `scripts/night-tune-shots.sh` (the
carrier's own eyes on the pad and in the tunnel, then the carrier at the tunnel's end, seen by another player).
glow-cave's own run shoots its viewpoints before the carrier has reached the tunnel's end. How far it has walked by
then depends on the host's load, so its shots cannot be compared from one look to the next. night-tune-cave holds the
camera until the carrier stands still.

### A. smooth: the carried light blended across corners, and a ramp below level 1 (logic only)

- A fine face's carried light takes each corner of its square as the brightest of the four voxels in front around
  that corner, as the mesh does, and blends the four corners; nine reads of the grid a light, not four. Every corner
  holds the voxel in front, so the face is never below it.
- `brightness` ramps linearly from 0 at level 0 to its value at level 1, so an interpolated level between an unlit and
  a lit voxel fades instead of drawing the floor. Levels of 1 and up draw as today: the check, the CPU tests and the
  curve's content are unchanged in meaning.
- Look: the staircase and the strip at the pool's edge go; the pool stays flat (0.49 to 0.24) and its last voxel
  still drops from 0.24, now over half a voxel to a voxel. Less change than the owner asked for.
- Brighter than the sim: each corner is the brightest voxel around it, as the mesh's corners are, so the pool draws
  half a level to a level brighter than the sim mid-square, and up to two at a corner where light falls along both
  of the face's directions (corners at L, L+1, L+1 and L+2 over a voxel in front at L), and fades across one voxel
  the sim calls unlit. The rule allows brighter; unlit places stay
  black but for that one-voxel fade at a pool's edge.
- Cost risk: the carried loop is terrain's main cost under lights (D-U7L7SO3U36QOEKYE, L-QT67UVKE6JXLTGUE). Nine
  reads for four, about +0.5 to 1.5 ms terrain p99 a view-covering grid (estimate): one carrier stays inside; seven
  carriers draw as two merged grids, +1 to 3 ms, probably past the 7 ms terrain budget, which they already sit at,
  and the 14 ms GPU budget with it. The prototype is the shader as it would ship, so it is measured before anything
  else is built.
- The fallback that keeps four reads is a corner grid: the light job publishes, in place of the fine voxel grid
  (side 29), each lattice vertex as the brightest of its eight voxels (side 30), and the shader blends the square's
  four corners. The pooled copies stay. A carried light grows from 28,276 to 30,887 bytes: the session block's 31
  slots of three buffers from 2.63 to 2.87 MB (+244 KB, aligned), the GPU's grids and their staging copy from 1.75
  to 1.92 MB (+162 KB). The actors can blend the same corners, which are never below the voxel they surround, and
  merging still works, since a maximum of corner grids is the corner grid of the maximum; the light job, the actor
  shader, and the merge and never-darker tests change with it.
- The corner grid's spill: a vertex on a face's plane takes the four voxels of the solid layer too, unlike the mesh's
  corners, which take only the voxels in front. Those are 0 in a carried grid but for open voxels past a slab's edge,
  which light from the slab's other side reaches. Under a one-voxel slab the vertex at the rim so takes the light
  from above, and the square beside the rim blends it to the next vertex: up to one voxel past the edge, fading
  (brighter only). A sealed wall never leaks: the vertices on its far side touch only the wall and the layer beyond.

### B. even: a light curve of even steps on screen (curve shape, content values)

- `brightness = (level / 15)^gamma` with the display's gamma: each level one equal step of encoded brightness, 1/15,
  down to black at 0, so there is no floor and no cliff. `falloff` and `floor` give way to one content value (the
  curve's exponent; the prototype fixes it at the gamma).
- Look: the glowstick's pool runs from 0.53 at the carrier to 0.07 at its seventh voxel and on to black by equal
  steps: a lit core fading out. The moon under open sky is a little darker (0.27 for 0.33); caves by day darker at
  low levels. Mid levels, such as torch-lit rooms and dusk, get a little brighter: levels 8 to 13 by up to 0.065
  (level 10: 0.67 for 0.60).
- Cost: none (a power for an exponential).
- Never darker: the rule as tested compares light levels (`light.rs`, the `mesh.rs` tests), so it passes under any
  curve. Its purpose, that you never look hidden while the game counts you lit, is not met at levels 1 and 2, which
  now draw at 0.07 and 0.13 encoded, near black on most screens.
- The curve is not shared: `view.json` is each client's local file (`core/src/content/view.rs`, `LocalFile`), and the
  server never has it. Perception (slice 12) can so not judge by "the curve the player sees"; its threshold of "seen"
  can only be a light level in shared content, chosen against the shipped curve. The night slice moved `sky.level`
  out of `view.json` for the same reason (its DESIGN, Records). Whether the exponent follows is the question of what a
  player may adjust, B-JY4HKYVLDYMUESVT's; this task leaves it local.
- The exponent is a dial between the cliff and the dim end. At 1.5 (`looks/even15-smooth.diff`, shot beside C on the
  sheet), level 1 draws at 0.16 with no floor, a first step two thirds of today's 0.24 cliff, and the glowstick's
  eye at 0.65 against 0.53. The owner's call (`dim-end`).

### C. even + smooth (B and A's corner blend): recommended

- Look: a round, soft pool around the carrier on the pad and up the tunnel's walls, no steps across squares and none
  at the edge, black beyond but for A's one-voxel fade. The carrier, seen by another player, reads as the source of
  a glow. Brighter than the sim as A is: half a level to a level mid-square, up to two at a corner.
- Cost: B's (none) plus A's corner blend. The prototype's shader is measured first; the corner grid comes in only
  if seven carriers miss the terrain or GPU budget, and its slab-edge spill goes to the owner as a shot before it
  merges.
- What to measure on the reference machine (the lead's runs): glow's frame run (one carrier) and the seven-carrier
  crowd run that task/grid-gpu judged, terrain and GPU p99 against main, ten interleaved runs; the light job's time
  if the corner grid lands in the core.

### D. even + smooth + a night floor (not recommended)

- C, and sky light is never drawn below level 1, in the sky's hue: every unlit place is a faint moon blue, so the
  glowstick's pool fades to near black instead of black.
- It goes against the owner's unlit-black call (always) and D-DN5S2O3ILYK6OQWP's "night is black without light", and
  it lifts unlit caves by day too. Under B's curve one level is 0.07 encoded, so in the shots it hardly
  differs from C; a floor that shows would take two or three levels. It is shown only so the owner sees what a floor
  buys. Cost: none.

## The owner's answers (2026-12-10)

The sheet `drive-calls/2026-12-10-night-tune/2026-12-10-night-tune.ask.json` on the mork shelf, checked through pi:

- `look`: **D**. "C looks good, but moonlight is not unlit, so D makes most sense. I mean, think when we add NVGs ->
  then we'll have shadows in the middle of the night. Pitch black is only when there are no ambient light nor light
  sources." Read as: the floor is the sky's light, not a floor everywhere. A place sky light reaches by any path, an
  overhang or a cave's mouth, is dim, not black, so a later night-vision device has shapes and shadows to show
  there; a place no sky light reaches, a sealed cave, stays pitch black without a light. This revises the night
  slice's `unlit-black` ("black, day and night, always") for places sky light reaches, and D-DN5S2O3ILYK6OQWP's
  "night is black without light" (D-XYRAJCMSOPZD7246).
- `dim-end`: **perception-threshold** (D-IKUFEJPLYD5D3JUI).
- `blend-cost`: **measure-prototype**: the nine-read shader measured first; the corner grid only if it misses.
- On the night-floor sheet: `floor` **floor-2**; `blend` **ship-blend**, against the lead's recommendation of the
  corner grid: the shader blend as built although seven carriers put terrain's p99 at its 7 ms budget or just over,
  7.10 in one round (D-POPK6KKQKG2YHS3Z; the corner grid is a backlog line in STATE's
  Harvest, for when a judged scene has many carriers).

## What is built: D, the floor as the sky's

- **The curve** (B): `view.json`'s `light.exponent` replaces `falloff` and `floor` (`core/src/content/view.rs`,
  `capi/src/settings.rs`, `client/src/sky.c#light_curve`); `client/src/sky.h`'s `brightness` draws a level at its
  share of the brightest raised to it. Shipped at 2.2, the display's gamma. The file stays local, each client's own,
  until B-JY4HKYVLDYMUESVT says otherwise.
- **The blend** (A): `client/src/terrain.c`'s `carried_light`, fine faces only, nine reads a light.
- **The floor**: each phase of the day in shared content (`time.json`) gains `sky_floor`, `0..=sky_level`, the
  least level sky light is at wherever any reaches; it goes around the day linearly with the level
  (`core/src/world/day.rs`). The base day's night floor is 2, the owner's pick; by day it is 1, which no sky light
  that reaches a place falls below, so it changes nothing there; a moonless night or a mod sets its own.
  - The sim takes it too (`core/src/world/light.rs#perceived`, `SkyLevels`): a voxel any sky light reaches is
    perceived at the floor at least, one reached by none is not. One model for the picture and perception
    (D-DN5S2O3ILYK6OQWP's why), so the moonlit overhang is perceived at the floor, as the picture draws it;
    whether that level counts as seen is slice 12's threshold (`dim-end`).
  - The picture draws it unrounded (`MorkSky::floor_thousandths`, `SKY_GLSL`'s `sky_lit` for terrain and actors),
    ramping in below sky light 1, so a face blending toward a corner no sky light reaches fades to black instead
    of stepping at the floor. A face's level is never below the sim's: every corner is at least the voxel in
    front, so where that voxel has sky light the blend is at least 1 and the floor is whole.
  - Its value was the owner's to pick: at the 2.2 curve level 1 draws at 0.07 encoded, so a floor
    of 1 shows sheltered-but-reached places barely, and darker than main's old curve floor (0.24) drew them. The
    sheet `drive-calls/2026-12-10-night-floor` set floors of 1, 2 and 3 beside main under an overhang and at a
    cave's mouth (tooling in `looks/floor-shots.diff`), recommending 2: shapes show under the rock at half the
    brightness of open moonlight, so shelter still reads as shadow. The owner chose 2.
  - Not the prototype's D, which floored every place, sealed caves and the inside of the rock's faces included.
- **What holds it** (`core/src/world/mesh.rs`, `light.rs`, `day.rs`, `content/time`): every face no darker than
  the sim under skies with and without a floor; the copies of `sky_lit`, the curve and the blend checked against
  the shaders' text; a face of every voxel continuous where its squares meet and fading to nothing across the voxel
  past a lit one; perception's floor where sky light reaches and black where none does; the floor's mix through
  the day and its bounds in content.

## Measuring

The software renderer's terrain timings in the shot runs swing too far with the host's load to compare looks; they
judge nothing. The blend's cost is the reference machine's: `mise run deploy U-C6Q227MPER5U6YTO frame` (one
carrier, the standing scenario) and `walkers` (seven carriers), each from a clean clone under /scratch, the branch
and its main interleaved (L-OKVYIDJNZLCOUX5O), terrain p99 against 7 ms and GPU p99 against 14 ms. The curve and the
floor cost nothing measurable: a power for an exponential and one `max` a fragment.
