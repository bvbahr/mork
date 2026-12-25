# Design: trees and rocks on the map (task/woods-and-rocks)

The new map is laid out from a seed as five kinds of country with places and roads, and it is bare. This design settles what grows and lies there, and the rule that places it. "Plant" below means a tree or a loose rock. Nothing of it is built.

**What it does not settle.** How plants stand in the way of players, zombies, cars and shots gets a design of its own, just before it is built. Section 3 says only what is meant, and lists what that design has to answer.

**How sure a figure is.** *Measured*: by whom is said. *Worked out*: from the rule or a reckoning. *Guessed*: my judgement. *Run*: a throwaway program (`core/examples/woods_count.rs` on `trial/woods` at `e356bd523`) over the map as `task/map-walk` builds it, on seeds 1618033988749 and 5 to 11, two regions of 3 × 3 km each, 151 km² in all. Every table below sets the first round, the second round (walked by the owner), and the third (mended) round beside each other (`1st / 2nd / now`).

## 1. What stands where
Trees per hectare (100 × 100 m) are the mean inside a wood (from halfway up the wood ramp); a step is 0.75 m. "One look" goes from a random spot in a random direction to the first trunk or boulder at eye height (1.6 m) on level ground, measured against the trial's bare-trunk and rock models (`plants.bin`, eye-height radii 0.11–0.35 m for trunks and 0.76–1.31 m for large rocks); half of the looks end sooner, and one sees 184 m at most. All from the run.

| Country | Under wood (%) | Trees/ha in it | One tree every (m) | One look inside (m) | Outside (m) | Rocks/ha, small & large | Dead (%) |
|---|---|---|---|---|---|---|---|
| Farmland | 14 / 14 / 14 | 313 / 313 / 313 | 5.7 / 5.7 / 5.7 | 146 / 174 / 173 | 184 / 184 / 184 | 0.3, 0.1 / 1.6, 0.3 / 0.2, 0.0 | 10 / 9 / 8 |
| Wooded hills | 51 / 50 / 50 | 345 / 341 / 341 | 5.4 / 5.4 / 5.4 | 59 / 62 / 64 | 182 / 176 / 182 | 4.3, 0.8 / 10.9, 2.1 / 4.1, 0.8 | 10 / 13 / 10 |
| Gullies | 15 / 13 / 13 | 148 / 141 / 141 | 8.2 / 8.4 / 8.4 | 184 / 184 / 184 | 184 / 184 / 184 | 16.1, 3.2 / 44.7, 8.8 / 20.3, 4.0 | 57 / 58 / 78 |
| Crags | 27 / 11 / 11 | 195 / 173 / 173 | 7.2 / 7.6 / 7.6 | 143 / 67 / 57 | 184 / 73 / 63 | 28.8, 5.5 / 199, 38 / 235, 45 | 24 / 24 / 19 |
| Mountains | 34 / 32 / 32 | 181 / 153 / 139 | 7.4 / 8.1 / 8.5 | 125 / 92 / 84 | 184 / 144 / 127 | 40.3, 7.7 / 96, 18 / 121, 23 | 17 / 46 / 62 |

In wooded hills 5.4 m is ~7 steps of 0.75 m. Bare trunks in `plants.bin` are thinner at eye height than the first draft's pre-model estimate, so woods end fewer looks (59–64 m in hills vs 43 m earlier), while the crags' large blocks and tors pull crags down to 57–63 m. "Under wood" is where the rule wants a wood; steep and high ground thins it. Tendencies (*run*):
- **Farmland: copses.** Small leaf-tree woods, half under 36 m across, 144 m of open field between them (140 m in round 1), hardly any rocks.
- **Wooded hills: pine woods with clearings.** Half of the woods under 64 m across (one in ten over 252 m), open ground 60 m at the median; rocks match the hills' own numbers with no border spill (`+0.0 %` excess ≥ 64 m inside hills vs `+142 %` in round 2 and `+573 %` beside crags).
- **Gullies: dead trees.** Sparse, 78 % dead (58 % when dead share blended); ground shape is the cover.
- **Crags: rocks on the slopes, few pines.** None tall; 308 small and 59 large rocks/ha on 25–45° slopes against 33.5 and 5.9 under 8° (10.0× large rocks vs 2.0× in round 2). At 11–13° a large rock still stands every 18.9 m on average (22.4 m in round 2).
- **Mountains: thin, crooked, mostly dead trees below; rocks above.** Trees thin out from 85 to 115 m of height: 64 / 32 / 0 trees/ha below 85 m, between 85 and 115 m, and above 115 m (76 / 56 / 21 in round 1; 64 / 49 / 18 in round 2, where blended treelines let trees past 115 m near borders). Rocks rise from 139 to 163/ha (45 to 63 in round 1; 110 to 136 in round 2).

