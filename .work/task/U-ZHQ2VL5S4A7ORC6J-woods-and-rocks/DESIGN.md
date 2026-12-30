# Design: trees and rocks on the map (task/woods-and-rocks)

The new map is laid out from a seed as five kinds of country with places and roads, and it is bare. This design settles what grows and lies there, and the rule that places it. "Plant" below means a tree or a loose rock. Nothing of it is built.

**What it does not settle.** How plants stand in the way of players, zombies, cars and shots gets a design of its own, before any code is built. Section 3 says only what is meant, and lists what that design has to answer.

**How sure a figure is.** *Measured*: by whom is said. *Worked out*: from the rule or a reckoning. *Guessed*: my judgement. *Run*: a throwaway program (`core/examples/woods_count.rs` on `trial/woods` at `6fff852e9`) over the map as `task/map-walk` builds it, on seeds 1618033988749 and 5 to 11, two regions of 3 × 3 km each, 144 squares (151 km²). Every table below sets the first round, the second round (walked by the owner), and the third (mended) round beside each other (`1st / 2nd / now`).

## 1. What stands where
Trees per hectare (100 × 100 m) are the mean inside a wood (from halfway up the wood ramp); a step is 0.75 m. "One look" goes from a random spot in a random direction to the first scaled, rotated non-bough body at eye height (1.6 m) on level ground (`plants.bin`, so scaled rocks under 1.6 m do not stop it); half of the looks end sooner, and one sees 184 m at most. All from the run.

| Country | Under wood (%) | Trees/ha in it | One tree every (m) | One look inside (m) | Outside (m) | Rocks/ha, small & large | Dead (%) |
|---|---|---|---|---|---|---|---|
| Farmland | 14 / 14 / 14 | 313 / 313 / 313 | 5.7 / 5.7 / 5.7 | 184 / 184 / 184 | 184 / 184 / 184 | 0.3, 0.1 / 1.6, 0.3 / 0.3, 0.1 | 10 / 9 / 9 |
| Wooded hills | 51 / 50 / 50 | 345 / 341 / 341 | 5.4 / 5.4 / 5.4 | 81 / 83 / 85 | 184 / 184 / 184 | 4.3, 0.8 / 10.9, 2.1 / 4.4, 0.9 | 10 / 13 / 12 |
| Gullies | 15 / 13 / 13 | 148 / 141 / 141 | 8.2 / 8.4 / 8.4 | 184 / 184 / 184 | 184 / 184 / 184 | 16.1, 3.2 / 44.7, 8.8 / 21.2, 4.2 | 57 / 58 / 64 |
| Crags | 27 / 11 / 11 | 195 / 173 / 173 | 7.2 / 7.6 / 7.6 | 184 / 100 / 83 | 184 / 105 / 91 | 28.8, 5.5 / 199, 38 / 234, 45 | 24 / 24 / 24 |
| Mountains | 34 / 32 / 32 | 181 / 153 / 139 | 7.4 / 8.1 / 8.5 | 184 / 184 / 184 | 184 / 184 / 184 | 40.3, 7.7 / 96, 18 / 95, 18 | 17 / 46 / 49 |

