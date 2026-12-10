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
  0.24, about 0.035 a voxel, then drops 0.24 to black in one step: the last step is seven times any other. The pool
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
- Cost risk: the carried loop is terrain's main cost under lights (D-U7L7SO3U36QOEKYE, L-QT67UVKE6JXLTGUE). Nine
  reads for four, about +0.5 to 1.5 ms terrain p99 a view-covering grid (estimate): one carrier stays inside, seven
  carriers (two merged grids) likely pass the 7 ms terrain budget. The way to keep four reads is a corner grid: the
  light job publishes, in place of the voxel grid, each lattice vertex as the brightest of its eight voxels (side
  + 1 a side, about 9 % more bytes a slot), and the shader blends the square's four corners. The actors can blend the
  same corners, which are never below the voxel they surround, and merging still works, since a maximum of corner
  grids is the corner grid of the maximum. The eight voxels include voxels behind the face, which can only brighten:
  near a one-voxel slab, light shows up to half a voxel past the slab's edge.

### B. even: a light curve of even steps on screen (curve shape, content values)

- `brightness = (level / 15)^gamma` with the display's gamma: each level one equal step of encoded brightness, 1/15,
  down to black at 0, so there is no floor and no cliff. `falloff` and `floor` give way to one content value (the
  curve's exponent; the prototype fixes it at the gamma).
- Look: the glowstick's pool runs from 0.53 at the carrier to 0.07 at its seventh voxel and on to black by equal
  steps: a lit core fading out. The moon under open sky is a little darker (0.27 for 0.33); caves by day darker at
  low levels, about the same above 6.
- Cost: none (a power for an exponential).
- Never darker: the check and the CPU tests judge against the same curve, so the rule holds; but level 1 now draws
  at 0.07 encoded, near black on most screens. The sim says such a voxel is lit; when perception lands (slice 12) it
  should judge "seen" from the same curve (a threshold level), or the picture would hide what the game exposes, the
  reason the rule exists. The owner's call.

### C. even + smooth (B and A's corner blend): recommended

- Look: a round, soft pool around the carrier on the pad and up the tunnel's walls, no steps across squares and none
  at the edge, black beyond (unlit-black kept). The carrier, seen by another player, reads as the source of a glow.
- Cost: B's (none) plus A's corner blend. The blend ships in the shader first and is measured; the corner grid
  comes in only if seven carriers miss the terrain budget.
- What to measure on the reference machine (the lead's runs): glow's frame run (one carrier) and the seven-carrier
  crowd run that task/grid-gpu judged, terrain and GPU p99 against main, ten interleaved runs; the light job's time
  if the corner grid lands in the core.

### D. even + smooth + a night floor (not recommended)

- C, and sky light is never drawn below level 1, in the sky's hue: every unlit place is a faint moon blue, so the
  glowstick's pool fades to near black instead of black.
- It goes against the owner's unlit-black call (always) and D-DN5S2O3ILYK6OQWP's "night is black without light", and
  it lifts unlit caves by day too. Under B's curve one level is 0.07 of full brightness, so in the shots it hardly
  differs from C; a floor that shows would take two or three levels. It is shown only so the owner sees what a floor
  buys. Cost: none.

## What building C touches

- The curve: `view.json`'s `light` takes the curve's exponent in place of `falloff` and `floor`, bounded at load
  (`core/src/content/view.rs`), carried to the client (`capi/src/settings.rs`, `client/src/sky.c#light_curve`), drawn
  by `client/src/sky.h`'s `brightness`. The prototype fixes the exponent at the display's gamma, which makes each
  level one equal step on screen, but as a value someone may want different it belongs in content.
- The blend: `client/src/terrain.c`'s `carried_light`, fine faces only (coarse faces keep their pooled cells).
- The proof: `core/src/world/mesh.rs`'s `carried_picture` copies the shader line by line and holds the face to the
  grid in front of it at points across each square and on its edges. The copies change with the shader, and that test
  then holds the corner blend. Its `brightness` copy and the gathered-hue test change with the curve. The GPU
  never-darker check (B-3KNEWSGNVUHM32VD) is to judge against the same curve when it returns.

## Measuring

The software renderer's terrain timings in the shot runs swing too far with the host's load to compare looks; they
judge nothing. The cost is the reference machine's to measure, once the owner has picked a look (sheet question
`blend-cost`).

## Owner's call

The sheet `drive-calls/2026-12-10-night-tune/2026-12-10-night-tune.ask.json` on the mork shelf holds the shots and
three questions. `look`: which look we build (C recommended). `dim-end`: how the picture stays honest once level 1
draws near black (recommended: perception judges "seen" from the same curve, by a threshold in content, slice 12).
`blend-cost`: how the corner blend reaches the GPU (recommended: nine reads in the shader, measured, and the corner
grid only if seven carriers miss the terrain budget).