**How well a wood hides.** Whoever sees any part of a body sees it. From eye height 1.6 m inside a wood on level ground, a standing person is hidden wholly this often (*run*, `1st / 2nd / now`, actual models):

| Country | At 15 m (%) | At 25 m (%) | At 40 m (%) |
|---|---|---|---|
| Farmland | 6 / 6 / 6 | 10 / 10 / 10 | 18 / 16 / 16 |
| Wooded hills | 8 / 7 / 7 | 14 / 12 / 11 | 22 / 20 / 20 |
| Gullies | 3 / 3 / 3 | 5 / 5 / 5 | 7 / 7 / 7 |
| Crags | 3 / 5 / 6 | 7 / 10 / 13 | 13 / 15 / 20 |
| Mountains | 3 / 2 / 3 | 6 / 4 / 5 | 10 / 7 / 8 |

**Whom a wood helps** stays a hypothesis until obstacles are tried: section 3's simplified walk lost a horde about a second in 100 m of wood, not the game's step. Hearing goes by distance alone (`server/src/hearing.rs:23`), so a player in a wood sees a horde later while sounding as loud, trading warning for broken sightlines and cover from shots.

**What changes it**

| Thing | What it does |
|---|---|
| Slope | Trees stand in full to 25°, thin out and end at 40°. Rocks are few on level ground, grow from 8° to 25° (reusing the trees' 25° mark; was 12° to 30°) and end at 50°. Steeper ground is bare rock. |
| Height | Trees thin out over 60 voxels (30 m) above the country's `line`. Only mountains reach it (170 to 230 voxels). |
| Road & tunnel | 4 m stay free between tread and body; banks and cuts carry plants as slope allows (giving ~80 m sight along the sharpest bend, *worked out*). Within 12 m of tunnel mouths counts as road; ground over the bore beyond that does not. |
| Place, lone building | 4 m stay free between body and a place's level ground or a lone building's walls. |

Bushes are left out: without a body they are small growth (`milestone/own-art`).

## 2. The rule
The world is divided into 4 × 4 m cells, four to a chunk's column, each holding at most one plant.

1. **Spot & rank.** Seed and cell draw a half-open spot in 256ths of a voxel; one cell in eight is large. Rank orders large before small, then higher drawn bits, then cell `x`, then `z` — no ties.
2. **Room.** A cell stays empty if any of its eight neighbours of higher rank drew a spot nearer than 2 m, or 4 m if either is large. Neighbours are checked by draw alone, so no query chains.
3. **Wood & country.** A slow noise (2:1 in 128 m and 32 m cells) is held against the country's `edge`; open-to-full takes 4 m median (6.1 m mean, *run*). **Only wood cover (`edge`, `thick`, `lone`) blends** by the countries' height shares; `rock`, `steep`, `dead` and `line` belong to the nearest country alongside its lists, so rocky countries never spill across borders and treelines hold.
4. **Chance.** Out of 65,536. Tree chance `T` multiplies wood chance by slope fade (25° to 40°) and height fade (`line` to `line + 60`). Rock chance `R` multiplies level plus slope-ramped rock chance (8° to 25°, zero from 50°) by `65,536 − T`. One draw picks tree (`< T`), rock (`< T + R`), or empty; the two exclude each other.
5. **What yields.** Road, place and lone building keep `4 m + radius` clear (small 0.5 m, large 1.5 m), read from the cell's own square list.
6. **Kind.** Picked from the nearest country's lists by size (`dead` draw before live trees). **Crowns are not raised on slopes:** round 2's lift bought only 17 % fewer people hidden by boughs at 25 m (mark: half) and is removed.

**What it promises:** pairwise spacing between centres (≥ 1 m between bodies), not free passage beside cliffs, banks or player walls.

**Whole numbers, to the bit.** Every ramp is integer linear, multiplied first and divided last, rounded down. The exact rule (including the 2D `noise::draw` passing `y = 0` to `worldgen.rs` `mix`, salts 900–903, lists and numbers) stands on the shelf at `woods-and-rocks/rule.rs.txt`, taken from `trial/woods` at `e356bd523`. A pinned hash in the generator replaces that file once built.

**Height and slope of a spot** come from the facet it lies on (`Foot::ground`, diagonal cut `f >= g` as in `lone.rs:187–196`; over a tunnel, the surface above). Slope is `((b − a)² + (c − b)²).isqrt()` in 1024ths: 8° is 144, 25° is 477, 40° is 859, 50° is 1220.

**One square's list is enough.** Roads (within 63.5 m) and places (own + 8 neighbours) already cover a plant's 9 m reach. Lone buildings had `PLOT_MARGIN = 4` voxels (2 m), letting a plant across a square border stand inside 4 m of an unseen wall; `PLOT_MARGIN ≥ 11` closes that (and `task/map-squares` Step 3 sets `PLOT_MARGIN = 12` for even-voxel plots). In the 144-square run (`PLOT_MARGIN = 11`): 2,507 lone buildings stood, 0 of 1,539,916 near plant pairs were too close (min 2.00 m small, 4.00 m with large), and 0 of 128 square/region corner cells differed between single-cell and column queries.

**Kinds, lists and numbers (content).** The core knows only generic plant kinds with weights, slopes and heights; **load checks** enforce ≤ 16 kinds, radius ≤ 0.5 m small / 1.5 m large, `rock + steep ≤ 256` and each chance in `0..=256`, treeline `from < to` (here `line` and `line + 60`, with `2000`–`2060` above all ground, or an explicit no-cutoff option), and a non-empty list for every positive chance. The 16 kinds (`rock mid` unused, leaving 15 active): pines (`pine low`, `pine mid`, `pine tall`), `leaf`, `dead`; mountain trees (`crooked pine`, `thin pine`, `snag`); rocks (`rock low`, `rock mid`, `rock high`, `boulder`) and pale stones (`stone low`, `stone high`, `block`, `tor`).

| Country | `edge` | `thick` | `lone` | `rock` | `steep` | `dead` | `line` | Trees (small / large / dead) | Rocks (small / large) |
|---|---|---|---|---|---|---|---|---|---|
| Crags | 188 | 110 | 2 | 24 | 232 | 50 | 2000 | pine low, mid (1:1) / pine mid / dead | stone low, high (1:1) / block 150, tor 106 |
| Farmland | 178 | 200 | 1 | 0 | 4 | 20 | 2000 | leaf / leaf / dead | stone low, high (1:1) / boulder, rock high (1:1) |
| Gullies | 164 | 90 | 8 | 3 | 20 | 200 | 2000 | pine mid 201, low 55 / pine tall / dead | stone low, high (1:1) / boulder, rock high (1:1) |
| Mountains | 146 | 130 | 10 | 34 | 90 | 160 | 170 | crooked 150, thin 106 (both) / snag | rock low 85, stone low 85, high 86 / block, rock high (1:1) |
| Wooded hills | 112 | 235 | 6 | 1 | 12 | 25 | 2000 | pine mid 201, low 55 / pine tall / dead | stone low, high (1:1) / boulder, rock high (1:1) |

Wood reaches full 8 above `edge`; trees end 60 voxels above `line` (2000 exceeds all ground). Numbers and lists are part of a world and freeze with the generator.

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
Shown to the horde's lead before any code is built. H and M are findings of `woods-and-rocks/design-review.md` on the shelf:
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
Three forms per kind: full to 24 m, mid to 60 m (guessed half of full, derived at load), far to 184 m (haze full at view's end hides arrival; trunks/rocks extend below ground against coarse-ground offset; hysteresis prevents flicker). Measured from `plants.bin` (full / guessed mid / far): pines 260–372 / ~100 / 23; leaf 180 / ~90 / 47 (blunt far head costs twice a pine's); dead 302 / ~100 / 21; mountain trees 77–98 / ~45 / 21–23; rocks and stones 40–120 / ~30 / 12–16.

**Draws:** one instanced draw per kind and form — **45 draws** for the 15 active kinds across 3 forms (**48** at the 16-kind cap; 30 in the 2-form trial). Chunk batching is reconsidered only if draw count proves dear.

**Thickest 102° view per country** (*run*, hills hiding nothing; actual-kind 3-form triangles from `plants.bin`, `1st / 2nd / now`):

| Country | To 24 m | To 60 m | To 128 m | To 184 m | Triangles to 128 m | Triangles to 184 m |
|---|---|---|---|---|---|---|
| Farmland | 18 / 18 / 18 | 117 / 117 / 117 | 500 / 500 / 500 | 1,068 / 1,068 / 1,069 | 29,300 / 29,300 / 29,300 | 46,300 / 46,300 / 46,400 |
| Wooded hills | 26 / 26 / 26 | 144 / 144 / 144 | 590 / 590 / 590 | 1,198 / 1,198 / 1,198 | 29,800 / 29,800 / 29,800 | 43,700 / 43,700 / 43,700 |
| Gullies | 12 / 15 / 10 | 60 / 72 / 96 | 320 / 357 / 455 | 607 / 835 / 954 | 18,100 / 7,600 / 9,500 | 29,600 / 15,300 / 17,500 |
| Crags | 14 / 23 / 21 | 83 / 122 / 123 | 392 / 530 / 553 | 871 / 1,065 / 1,114 | 17,500 / 12,200 / 14,600 | 28,300 / 20,900 / 24,300 |
| Mountains | 18 / 21 / 17 | 101 / 106 / 127 | 448 / 380 / 517 | 883 / 795 / 1,054 | 21,100 / 15,600 / 15,000 | 30,800 / 24,400 / 24,200 |

Farmland's thickest view edges past hills in triangles because `leaf`'s far form is 47 triangles (2-form 360° trial max: 113,400 farmland, 104,100 hills). Cost stays a **guess** until measured (0.5 ms scaled from crowd draw's 114,240 tris in 1.28 ms; 2.6 ms from the look study's 45,000 tris in 2.4 ms; 1 µs/column generator guess). **What gives way, in order:** pull full/mid cutoffs to 16 / 40 m, simplify far crowns (starting with `leaf`'s 47-tri head) down to cones while keeping trunk/rock outlines until haze hides them; never cull distant trunks that still stop shots; fewer trees is the owner's call.

## 5. Places and what the pictures may not show
- **Spots (voxels, seed 1618033988749):** hills by road (-1299, 2805) and in wood (-1249, 3155); copse (1498, -1071); bare start (-577, -144); cut (-2532, -2785); tunnel (-477, 4204); border shack at (864, 4071), 7.5 m from square edge, viewed from (840, 4050); 18° wooded hill slope rising toward +z (3840, -9088); 19° slope with staged people at 15 and 40 m (3592, -8696); hills beside crags (1024, -11264, heading 120°).
- **Countries at like relief (11–13°):** hills (-2816, 2944), gullies (-1792, -10112), crags (-3584, -8704), mountains (-5888, -5888).

**The rule is wrong if** the pictures show: rows or an even grid; no wood edge to point at from 100 m; a hill wood that reads as single trees or whose full turn ends within 15 m in most directions; countries indistinguishable at like relief; rocks strewn evenly rather than on steep ground, or spilling across borders into hills; a plant on a road tread or within 4 m of the shack on either side of its square edge; a rock floating or sunk by more than a third; a boulder seeming to cover more than its body; a plant first seen nearer than 95 % of view distance. (On slopes, boughs alone can still hide a distant person now that crown lifting is out; see section 2.)

## 6. What is measured before building in earnest
On the reference machine, as pairs with and without plants. The first two can use the trial's branch; the rest wait for the try-out of M6.

| What | Bound |
|---|---|
| Plants alone, GPU p99, thickest view (hills and farmland), measured and shipped view, day and night with beam | target 1.0 ms; the owner is asked with the result |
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

## 8. What has to be built, as work of its own
1. **The rule in the generator** (first; follows `task/map-squares` Step 3, which supplies `PLOT_MARGIN = 12` and read-only square-list accessors). Adds content keys, load checks, `plants` placement to the bit of `rule.rs.txt`, and pinned hash, spacing, border-clearance and corner-agreement tests. **Part of a world (must land before the first real world):** the rule, its numbers, country lists and clearance margin — changing any of them later moves plants in existing worlds. Any body-bearing additions from `B-BPDRBGJ422BY7RGN` must settle before this freezes; pure visual ground colour or non-blocking growth can come after.
2. **The obstacles' design** (second; waits for `task/facet-body` and `task/square-table`, and is shown to the horde's lead before any code). Resolves H1, H3–H9, Breaking and M6, including the bounded integration try-out and reference-machine horde measurements of section 6; plants stay non-colliding until movement near/far, removal, sight and drawing agree. **Part of a world:** body radii, flat-top rock shape, exact supporting-voxel rule and the permanent removal record format (save/wire). **Can come after:** pack steering tweaks, car crash damage rules (`milestone/vehicles`), and non-body visual polish.
3. **Drawing with its far forms** (third, in parallel with obstacles once the generator exposes column plants; waits for `milestone/own-art`'s model pipeline). Builds the 3-form plant meshes from source in the repo, streams columns, submits up to 48 instanced draws, and runs section 6's reference-machine GPU check against the 1.0 ms target before shipping. **Not part of a world:** models, triangle counts, LOD distances, far-form shapes and batching can all change after real worlds exist without moving or altering any plant's body.
4. **Breaking** (fourth; waits for the obstacles' design and `slice/bashing`). Lets zombies break obstructing plants and tool-less players clear any plant directly, plus removes plants whose supporting ground is dug or bashed away, replicating removals and damage beside block edits and cracks. **Part of a world:** the permanent removal store and dig-under-support rule must exist from the first real world so no world needs a restart. **Can come after:** tools, toughness tuning, wood/stone drops, harvesting and recipes (`milestone/survival-loop`).