In wooded hills 5.4 m is ~7 steps of 0.75 m. Exact scaled-mesh eye rays pass tapered bare trunks and scaled rocks more often than the first draft's pre-model cylinder proxy, leaving farmland copses, gullies and mountains at 184 m median, hills at 81–85 m, and crags' tall blocks and tors at 83–91 m. "Under wood" is where the rule wants a wood; steep and high ground thins it. Tendencies (*run*, pure 2 m² facet areas for slope and height bands):
- **Farmland: copses.** Small leaf-tree woods, half under 36 m across, 144 m open between them (140 m round 1), hardly any rocks.
- **Wooded hills: pine woods with clearings.** Half of the woods under 64 m across (one in ten over 252 m), open ground 60 m at the median. Counted ≥ 64 m inside hills' half-share boundary by exact 2D distance (96 m halo) against identical draws, terrain and tree competition with only rock numbers forced to hills', excess is `+0.0 % / +0.0 %` across 5,006 ha overall (3.72 small, 0.71 large/ha) and 109 ha beside crags (5.09, 0.87/ha), vs `+142 %` and `+588 % / +722 %` in round 2; synthetic 15 % crag spill injected into the same test reads `+296 % / +296 %` overall and `+278 % / +353 %` beside crags.
- **Gullies: dead trees.** Sparse, 64 % dead overall (65 % ≥ 64 m inside, matching round 2's 65 % interior; round 2's 58 % overall blended borders). Round 2's 44.7 / 8.8 rocks/ha came mostly from border spill (16.5 / 3.3 overall and 17.5 / 3.5 ≥ 64 m inside with gullies' own rock numbers alone vs 36.0 / 7.3 blended); now 21.2 / 4.2 with the 8–25° ramp.
- **Crags: rocks on the slopes, few pines.** None tall; pure facet areas give 339 small and 65.0 large rocks/ha on 25–45° slopes (561.4 ha) vs 26.4 and 4.6 under 8° (125.0 ha) — **14.1×** large rocks (vs 2.2× in round 2). On 11–13° patches (110 patches, 45.1 ha) a large rock stands every 18.9 m on average (27.9/ha vs 22.4 m in round 2).
- **Mountains: thin, crooked, half-dead trees below; rocks above.** 49 % dead overall (50 % interior, matching round 2's 49 %; live mix 19 % crooked / 81 % thin pine). Pure facet areas (1,337 / 423 / 183 ha) give 64 / 32 / 0 trees/ha below 85 m, between 85 and 115 m, and ≥ 115 m (76 / 56 / 21 round 1; 64 / 49 / 18 round 2, where blended treelines let trees past 115 m). Rocks stay at 95 / 18 per ha (110 to 129/ha across height bands; 4.5× on 25–45° vs < 8°).

**How well a wood hides.** Whoever sees any part of a body sees it. Measured on level ground against scaled, rotated non-bough solid bodies (`plants.bin`), testing 27 target points (3 across 0.4 m × 9 heights 0.1–1.75 m) from eye height 1.6 m with both viewer and target inside the same country's wood (1,500 pairs per country and distance; *run*, `1st / 2nd / now`):

| Country | At 15 m (%) | At 25 m (%) | At 40 m (%) |
|---|---|---|---|
| Farmland | 6 / 6 / 6 | 10 / 10 / 11 | 18 / 16 / 16 |
| Wooded hills | 8 / 7 / 7 | 14 / 12 / 12 | 22 / 20 / 20 |
| Gullies | 3 / 3 / 3 | 5 / 5 / 5 | 7 / 7 / 7 |
| Crags | 3 / 5 / 6 | 7 / 10 / 13 | 13 / 15 / 20 |
| Mountains | 3 / 2 / 2 | 6 / 4 / 4 | 10 / 7 / 7 |

**Whom a wood helps** stays a hypothesis until obstacles are tried: section 3's simplified walk lost a horde about a second in 100 m of wood, not the game's step. Hearing goes by distance alone (`server/src/hearing.rs:23`), so a player in a wood sees a horde later while sounding as loud, trading warning for broken sightlines and cover from shots.

**What changes it**

| Thing | What it does |
|---|---|
| Slope | Trees stand in full to 25°, thin out and end at 40°. Rocks are few on level ground, rise from 8° to 25° (reusing the trees' 25° mark; was 12° to 30°) and end at 50°. Steeper ground is bare rock. |
| Height | Trees thin out over 60 voxels (30 m) above the country's `line`. Only mountains reach it (170 to 230 voxels). |
| Road & tunnel | 4 m stay free between tread and body; banks and cuts carry plants as slope allows (~80 m sight on sharpest bend, *worked out*). Within 12 m of tunnel mouths counts as road; deeper over the bore does not. |
| Place, lone building | 4 m stay free between body and a place's level ground or a lone building's walls. |

Bushes are left out: without a body they are small growth (`milestone/own-art`).

## 2. The rule
The world is divided into 4 × 4 m cells, four to a chunk's column, each holding at most one plant.

1. **Spot, rank & draws.** Seed and cell draw a half-open spot in 256ths of a voxel (`SPOT = 900`) and a 64-bit word (`KIND = 901`): `want` (bits 0–15), `kind` (16–23), an independent `dead` byte (24–31), a symmetric local voxel offset `shift` along `x` and `z` in `-30..=+30` step 4 (`±15 m`, bits 32–39), `large` (1 in 8, bits 40–42), and `look` (48–63). Rank orders large before small, then higher spot bits, then cell `x`, then `z` — no ties.
2. **Room.** A cell stays empty if any of its eight neighbours of higher rank drew a spot nearer than 2 m, or 4 m if either is large. Neighbours are checked by draw alone, so no query chains.
3. **Wood & country.** Slow noise (`WOOD = [902, 903]`, 2:1 in 128 m and 32 m cells) is held against the blended `edge`; open-to-full takes 4 m median (6.1 m mean, *run*). **Only wood cover (`edge`, `thick`, `lone`) blends** by `Map::shares` at `(x, z)`. **`rock`, `steep`, `dead`, `line` and kind lists** come from `Map::nearest_country` at `(x + shift[0], z + shift[1])`: whole-number, local, zero averaging, mixes kinds and densities smoothly over ~30 m without ever reaching 64 m into a neighbour (max diagonal 21.2 m). On ≥ 25° ground across crags/hills borders in 8 m strips (−32 to +32 m, 2.1–2.8 ha/strip), large rocks step `4.2, 1.9, 5.3, 26.6, 40.5, 51.4, 62.3, 50.6` /ha (max adjacent drop 21.4 = 46 % of the 46.4 diff, mark ≤ 50 %; without offset it leaps `9.8 → 59.0` = 106 %). Extra cost: 2.72 mean extra `climate` draws per 4-cell column (4 max, one per cell surviving step 2).
4. **Chance.** Out of 65,536. Tree chance `T` multiplies wood chance by slope fade (25° to 40°) and height fade (`line` to `line + 60`). Rock chance `R` multiplies level plus slope-ramped rock chance (8° to 25°, zero from 50°) by `65,536 − T`. One draw picks tree (`< T`), rock (`< T + R`), or empty; the two exclude each other.
5. **What yields.** Road, place and lone building keep `4 m + radius` clear (small 0.5 m, large 1.5 m), read from the cell's own square list.
6. **Kind.** Rocks use `kind` against the shifted nearest country's rock list; trees test the independent `dead < g.dead` first, then `kind` against its live tree list, so every list weight equals its live share (within 1.62 pp of round 2's actual shares ≥ 64 m inside every country; mark ≤ 3 pp). **Crowns are not raised on slopes:** round 2's lift bought only 17 % fewer people hidden by boughs at 25 m (mark: half) and is removed.

**What it promises:** pairwise spacing between centres (≥ 1 m between bodies), not free passage beside cliffs, banks or player walls.

**Whole numbers, to the bit.** Every ramp is integer linear, multiplied first and divided last: `fade` floors toward zero, so the rising rock ramp `256 - fade(steep, 144, 477)` rounds **up** (ceiling), not down. The four salts `900, 901, 902, 903` are **fixed** and part of a world. The exact rule (including 2D `noise::draw` passing `y = 0` to `worldgen.rs` `mix`, tie-breaking to lowest country index, lists and numbers) stands on the shelf at `woods-and-rocks/rule.rs.txt`, taken from `trial/woods` at `6fff852e9`. A pinned hash in the generator replaces it once built.

**Height and slope of a spot** come from the facet it lies on (`Foot::ground`, diagonal cut `f >= g` as in `lone.rs:187–196`; over a tunnel, the surface above). Slope is `((b − a)² + (c − b)²).isqrt()` in 1024ths: 8° is 144, 25° is 477, 40° is 859, 50° is 1220.

**One square's list is enough.** Roads (within 63.5 m) and places (own + 8 neighbours) already cover a plant's 9 m reach; `PLOT_MARGIN ≥ 11` voxels (5.5 m) keeps lone-building walls out of neighbouring squares' clearance (`11` in `trial/woods`, the exact geometric bound; `task/map-squares` Step 3 sets `12` for even-voxel plots). Verified across all 144 squares (16 regions, seeds `1618033988749` and `5–11`, `PLOT_MARGIN = 11`, 2,507 lone buildings): 11,904,696 undirected near plant pairs (77,586 across 192 internal square borders, each plant queried from its own square's list), 0 too close (min 2.00 m small, 4.00 m with large); 87,081 plants within 16 m of those 192 seams checked against adjoining squares, giving 2,268 cross-square wall checks (min clear 6.38 m, 0 violations), 0 cross-square place violations, and 0 adjoining-list yield violations (`adj.list.yields_spot` across all adjoining roads, tunnels, places and walls); 294,912 comparisons over the 292,608 border-strip cells of all 144 squares matched reversed-order vs forward and `column_plants` vs single-cell (0 differ).

**Kinds, lists and numbers (content).** Core knows only generic plant kinds with weights, slopes and heights; **load checks** enforce ≤ 16 kinds, radius ≤ 0.5 m small / 1.5 m large, `rock + steep ≤ 256` and each chance in `0..=256`, treeline `from < to` (here `line` and `line + 60`, `2000`–`2060` above all ground, or an explicit no-cutoff option), and a non-empty list for every positive chance. Of the 16 kinds (`rock mid` unused, 15 active): pines (`pine low`, `pine mid`, `pine tall`), `leaf`, `dead`; mountain trees (`crooked pine`, `thin pine`, `snag`); rocks (`rock low`, `rock mid`, `rock high`, `boulder`) and pale stones (`stone low`, `stone high`, `block`, `tor`).

| Country | `edge` | `thick` | `lone` | `rock` | `steep` | `dead` | `line` | Live trees (small / large) & dead | Rocks (small / large) |
|---|---|---|---|---|---|---|---|---|---|
| Crags | 188 | 110 | 2 | 24 | 232 | 62 | 2000 | pine low 90, mid 166 / pine mid; dead | stone low, high (1:1) / block 150, tor 106 |
| Farmland | 178 | 200 | 1 | 0 | 4 | 22 | 2000 | leaf / leaf; dead | stone low, high (1:1) / boulder, rock high (1:1) |
| Gullies | 164 | 90 | 8 | 3 | 20 | 166 | 2000 | pine mid 95, low 161 / pine tall; dead | stone low, high (1:1) / boulder, rock high (1:1) |
| Mountains | 146 | 130 | 10 | 26 | 72 | 126 | 170 | crooked 49, thin 207 (both); snag | rock low 85, stone low 85, high 86 / block, rock high (1:1) |
| Wooded hills | 112 | 235 | 6 | 1 | 12 | 31 | 2000 | pine mid 194, low 62 / pine tall; dead | stone low, high (1:1) / boulder, rock high (1:1) |

Wood reaches full 8 above `edge`; trees end 60 voxels above `line`. Numbers, lists and salts freeze with the world.

## 3. What a plant is in the world
**What is meant.** A seeded model with a simple round body (rocks flat-topped), not stored. It stops players, near and far zombies, cars, shots, thrown things, zombie sight and carried beams. It throws no daylight shade: the sim does not darken under trees, so the picture may not either (D-DN5S2O3ILYK6OQWP).

**Why round and bare-trunked.** Block trunks hold up a straight-walking horde; the 2 m ground lattice cannot form a trunk or 1 m boulder (outcrops ≥ 3 m belong to the ground). Boughs stop nothing, so models leave 0.6–2.2 m clear outside the body (with low pines narrowed), ensuring what looks like cover mostly is cover; on slopes boughs still cross sightlines. *Run* (200 hunters, 3 m/s, 100 m hill wood at 12 thick spots, simplified walk — speaks for shape, not game play):

| Trunks | Half through | Stuck ≥ 0.5 s (of 200) | Not through at 120 s |
|---|---|---|---|
| None | 35 s | 0 | 0 |
| Round (round walker) | 36 s | 0–6 (max 1.4 s) | 0 |
| Square (blocks) | 36–38 s | 73–136 | 1–25 |

**Breaking and removal.** Zombies break any plant that bars their way, and players break any they choose, both from the start (section 7); digging away supporting ground also removes a plant. A world keeps a permanent removal record from day one so felling tools and drops can follow later without restarting worlds. None grows back.

### To be answered by the design of the obstacles
Answered in `DESIGN-obstacles.md` (shown to the horde's lead before any code is built). H and M are findings of `woods-and-rocks/design-review.md` on the shelf:
- **H1** Far-mob read cost, all reads counted against 128/turn and 500/tick across up to 15 way pieces (`server/src/sim/reduced.rs:49–57`, `reduced/walk.rs:1–9`).
- **H3** Columns queried by movers, rays, falls and promotion (swept radius + max plant radius, vertical span) within the 16 m far-read bound; unloaded data counts as unknown, not empty.
- **H4** Legal facet step when pushed off a plant: stay out of walls, steep facets and low ceilings (`core/src/movement.rs:712`), including pack pushes, jumps, uphill rocks, support rechecks, prediction replay and wedged fallback.
- **H5** Stuck zombie against a plant or player atop a boulder: keep the stuck test (`tiers/DESIGN-straight.md`, section 5), distinguish plant vs block obstruction, test a constructed choke and boulder refuge.
- **H6** Near and far paths pick the same side and end within 0.15 m (`DESIGN-straight.md:58`), including mid-bypass promotion.
- **H7** Replicated removal: exact supporting voxel (even on facet edges), same-tick removal on dig or deferred bash break, hanging support, standing actor's fall; saved, versioned, resent on loss, consistent on late-join/refetch, undone on refused dig, invalidating ways, sight, light and collision.
- **H8** Guaranteed capacity for every permitted dig despite prior felling across up to 65,536 edited chunks (`core/src/content/server.rs:57,781`), including lookup index and independent per-plant removal.
- **H9** One occupancy rule for sight (`core/src/world/perception.rs:351`), both beam-opacity levels (`core/src/world/cone.rs:203–218`) and GPU light-floor check: either bounded visual error or exact body intersection, rebuilt on removal; exact body intersection for shots and shared build aim (`core/src/build.rs:293`).
- **Breaking** Toughness and who strikes; how zombies and tool-less players strike a plant; damage storage, visual feedback and wire updates beside block damage and cracks.
- **M6** Bounded small integration try-out before freezing generator numbers; plants stop nobody until movement near/far, removal, sight and drawing agree.

## 4. How it is drawn
Three forms per kind: full to 24 m, mid to 60 m (guessed half of each kind's full form, derived at load), far to 184 m (haze full at view's end hides arrival; trunks/rocks extend below ground against coarse-ground offset; hysteresis prevents flicker). Measured from `plants.bin` (full / guessed mid = full÷2 / far): pines 260–372 / 130–186 / 23; leaf 180 / 90 / 47 (blunt far head costs twice a pine's); dead 302 / 151 / 21; mountain trees 77–98 / 38–49 / 21–23; rocks and stones 40–120 / 20–60 / 12–16.

**Draws:** one instanced draw per kind and form — **45 draws** for the 15 active kinds across 3 forms (**48** at the 16-kind cap; 30 in the 2-form trial). Chunk batching is reconsidered only if draw count proves dear.

**Thickest 102° view per country** (*run*, hills hiding nothing; maximized separately at 128 m and 184 m by actual-kind 3-form triangles with per-kind `mid = full/2`, `1st / 2nd / now`; winning round-3 cameras in voxels for reference-machine timing):

| Country | Triangles to 128 m | 128 m camera (seed, x, z, hdg; plants ≤24/60/128 m) | Triangles to 184 m | 184 m camera (seed, x, z, hdg; plants ≤24/60/128/184 m) |
|---|---|---|---|---|
| Farmland | 30,900 / 30,900 / 31,100 | s10 (-8572, -10236) 210° (21/111/522) | 54,000 / 54,000 / 54,400 | s10 (-8572, -10236) 180° (19/95/519/1061) |
| Wooded hills | 37,000 / 37,000 / 36,900 | s7 (9220, 9732) 120° (25/150/585) | 50,400 / 50,400 / 50,300 | s7 (9220, 9732) 90° (26/144/590/1198) |
| Gullies | 19,600 / 17,000 / 16,500 | s9 (-9468, -8700) 300° (8/45/265) | 31,100 / 27,900 / 27,700 | s9 (-9468, -8700) 300° (8/45/265/518) |
| Crags | 25,100 / 23,200 / 25,200 | s10 (8196, 8580) 330° (22/131/527) | 32,200 / 30,600 / 33,100 | s10 (8196, 8708) 240° (23/124/506/1007) |
| Mountains | 26,600 / 22,700 / 21,100 | s9 (9348, 9092) 60° (14/96/347) | 35,000 / 30,800 / 29,800 | s7 (8964, 8836) 30° (14/73/355/834) |

At 128 m hills lead (36,900 tris from pines' 130–186-tri mid forms); at 184 m farmland overtakes (54,400 tris from `leaf`'s 47-tri far head). The trial's 2-form 360° renderer (no frustum culling, `FAR_BEYOND = 26 m` hysteresis cutoff) tops out at 114,800 triangles in farmland (s10, `-8700, -10236`) and 107,600 in hills (s7, `10116, 9732`). Cost stays a **guess** until measured (0.5 ms scaled from crowd draw's 114,240 tris in 1.28 ms; 2.6 ms from the look study's 45,000 tris in 2.4 ms; 1 µs/column generator guess). **What gives way, in order:** pull full/mid cutoffs to 16 / 40 m, simplify far crowns (starting with `leaf`'s 47-tri head) to cones while keeping trunk/rock outlines until haze hides them; never cull distant trunks that still stop shots; fewer trees is the owner's call.

## 5. Places and what the pictures may not show
- **Spots (voxels, seed 1618033988749):** hills by road (-1299, 2805) and in wood (-1249, 3155); copse (1498, -1071); bare start (-577, -144); cut (-2532, -2785); tunnel (-477, 4204); border shack at (864, 4071), 7.5 m from square edge, viewed from (840, 4050); 18° wooded hill slope rising toward +z (3840, -9088); 19° slope with staged people at 15 and 40 m (3592, -8696); hills beside crags (1024, -11264, heading 120°); steep crags/hills border crossing (-3968, 9536, heading 64°, hills left / crags right).
- **Countries at like relief (11–13°):** hills (-2816, 2944), gullies (-1792, -10112), crags (-3584, -8704), mountains (-5888, -5888).

**The rule is wrong if** the pictures show: rows or an even grid; no wood edge to point at from 100 m; a hill wood that reads as single trees or whose full turn ends within 15 m in most directions; countries indistinguishable at like relief; rocks strewn evenly rather than on steep ground, spilling across borders into hills, or stopping on a hard line at a steep crossing; a plant on a road tread or within 4 m of the shack on either side of its square edge; a rock floating or sunk by more than a third; a boulder seeming to cover more than its body; a plant first seen nearer than 95 % of view distance. (On slopes, boughs alone can still hide a distant person now that crown lifting is out; see section 2.)

## 6. What is measured before building in earnest
On the reference machine, as pairs with and without plants. The first two can use the trial's branch; the rest wait for the try-out of M6.

| What | Bound |
|---|---|
| Plants alone, GPU p99, thickest view (hills and farmland, section 4 cameras), measured and shipped view, day and night with beam | target 1.0 ms; the owner is asked with the result |
| Every held scene, and the lit near crowd in that wood | standing limits: terrain, actors, frame 14 ms, main thread 8 ms p99, no system over 3 ms |
| Making a column, and the client picking what to draw | reported |
| Near and far mobs in a hill wood, walking and looking for a player through trunks, whole tick, replay, downlink | tick 8 ms, far tier 1 ms, 500 kbit/s; delay and distance walked reported too |

## 7. What the owner said to the pictures
On 2026-12-25 (`woods-and-rocks/woods-and-rocks.ask.json`):
1. **How much wood:** as in the trial — half of wooded hills, a tree every ~5.5 m (seven steps).
2. **Which trees:** bare trunks, so what looks like cover mostly is cover.
3. **Countries:** distinct enough to go on ("It does need continued work to make more featureful and distinct, but for now, it sufficiently distinct."); richer distinction continues in backlog `B-BPDRBGJ422BY7RGN`.
4. **Cars:** every trunk stops one, for now; crash damage stays open.
5. **Breaking:** zombies and players both break trees and rocks from the start (further than the recommendation of zombies alone at first); tools and felling drops come later; none grows back.

## 8. What has to be built, in this order
1. **The obstacles' design** — breaking by zombies and players included. Shown to the horde's lead before any code; can begin once `task/facet-body`'s step is whole. Resolves H1, H3–H9, Breaking and M6 (section 3).
2. **The rule in the generator, for trying** — after two things, both in slice/faceted-ground's `PLAN.md`. `task/map-squares` Step 3 supplies `PLOT_MARGIN = 12` and read-only square-list accessors on its branch. And `task/square-table` has held its pace on a real server that eight join: if it does not, whatever reads a square is built otherwise. Like the rest of the slice, none of it lands on main before the first version of bashing. Adds content keys, load checks, `plants` placement to the bit of `rule.rs.txt`, and pinned hash/spacing/border tests. It also shows what the trial's counts leave open (below). Worlds made with it are thrown away: nothing is owed to them while the try-out is open.
3. **The drawing** — 3-form plant meshes from source (`milestone/own-art`'s model pipeline), column streaming and up to 48 instanced draws, checked on the reference machine at section 4's thickest cameras.
4. **The obstacles as built** — bodies for near and far movers, falls, rays and shots, sight, the light, the lasting record of what was removed, and both ways of breaking (zombies and tool-less players, plus dig-under-support removal) together. Plants stand in the game from here on and not sooner.
5. **The freeze** — after the M6 try-out and section 6's reference-machine measurements pass, and before the first world that is to last. Any body-bearing additions from `B-BPDRBGJ422BY7RGN` settle before this freeze.

**What step 2 has to show, over the generator's own code.** The check of the third round (`woods-and-rocks/round-3-check.md` on the shelf) agreed with the rule, and found that the trial's counting tool doesn't prove all that section 2 says of it. The marks stay as they are; until step 2 has shown them, the figures in section 2 are the trial's.
- *The step at a steep border,* at most half the difference: over all ground from 25° up, the part over 50° included where no rock stands, and with third countries near by counted or named as left out. On several sets of seeds apart from each other, so that the spread between them is known: the trial's 46 % lies some five rocks a strip from the mark.
- *Rocks that spill over a border,* at most a tenth more: "64 m inside" measured to the border and not to the middle of the cell beyond it. The test proves itself on a spill of a stated share, and fails if it does not find it.
- *A kind's share inside its country,* within 3 points, with each country's figures printed.
- *People hidden in a wood:* both ends of the line stand in the wood that is meant, on negative ground too.
- *Seams between squares* at the margin of 12.

**What a lasting world has to keep:** the placement rule with its numbers, country lists and fixed salts (`900–903`); what a plant is known by when it is removed (stable plant/removal identity so a felled tree stays felled across saves); each kind's body — its height with its radius and flat-top rock shape — and which kind and size have which; and how the voxel that bears it is found. **Free to change after real worlds exist:** the form on the wire (changes with a version, unlike what lies in the save), visual models, triangle counts, LOD cutoffs, batching, tools, toughness tuning, drops, recipes (`milestone/survival-loop`), car crash damage (`milestone/vehicles`), and non-body ground growth (`milestone/own-art`).
