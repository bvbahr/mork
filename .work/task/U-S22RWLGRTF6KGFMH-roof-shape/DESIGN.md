# The slanted roof block, its slates, posts and doors: design

For criterion 2. The owner chose slanted blocks as the solid shape, the study's slates and trim on top, and all trim built (D-PYB3BRO67XFTAJRG). Lines are of `task/building-plans` at f241d5062. *Counted* is from a script of this design's rules, gone since the mesher's own tests hold the counts; *read* from the code, *guess* is a guess. Nothing here has been timed.

## The design in short

- One new solid shape, a 45° wedge (**slant**). It replaces a roof cube one for one. Its direction is in the voxel's word, not in its id.
- Two thin solid shapes, a **post** and a **panel** (the door's leaf).
- The step, the ray, the blows and the torch one sees use the exact slant. The flood of light and the sim's sight know it as a shut voxel. A post or panel is open to both.
- Slates and trim have no body. They come from the house's plan. Each piece hangs on named blocks and is drawn while those stand.
- The far mesh is the near mesh's own surface with its faces joined, so it needs no rule for roofs, gables or holes.

Counted on the study's house (loft layout, 8 × 6 m) on level ground. From afar: least, middle and most over every place on the grid.

| | steps, today's rules | this design |
|---|---|---|
| Roof blocks | 252 | 250 |
| Near by, blocks alone | 2,210 | 1,958; 2,057 with deck and chimney; posts and leaves 190 more |
| Near by, trim and window panes | none | 4,510 triangles in 659 pieces; slates 1,252 of them |
| At the 1 m level | 563 | 819, 985, 1,075, posts and all (*built*) |
| At the 2 m level | 99, 133, 149 | the same mesh as at 1 m |
| Trim at both far levels | none | 286, 294, 300 triangles (*built*) |
| Block ids | 16 in use | 22 |

## 1. The shapes

**Rule.** With `u` the way uphill and `y` up, both 0 to 1 from the voxel's low corner, the slant is solid where `y < u`. Its bottom and uphill back are full faces, its two sides triangles, its front and top open.

- **45° only.** The step needs no division, one can walk up to 50°, and all three pitched plans are 1:1.
- **No block for ridge, hip or valley.** A ridge is two slants back to back; the plans have straight gables only, of even width (C03). The underside is steps.
- **Post:** an upright bar in the middle of its voxel, 5/16 to 11/16 across (19 cm), full height.
- **Panel:** 1/8 of a voxel thick (6 cm), full width and height, against the side it names: its backing.
- A slant must be opaque and solid; a post or panel solid and not opaque; each with `ramp_length` 0. `MorkBlock::validate` refuses others.

**The direction is in the word.** Of the voxel word's 32 mode codes 15 are free (`core/src/world/voxel.rs:16` to `:28`). Four of them, 17 to 20, become `Faced(pz, px, nz, nx)`. It means `Off` and a direction: every place that asks for `Off` asks `mode.is_off()`. The word already goes whole through generation, wire, save and hash, so their formats stay; an older build refuses the new codes (`voxel.rs:69`). Two places drop it today and must not:
- `LightVolume::lay` keeps only the id and its shape (`light.rs:459`). It takes the word, and works out the shape from the table and the direction, for mesher and trim.
- `CompiledLibrary::sample_voxel` (`buildings/compile.rs:990`) returns an id. It returns the word, turned and mirrored with the plan.

**Collision code,** four bits in the ground's marks: 0 none, 1 to 4 slant, 5 to 8 panel, 9 post.

**Ladders keep their four ids.** Moving them saves 3, but the old generator writes ladders without a mode, so its worlds would change.

**Ids.** 22 of 63: 16 today, slants of slate and boards, a post, a panel, cubes of boards and timber. With the 16 that first-game reserves, 38. The palette is structural, so worlds saved before do not open, once.

**What is legal: one function,** `Voxel::legal(table, faceted)`. The id is known. A slant or panel has a direction, a post is `Off`, no other block has a direction. The three shapes only on faceted ground. It is asked by:

| Way in | Where |
|---|---|
| Generated, received, edited and foretold chunks, at the client | `workers.rs:638`, where unknown ids are refused today |
| Single edits at the server | `set_voxel`, `server/src/sim.rs` |
| Edit plans at the server | `apply_edit_plan` (`sim.rs:2339`): every word of the plan in its first loop, before any write. One illegal word leaves the whole plan undone |
| Foretold placing | the judge, and the control's own check, `capi/src/state.rs:1956` |
| A restored save | `Store::restore`, `world/store.rs:243` |

Generator and map roles write bare words (`ground.rs:1062`, `:2080`, `:2117`). So content load refuses a shaped block in any of them, on every world (`worldgen.rs:222`).

**The mask rule.** A shape is set only where the `whole` bit is. So code that reads the masks alone (`cells.rs:368`, `:413`, `:535`; `mesh/facets.rs:552`, `:1363`, `:1477`; `cone.rs:536`) sees a built voxel and drops the natural field there. `set_mark` clears `dug`, `whole` and the shape before it sets any.

**Foretelling keeps the word.** An entry holds the primary word as the judge made it. Today it is made anew from the block alone (`default_voxel`, `predict/builds.rs:319`), and a panel's side cannot be. Replay, rollback and landing use the kept word. An entry never judged has one only if it breaks, or places a block that has no direction. Else it writes nothing, also when the server says it landed (`land_unresolved`, `:885`): it only ends older entries at its voxel, and the server's edit brings the word.

**Placing by players** (since step 1b; until then `placeable` refused the three shapes):
- A slant's direction comes from the way the player looks, as a ladder's.
- If the ray hit a shape, the place is the voxel it came from, `hit.before`. On natural ground, slivers and cubes `target_from_hit` (`core/src/build.rs:464`) stays as it is.
- A panel needs a backing: the ray must have hit an upright side of a cube, or a slant's back, and it goes against that side. On floors, ceilings, slopes and natural ground it is refused.
- Where a placed block makes natural ground whole, a shape is never the stand-in for it (`build.rs:899`): then the placing is refused.
- A body touching the voxel refuses it, as for a cube (`build.rs:389`).

| Alternative | Why it loses |
|---|---|
| Direction in the id, as ladders | Four ids a material: 41 in use and 22 left, before first-game takes 16 |
| Inverted slants for a smooth underside | A second block in each place: two hits a hole, less headroom |

**Tests.** Every way in, with each illegal word, on both kinds of world, and as a plan's second edit. A foretold panel through replay, rollback and landing; one never judged writes nothing. A house over a chunk corner through generation, install, breaking, the server's replacement, save and replay: words, masks and hash equal on both sides.

## 2. The step

**Rule.** `Mark` (`facets/chunk.rs:66`) gets a third kind, `Shaped(shape)`. `ChunkGround` keeps the collision code, four words a cell, 2 KB a chunk, and a bit a cell that says whether it has any. The step gathers the codes only of cells that do, beside its `Cell` and not in it (`cells.rs`): copied with the masks for every cell, they cost ground without shapes 4 to 5 %. Comparisons with `==` or `matches!`, which the compiler does not flag, are gone through by hand (`cone.rs:370`, `:380`; `cells.rs:440` to `:494`; `facets.rs:600`, `:948`, `:1367`, `:1446`; `predict/view.rs:516` to `:536`, `:806`; `sim.rs:2053`).

**A piece is given out only if the asked region shares volume with the shape itself.** Today `voxel_pieces` gives one for each voxel touched, and the sweep takes any piece as met (`cells.rs:565`, `sweep.rs:127`, `:495`), which is right for cubes only. For the part of the region inside the voxel, with `U` its farthest point uphill and `h` its lowest point:
- **post, panel:** the part and the bar or board overlap on all three axes. The piece is a `Piece::Block` with the thin corners.
- **slant:** `h < U`. The piece is `Piece::Slant`.

A sweep stops at a slant in whole units:

| Moving | Stops | Face it reports |
|---|---|---|
| down | feet at `U` | slope (`Face::Facet`) |
| uphill | front edge at `u = h` | slope |
| up | the bottom | cube |
| downhill, from behind | the back | cube |
| sideways | the side, only if `h < U` | cube |

The slope reports equal parts down and uphill, so `bears`, `climb`, `fall` and the 50° limit work as on natural slopes.

- **What bears the feet.** `Cells::levels` (`cells.rs:482`) counts every marked voxel under the footprint, and none for feet between voxel planes; `step_up` admits or refuses by its least and most (`step.rs:1086`). A shape counts only if its solid shares volume with the thinnest slab under the feet, one unit high, whatever their height; then as the cube it replaces. So a post beside the feet or a slope below them does not count, and from a slope one steps to a chimney's shoulder. Cubes and natural ground count as today.
- **Zombies** near and far walk by the same step (`sim.rs:1474`, `sim/reduced/walk.rs:227`). The flow field asks the old collider of cubes (`server/src/nav/graph.rs:317`) until `task/hordes-on-facets`. A slant, post or leaf is a cube to it. That a zombie still finds its cell on a slope was a *guess*. Step 1a tried it, and it is wrong: 28 to 30 % of the places on a slope over a loft are taken for the floor under it (452 to 480 of 1,600, each way it can rise). The graph's cell rests on the cube, a layer over feet that stand between two, and `find_cell` (`nav/routes.rs`) looks at their layer and below. Steps are right, near and far; ways would be wrong up there, but nothing that routes is allowed on this ground yet, so it waits for whoever brings routes to it (B-JOONKFKBSZCR7FMO).
- **The feet one sees.** On 45° the box stands 0.30 to 0.35 m clear in the middle. The client already lowers the figure on slopes (`centre_slope_drop`, `capi/src/remotes.rs:395`), and a slant reports as one. *Measured in step 1a* at 60 frames a second, beyond the slope's own rise: 2.0 cm a frame at a ridge, 2.1 on to a flat roof, 4.0 at a hole, which is the easing's cap (`MAX_DROP_SPEED`). So for 2 cm that cap had to halve, on natural slopes too. *As built in step 1c:* the cap is a speed, 1.2 m a second, which is 2 cm a frame at 60 frames a second and 4 cm at 30. What it costs shows where a figure falls on a steep slope: it lands with its body's uphill side, so it is drawn 0.35 m over its place and is down after 0.37 s, at 60 frames a second as at 30 (`a_figure_that_lands_on_a_slope_is_soon_drawn_on_it`).

**Tests**, each made to fail once by the fault it names:
- overlap and sweep of all shapes against exact fractions, all directions, all axes, from inside and out
- a jump under the roof ends at its bottom; walking 1 cm beside a post is free; beside a panel is not on it
- eave to ridge and down at 30 and 1,000 Hz; one block up from the roof is stepped, two are not
- stepping up from every mix of natural ground, cube, slant, post and panel under the footprint, some bearing and some only near
- falling through a 2 × 2 hole, and not through 1 × 1
- near and far zombie, same input: same place, through a drop and a change between the two too; the client's foretelling equals the server's
- the figure's height over a ridge, over a missing block and from slope to flat: no jump over the easing's cap, and from 1c on over 2 cm a frame

## 3. The ray

**Rule.** One walk and one test of a voxel, in `facets/ray.rs`, for `cast_inner` (`:362`) and the ladder's own ray (`climb.rs:609` to `:638`), in the first's `f64`. Let `f = u - y` along the ray: over 0 is in the solid. Each point is held inside its voxel and set exactly on the face it crosses. **A slant's bottom and back are walls.**

| Case | Answer |
|---|---|
| Start, also on a face or an edge | in the voxel that rounding down gives; `f > 0` there: `Inside`, at 0 |
| Comes in by bottom or back, or by another face with `f > 0` | hit there, that face, at the entry; a stay of length 0 counts |
| `f > 0` at the exit, or `f = 0` at the reach before the exit | hit where `f = 0`, the slope |
| Goes out by another side with `f = 0` just there | no hit, also at a reach that ends there: a shorter reach meets nothing that a longer one misses |
| Goes out by bottom or back with `f = 0`, which is only along an edge of the slope | hit there, the slope, at the exit |
| Post, panel | the ray cut by the box; touching is no hit |
| A face at exactly the reach | counts; nothing past it does |
| Several axes cross at once | they step in the order down, -z, -x, +x, +z, up |

The order turned round is the order of the reversed ray, for two axes and for three, so both visit the same voxels. Today both walks go by the axis's number (`ray.rs:435`, `climb.rs:362`). No tie is hidden by rounding: how far along a plane is met is told in multiples of the direction as it was given, by one division of exact numbers, and rounding keeps order. The eyes are first put on a grid of 2^-28 voxels, which moves them by less than anything tells apart. For a direction of whole numbers, as an aim's, the order of the crossings is exact. The ladder's look is in fractions: there two planes met as good as at once may count as met at once, never the other way round.

The hit names the voxel, so digging, damage and save stay as they are. Aim, dig and blows share this ray (*read*); a flying bullet, once there is one, does too.

- **The mark on the aimed block** (`client/src/block_mark.c`) draws the shape. Over a slant its slope lies 0.1 m out, clear of the slates.
- **Zombies:** `each_overlapping_faceted` (`server/src/sim/states.rs`) asks `Cells` voxel by voxel, so what is in the way is beaten.

**Tests.** By hand, in both walks: each line of the table; a joint at `(1, 1)` from `(1.5, 0.5)` to `(0.5, 1.5)` and back; a corner of three planes with all signs; over a ridge; the reach just before, at and after slope and back. Then a million rays and their reverses, a tenth through edges and corners, against a slow reference in exact fractions: on a closed roof no ray passes from loft to sky. The ladder's ray beside a slant.

## 4. Sight and light

**Two answers for a slant.** `ColumnTops`, the flood (`core/src/world/light.rs`) and the sim (`perception.rs:220`, `:360`) take it as a shut voxel. Light floods through faces only, so a closed roof keeps it out, as today's steps do. A post and a panel are open.

**The torch one sees meets the exact slant.** Where the walk of `cone.rs` and `beams.h` finds a shut voxel it asks for its shape. A slant shuts the walk if it comes in or goes out by the bottom or the back, or if `f > 0` where it comes in, where it goes out or where it ends. Else the walk goes on. A cube is shut. That is point 3's rule, at every slant on the way, and there is no other case:
- *What asks* gives its own point: a quad or trim its pixel, put 1/256 out along the true normal; a figure the middle of a bone. So split and joined faces need nothing more, and the second sample behind a coarse face (`beams.h:249`) goes.
- *Nothing leaks:* the way is the true one, and every edge between slants is closed, whichever voxel the walk takes first.
- *Never darker than the sim* (D-DN5S2O3ILYK6OQWP): the picture's shut space is a part of the sim's.
- *Figures:* `clear_to` proves only space without any shut voxel, so it holds as it is; else the bones are walked. A slant made a cube under a still foot raises the box's revision, which already voids the shade (`replica/shade.rs:202`).

**Why not only at the last voxel.** On its way to a roof the walk passes the open halves of other slants. *Counted*, a torch in the yard 1.6 m up; all 3,125 points of the roof's near side are truly in its light:

| Points left dark, the torch from the eave at | 4 m | 8 m | 16 m | Lamp behind a parapet |
|---|---|---|---|---|
| Exact slant all the way | 0 | 0 | 0 | dark, right |
| Exact only where the walk ends | 2,729 | 1,660 | 751 | dark, right |
| The end moved to the open voxel | 3,125 | 3,125 | 3,125 | lit, wrong |

From four places in the loft no point of the closed roof is lit.

**The store.** Beside its bits (75 KB) a box gets a number for each group of 4 × 4 × 4 voxels (9,261 of them, 18 KB) and room for 1,024 groups that hold a slant, three bits a voxel (25 KB). So it holds only what has slants. All 31 boxes, twice in the core and once on the GPU: 4 MB; every voxel's shape would be 21 MB. A house has 20 to 48 such groups (*counted*). That 16 houses are the most in a box is a *guess*, 768 groups. Past 1,024 a slant stays shut, as in the sim, and is logged. The shape comes from the chunk's collision code as the box is laid (`cone.rs:421`, `:478`).

**The slope's own light** from sun and lamps: each corner takes the brightest of the open voxels over and before it, as for a cube. Sun and torch use the true normal, which the terrain takes from an axis face today (`client/src/terrain.c:636`).

**Cost.** One more read where a walk meets a shut voxel, and longer walks over roofs; the mark is in point 9.
**Tests.** The same cases on the CPU and in the shader's check: a sealed loft dark at noon and by a torch at every wall; one block out lights it; a torch on each side of a breach with a blocker before it; a beam that grazes a slope; a block set on, over and before a slope; a parapet between lamp and slope; a lamp at `(-0.5, -0.7)` and a bone at `(0.1, 0.11)` of a +x slant with no course before it: dark; no stripes on a roof lit from the yard; feet on it; the slant under a still foot made a cube; an arm in a wall dark; a full store. The walk against point 3's ray on random rays.

## 5. Drawing the blocks

**Near by, coverage from both sides.** Each block covers a shared side whole, by half, or not at all: a cube whole; a slant's bottom and back whole, its sides half, its front and top not. A face is left out only if the neighbour covers it whole, or both cover the same half. This replaces the test for an opaque neighbour in `shows` (`mesh.rs:507`) and `emit_marked_face` (`mesh/facets.rs:728`).
- Edges shared with natural ground are split where the depth crosses 0, as for cubes today.
- Slants are not slid by the finish, and `pin_corners` (`finish.rs:98`) holds every corner they share. Tone and dirt apply.
- A slope is one quad (`Quad::top`), a cut side one (`Quad::riser`), drawn by the chunk that holds its block.

**From afar: the same faces, joined.** One rule for both far levels. It is on main since 1abc2a63 (D-CBKJF3XGFVBKONXB) and took the place of cubes of one and two metres.
1. Inside a chunk, faces in one plane and of one kind of block are joined to the largest rectangles a scan finds, wherever they lie. A slope joins along its course only. Faces that natural ground crosses, and cut sides, stay as they are.
2. On a chunk's border every corner of every half-metre block is kept. The near mesh has them too, and so has natural ground (`facets.rs:613`, `:1597`).
3. Inside, an edge is split wherever another face's corner lies on it.

So no corner lies in the middle of another face's edge, within a chunk, across a border or between levels, and shared corners are the same whole numbers. No hole, gable or opening is filled or shifted.

**A record for it.** Rectangles alone would be 578 to 640; the splits make them polygons of `n` corners, `n - 2` triangles. So a new form of quad holds four free corners in one plane, each by two numbers of 0 to 16, with their light, in 96 of the 128 bits. It draws two triangles, so a polygon takes half of `n - 2`, rounded up (with today's facets, some 1,480 records). *Counted by the mesher, under even light* (2026-12-30; `from_afar.rs` holds the counts): whole 819 to 1,075, one block out 834 to 1,092, a hole of 4 by 4 815 to 1,062, every second roof block out 1,280 to 1,491.

Light is taken at the corners, and faces join only where it lies in one plane, so a lamp's pool amid a long wall is kept. A slope joins along its course only between slopes that the same light can reach, and a carried light is held inside the course's two ends.

Posts are a box of up to four blocks, its four sides split alike. Leaves are left out from afar, and glass is a cube.

**The solid mesh is never cut short.** `push` used to stop in silence at 6 records a voxel; the bound is now 36 (`MAX_VOXEL_QUADS`, `core/src/world/mesh.rs`). The worst voxel (*read*, worked out by hand):

| Voxel | Records |
|---|---|
| Natural ground: 6 tetrahedra of at most 2, and 6 cut faces of at most 4 | 36 |
| Cube beside natural ground: 6 faces, each with 4 split edges, 6 a face | 36 |
| Slant; post, panel, ladder | fewer than a cube; 12 |
| Joined faces, every edge split at every block: `w + h - 1` for `w × h` blocks | never more than the faces it joins |

So the list holds 36 × 4,096 = 147,456 records, 2.25 MB where it was 384 KB, for each of the two workers, and the page list to match, with one page more for the ladders' tail. When the shared pages are out, such a chunk (2,304) keeps its old mesh and is tried again, as today (`replica.rs:2598`).

| Alternative | Why it loses |
|---|---|
| Cubes of a metre and two, as before 1abc2a63 | Steps and filled holes come back |

**Cost.** 1.8 times the quads the cubes had at 1 m and 7 times at 2 m; the time is in STATE, Evidence.
**Tests.** On random chunks of all shapes, ladders and natural ground: every open edge of the near mesh is met by its neighbour, and in the far mesh by one with the same two ends; both cover the same area; records never pass the table. Chunks full of posts, of panels, and of cubes in every second voxel: all drawn. Two chunks at every pair of levels, all offsets, whole and with holes: the same corners on the border. A picture test: a closed house with white behind it, camera moving, shows no white pixel. The mesher's counts equal the script's.

## 6. Slates and trim

**Where they come from: the house as it was placed.** A worker that meshes a chunk already holds the map square's buildings (`with_built_square`, `core/src/workers.rs:742`). Each has its plan, layout, stretch, look, mirror, turn and place (`buildings/mod.rs:282`).

1. **At content load,** for each plan with trim, each layout and stretch, the client works out all pieces once, in the plan's own frame, by the study's rules (`client/look/dress.mjs` on `trial/study-house`) over the whole house: what is outdoors, openings as rectangles, courses with no joint over a joint.
2. **A piece** is its triangles, the blocks it **hangs on**, the block that **draws** it, and its colour's role. What runs along several blocks is cut to one block a piece; what cannot be cut (a shutter, a beam) hangs on all its blocks.
3. **When a chunk is meshed,** for each building that meets it, each piece whose drawing block lies in the chunk is turned to its place. It is drawn if every block it hangs on is still the word the plan gives there (`sample_voxel`), kind and mode, read from the mesh's volume, never from a chunk generated anew. A pane is known by its role, not by its block; a look whose block for that role no palette has is refused at load. An end face between two pieces of one run is drawn only if the other piece is not. Runs and blocks belong to one placed house, also where two meet in a chunk.

So a hole never grows an eave. Put the block back and its pieces are back. Another block there, or a house built by hand, has no trim (D-NVOJ2FN3W5UURZRF). The server never needs trim: nothing of it is solid, sent, saved or hashed.

**Checked in the code:**

| Question | Answer |
|---|---|
| The square is not built yet | The worker builds it first (`workers.rs:562`), so no mesh appears without its trim |
| A house over a square's border | There is none: placing refuses it, overhang and steps included (`ground.rs:1635`; test at `:3750`). Porch and chimney join that envelope |
| A house over a chunk's border | One chunk draws a piece, whole. The mesh volume reaches one chunk round it (`light.rs:70`), and a piece's blocks lie at most 3 from the one that draws it (*counted*) |
| A chunk of air with only trim in it | Left out today (`workers.rs:729`). The buildings are asked for first; flood and trim run if the chunk draws a piece |

**The pieces,** each hung on the blocks named:

| Trim | Hangs on |
|---|---|
| Slate, soffit, gutter, barge board, side cover | its slant |
| Ridge cap | the two slants under it |
| Elbow; each length of pipe | the wall block behind it; the elbow on the eave's slant too |
| Pane, set back 15 cm | its glass block, whose two faces are then left out of the solid mesh |
| Bar; frame | the two panes; the pane and the wall block beside it |
| Sill, lintel, door frame | the wall block they lie on |
| Shutter | every wall block behind it |
| Porch tin, spar | the wall block at its head |
| Beam, cut into lengths of at most 6 voxels; brace | both posts' tops; its post's top |
| Ledges of the leaf; crown and coping | their panel; their chimney block |

Broken slates end straight, not jagged. Bricks in plaster and stains wait for `task/wall-finish`. Mended slates, tones and shutters come from a hash of the house's place.

**How it is drawn.** Triangles in a form of their own, on pages of their own, first in the terrain pass, since they cover the faces of the blocks they hang on. One takes 128 bits: three corners in 1/64 of a voxel within 4 voxels of the drawing block, that block, one of 64 colours, three bits of tone, its light, one bit for cracks, three for how far off it is drawn, and twelve for the voxel that is judged at: 126 in use. A page's box for the cull grows by 2 m each way for it.
- **The drawing block** is the slant for a slate, else the voxel at the piece's middle, or the nearest in the house's envelope.
- **Cracks.** Slates and panes show them, read at their drawing block in the page's own grid, and ridge caps do not, which lie on two blocks. As with the ground, only the pages of chunks that have cracks pay: `TRIM` with `CRACKS` is a pipeline of its own. What sticks out past its block goes on with the block's lines, mirrored at its sides.
- **What part 2 decides** (its plan, accepted 2026-12-28):
  - *The page header* has no free bit, so it stores its count less one, and one bit says trim. An empty page is refused where pages are made, and one test reads a header in the core's and in the shader's form: 1, the most, trim and not.
  - *Three bits of tone,* 0.79 to 1.20 in 8 steps. A bit for dark slate edges only if the pictures ask for it.
  - *A shader variant of its own* draws trim, with the triangle's true direction for the torch and three vertices. What one more pipeline switch costs a frame is said with the first timing.
  - *The cull:* first a wider box only for sectors that hold trim; all sectors by 2 m only if that is dearer or messier. The count of pages is brought either way.
  - *The porch's railing* is left out.
  - *The first timing* comes with slates, ridge, gutters and boards alone: the street by night, trim on and off, on the same placed houses, with the dressed houses and trim triangles in view. The mark for all trim near by is about 0.7 ms there. Over it the work stops, and the figures go to the lead with what each kind of piece costs and what leaving out small ones beyond a distance would give.
- **Its shading** goes by its own triangle's direction, worked out in the vertex stage from the three corners as a natural facet's is (`terrain.c:224`). The bits of shade are tone alone, this slate lighter than that one, and never say which way a face looks (task/air-and-sun's design, "Where it goes in each shader", at `f03900706`, in review on 2026-12-27).
- **Its light** from sky and lamps is read as the chunk is meshed, at the drawing block; if that is shut, at the next voxel out along the triangle's normal, for a slate the one above, else before it. So it lies in the chunk or one voxel out, where the flood is exact (`light.rs:496`).

- **How far off** (built 2026-12-28; `mesh::trim::Reach`). A piece is drawn as far as its narrow side is some 1.5 pixels wide at 720 lines, or it comes and goes from row to row as one walks: a slate's lip and sides (4 cm) to 15 m, window bars and boards' edges (6 to 7 cm) to 24 m, frames, sills, doorway boards and pipes (10 to 13 cm) to 40 m, lintels, gutters and a chimney's cap (over 20 cm) to 80 m, the rest as far as trim is drawn. Past 24 m a pane changes to a colour with the bars' share of light, which the look names (`pane_afar`), so the bars' going is no jump in brightness. The pieces of one window or doorway take their distance from the one voxel in its middle, which each triangle names (12 bits), so a window changes whole over a chunk's side too. The name reaches 8 voxels down and 7 up on each axis: an opening that goes farther from its middle than that changes in parts at its ends.

**Room.** Static: content load counts each variant in every place on the chunk's grid, each piece with both its ends bare, which no breaking exceeds, and refuses a plan with more than 5,120 triangles in one chunk (the house: 4,478 at most, 3,458 whole) or less than 4.5 m wide or deep with trim (4 m would let four stand in a row at one chunk), or with a piece too long for its corners' bits, as the cap of a chimney over 4 blocks wide. A beam is cut into lengths, so its posts may stand at a deck's ends alone. The house's trim lies beside the map in what a session's mesh jobs read squares from (`SquareSource`). At most 9 such houses can meet a chunk, so a worker's list of 46,080 (0.7 MB) is never too short. The pieces, some 100 KB a variant (*guess*), lie in a block sized at load, with a limit beside the plans' own (`MAX_BUILDING_LIBRARY_BYTES`).

**From afar** (step 2): barge, gutter, soffit, tin, beams and shutters as plain plates; in one chunk, each stretch of a run without a gap is joined by up to four. No slates: the slope has their colour, so the slate block's own colour has to be the slates'. A window is a dark pane there too: today a house past the first ring turns to bare blocks, its roof stepped and its glass light, which shows as one walks up.

*As built* (2026-12-30): a pane has a back as well, since both faces of its glass go. Plates join only under one light. Beside the plates above there are the porch's posts up to the beam, a slate plate to the gutter's front, and the dark band under the barge boards. Left out from afar: door leaves, ladders, slates, ridge caps, lintels, sills, frames, pipes, chimney crowns, the porch's spars and braces. Seen in the pictures and left so: the gutter goes at 80 m, the dark band breaks into dots past 60 m, and a doorway looks open.

| Alternative | Why it loses |
|---|---|
| Read from the blocks that stand | A hole looks like an eave |
| Instances, as the plants have | 659 a house, sorted each frame, with their own light |

**Cost.** 659 pieces looked at in a chunk with the house: under 0.1 ms, a *guess*. All trim near by on a street of slate houses costs 0.43 ms of the GPU by day and 0.45 by night (*measured*, STATE). Before that was built: A street by proportion (*guess*: of 72 houses in a 128 m view 10 near, 62 far): trim 45,000 triangles near and 13,000 far, in 740 pages for the near ones; blocks 23,000 near and 61,000 far, against 43,000 today in all.
**Tests.** Break each block of the house in turn, and random sets: just the pieces that hang on them go, but for end faces; put back, the mesh is the same. All 4 turns, mirrored, over a chunk's corner: every piece drawn by just one chunk. Meshed with its square cold. A chunk edited before joining. A gutter with its middle out, near and far. A chunk of air that draws trim, lit by a lamp 14 voxels off. A crack on both sides of a chunk corner. Nothing over 1 cm into an opening.

## 7. Ridge, posts and doors

- **Ridge:** straight, without the study's sag and its boarded gap (D-DA2WBUOTZJFFS37N): what one sees is what one stands on and breaks.
- **Post:** a column of post blocks from deck to beam.
- **Leaf:** panels in the two columns the plan keeps free for it (`L0`, `L1`, C06), over the doorway's height: 2 × 4 blocks, flat on the wall by the hinge.
- **Porch floor and chimney** are cubes.
- **The deck is 10 blocks wide,** from 2 before the doorway to 6 past it, its posts in its first, sixth and last column. The study's is 9 wide with a post right beside the doorway, where the door's way must be clear one voxel to each side. The pictures' page names this difference for the owner.

**How the plan is checked, in this order.** (1) As today: the reserved cells are empty, with floor under them and an opaque wall behind (`validate/variant.rs:559`, `:615`). (2) The compiler writes the panels, each with its wall as direction. (3) The door walks (`buildings/walk_tests.rs`) run over the finished blocks with `facets::step_actor`, all leaves and posts at once; today they use the old step and one leaf at a time.

Posts and leaves break block by block; what is above stays. Light and sight pass both. For a leaf that is right only while it stands open, against a shut wall. A door that shuts (first-game's `slice/away`) needs an answer of its own; it is not part of this design.

Obstacles as the trees (`DESIGN-obstacles.md`) lose: a store, a save, a wire message and a repair of their own.

**Tests.** Walks between posts and past the leaves with all three bodies, on all variants. A shot 1 cm beside a post passes.

## 8. Content, mods, plans

**A block** says only its shape:

```ts
slate_roof: { opaque: true, emission: 0, solid: true, shape: 'slant', colour: [...], ramp_length: 0, slopes_from: 'any', toughness: {...}, finish: {...} }
```

**A plan** (`content/lib/buildings.ts`) says what it wears, and a look says in which colours:

```ts
trim: { roof: true, windows: 'window', doors: true },                                            // on the plan
trim: { slate: 'slate', mended: 'rust', boards: 'white', pane: 'glass', pane_afar: 'barred', … },        // on a look
```

As built, `windows` names the panes' role and `doors` says whether the doorways in the outer walls get boards: a letter would say no more, as every window has the one role. A porch's roof and a chimney's cap, pots and copings come with any trim. Colours are names in a table `trim_colours` of at most 64. What makes blocks is structural: roles, a panel's side, porch and chimney. Trim and its colours make none, so they are fed as tuning into the full identity, which feeds nothing of buildings today (`content/buildings.rs:541`). A client joining takes the server's content by that (`net/client.rs:531`), so its trim list is made from the server's.

- `roof_role` may name a slant. The compiler gives each slope its direction, through mirror and turn. A pitch other than 1:1 is refused (C09). All looks of a plan must give a role the same shape, as one set of pieces serves them all.
- a door letter names its panel.
- `porch`: `{ door, before, after, posts, height, deck_role, post_role }`. It lies before the one doorway of that letter in the ground storey's outer walls, `before` and `after` columns past it on either side, and 3 voxels deep, for which there is no word. `posts` are its columns with a post at the deck's outer edge, `height` how high they are.
- `chimney`: `{ side, span, shoulder, role }`. It stands on the outside of a gable, in the columns `span`, 2 deep and to 2 over the roof. Gables only for now: under a flat roof the loader refuses it, as no plan needs one there. From `shoulder` up it is a column narrower on each side; at 0 only its foot under the floor is broad, and the whole foot has to keep off the deck.
- Both are cubes and posts, both count in the building's envelope, and a plan without them has the identity it had. C02 refuses a porch's letter that is no door; C10 what cannot stand: a deck past its wall or before another opening, a post within one column of the doorway, a chimney before a window or an opening or where a stretch goes, one on the porch.

**Tests.** Each refusal. All variants of the plan in 4 turns and mirrored: every roof block's uphill side has one a block higher, or the ridge.

## 9. The build

Each step is reviewed before the next. **The shaped house is a plan in a playable set of its own, `trial-slate-house`, until step 2 has passed the far rule and the street's gate.**

0. **The bare street, timed first.** New sets `content/sets/trial-town-street.content.ts` (day) and `trial-town-street-night-lit.content.ts` (midnight, the player's hand set to the flashlight in the set), on `new-ground`, the eye 1.6 m over a road in the map's `town`, timed standing. The day set runs by `harness run frame-unsynced <set>`, the night one like the night horde's (`tools/harness/src/run/frame_run.rs:622`), which proves the flashlight lit. **The walk** is a run of its own beside `FRAME_WALK` (`:654`) on the day set, as a set's camera is measured only once it stands (`content/view.rs:122`): the windowed player walks along the road, `--hold forward`, seen by its own eyes. It fails under 50 m walked inside the measured ticks (`frame_gates::walk`).

   *As built (2026-12-27).* The walk has a set of its own, `trial-town-street-walk`: the same street without the measured viewpoint, as a run whose set has one refuses `--ticks` and `--settle`. The scripted walk begins when the settle ends, in the window and the headless client, or its metres would fall before the measured ticks; so the seats of `frame-build` walk after their settle too. The night run proves the beam by the client's own count of frames a beam was listed in, as the night horde's proof counts zombies drawn lit, and the street has none. The runs are `frame-unsynced trial-town-street`, `town-street-night-lit` and `town-street-walk`. Each fails over terrain 7 ms or frame 14 ms p99, or if the GPU timed none of either (`FrameRun::budget`), by the percentile's upper bound. Another machine's figures are said and judge nothing, and `frame-unsynced` holds no other set to it.
1. **One finished house,** in steps:
   - **1a** shapes, directions in the word, the one check of what is legal, masks, foretelling with the kept word, exact contact, no placing by players.

     *As built (2026-12-27).* `LightVolume::lay` takes the word in 1c, with the mesher that reads the direction from it: until then nothing does, and judging the word costs a mesh job several percent (`chunk::blocks`), which 1c's mark weighs. The chunk store holds the block table, to ask what is legal. The foretelling learns from the palette which blocks have a direction. A set whose ground is not faceted is refused a building with a shape, as content is where a generator lays one. `trial-slate-house` lays its house by a plan of its own with a large weight among the shipped ones. A zombie far from players is where one near a player is, tick for tick, but for two things the reduced tier does on any ground: it is not steered in the air, so a drop of 2.5 m leaves it 0.5 m behind, and it starts from rest when it is taken over (0.1 m). The test holds it to just those.
   - **1b** ray, aim's mark, placing, damage.

     *As built (2026-12-27).*
     - *The ray.* At exactly the reach `f = 0` counts as met, as a face there does, but not where the ray goes out by the slant's side just there. Whether a place is under the slope is asked by comparing how far along with where the ray crosses the slope, so no place is rounded for it. The sides of a post or a panel that lie on its voxel's own go by the voxel's rounding, so nothing passes the seam of two stacked ones; every other side is met only where the ray gets into the box. A ray along a slope is met at the first joint. The ladder's ray that begins on a solid's face now sees nothing, as the aim's did before.
     - *Placing.* A look straight up or down lays a slant rising to +z, and one between two ways along z. A panel without an upright side to go against is refused as `Floating`, a shape that would stand in for whole ground as `Unplaceable`. A client whose content places a shape is refused a world whose ground is not faceted.
     - *The mark* is a box whose top may lean (`build::MarkBox`), so a slant's has a foot 14 cm high at the eave, where the slates' edge will be. The client draws whatever box it is told. Until 1c draws a shape as one, a cube is drawn in its place and would hide the mark, so it shows through it, as under a slope; 1c takes that out again (`aim_faceted`'s `mark_over`).
     - *Damage* needed no code: toughness goes by the block, and what a zombie beats is asked of the exact contact since 1a.
   - **1c** the larger mesh list with its dense chunks, near mesh, the torch's exact slant, the figure's height.

     *As built (2026-12-27).*
     - *What covers a side* is asked in one place, `Cover` (`core/src/world/shape.rs`), by the mesh and by the box a beam walks alike. A post or a panel covers nothing. So a slant beside a hill's buried side seals it only with its back, and a chunk drawn coarse leaves its own wall's face out against a border of fine slants only where they cover the side wholly. Joins without any overlap stay step 2's.
     - *A lamp in a hand* lights a slope from twelve voxels over and before it. Which of them light can come from without passing a shut one the mesher says, by the rule it lights the slope's corners by, in twelve bits of the slope's record that were free (`slope_reach`); the shader skips the others. One mask serves the lower and the upper corners: each takes three of a row's four, and for each the mask is the standing light's own rule, in every arrangement of the voxels that decide it (2^8 · 3^5 a side, both sides, four ways: `a_carried_light_reaches_each_corner_of_a_slope_as_a_standing_one_does`). Of what a standing light also reaches, a carried one leaves out the voxels beside the slopes themselves and, where no slope goes on, the one that stands for it: dimmer there, never brighter.
     - *The light check* judges a slant's slope, and a wall that looks into a slant's open half, for too much light as well as for too little, also where the slant is shut in over it and before it and only a torch reaches it from the side. Several lamps are judged each by its own blend, as the shader draws the brightest of the blends. The pixel says by its quad which way its slant rises, so a ridge is not judged by the slope behind it. The most a pixel may have is the brightest corner that the mesher's rule finds in light the check floods itself. So it catches a shader that takes more than it is told to, a record that says wrong and a mesh that is out of date. It does not catch a fault in the rule itself: the mesh tests do, against a reference of their own. Other surfaces are judged for too little only, as before. What it cannot judge it counts by why: too near an edge, seen edge-on, or showing no voxel that light can be in, which is mostly natural ground whose facet lies in the ground's own voxel. A slope where no slant lies so is none of these but a wrong picture, and so is a fine face with a cube right before it, as a stale mesh would show: the pixel says it is a fine face, and the chunk's marks tell a cube from natural ground, which may fill its shut voxel in part only. It also counts the slopes it judged, and the run `glow-roof`, a player with a glowstick on the loft house's roof at midnight, fails when that is none.
     - *Seen to fail on drawn pixels, once:* no content can lay a slant with its foot against a wall, only a player can. So a scene laid by hand for one run (a wall, slants at its foot, a glowstick held behind it at midnight) was drawn with the twelve bits unheeded in the shader: 467 pixels too bright, by up to 1.87 levels; with them heeded none. What stays is the check, `glow-roof`, which would not show this fault, and `a_carried_lamp_lights_no_slope_through_a_wall`.
     - *A slant's records:* its slope and its cut sides are facets, not `Quad::top` and `Quad::riser`, as natural ground can split their edges. On natural ground's own facets the light still goes by their nearest axis. A natural facet covers a shape's side only where it lies against the whole of it; else the two overlap, and no gap shows. Crossings rounded to 64ths leave the hairlines they left among cubes.
     - *Slants a box has no room for* are counted and told on the state screen, not logged. The most seen in a box is 20 to 48 of its 1,024 groups.
     - *The word in `lay`* made a mesh job 8 to 11 % dearer in the client, which `mesh_job::bench` showed as under 3 %, as sloped ground costs it more elsewhere. So the volume is laid by rows of x, each cut from the chunk's buffers once, and `mesh_job::street` times the jobs a client has. A job is now a fifth cheaper than before shapes.
     - *The slope light's mark was missed and accepted.* On the night street the exact slant costs 0.13 and 0.19 ms of the terrain pass's p99 (two pairs), against the 0.1 ms that was guessed; on the deep ground at night 0.09 ms. The lead accepted it on 2026-12-27: terrain stands at 6.46 and 6.56 ms there under its gate of 7, though the trim is still to come.
     - *Far slants* are held to nothing by the light check: a pixel past the view distance cannot be judged, and the frames from 30 and 60 m have such.
     - *The dark strip on the ground beside walls* is none of this: natural facets blend their light over up to four voxels, with a hand's lamp or without, and did before (B-X5YOHU53PHIWSSTY).
     - *Not even:* a wall at a slope's foot is lit by a lamp in a hand only at its upper corners, so its foot can be drawn darker than the slope before it; and an ordinary face still takes a hand's lamp round a corner's diagonal unasked, as before this task.
   - **1d** trim from the plan, leaf, porch, chimney, the plan's words.
     What makes blocks also has to show, as the squares' price rests on it:
     - *No more ground asked for, up to a width:* tests count the lattice columns a try asks for with and without porch and chimney, of houses that stand both ways. The way out of a porch's door lies a voxel farther out and may ask for one more row, 3 columns, which the squares' lead accepts (2026-12-27). Deck and chimney ask for none more while the cache of a square's making (128 voxels each way) holds all that lies under the house and round it. That is so for the slate house, for the widest that may stand alone (92 by 90, 96 with what is before its walls) and up to 106 a side: at most 3 in all, on the level, up and down steps and on the map's slopes. From 108 on columns are thrown out and asked for again: at most 6 more at 112, 10 at 116, 47 at 120, 85 at 124 and 95 at 128, the widest a plan may be, where a bare house asks for up to 1,319 in all (2026-12-28). The ways of the doors alone are up to 7 more, or 9 fewer. Measured with floors at even heights, as every placement has them, and the chimney on either gable of a ridge along x. A wide house with its ridge along z is not measured: the wide test house is refused at load that way, for its ladder's headroom. If a plan over 106 a side is ever shipped, look at the bare footprint first, as it is what makes such a width dear (`mork-core-2`, 2026-12-28). The shipped plans are at most 32 wide.
     - *The dearest squares:* `map_squares::whole::whole_square` on the reference machine before and after, with today's plans, which should cost the same, and with both words put on every plan for the run. Before: the worst standing 417 to 420 ms, the worst failing 548 to 550 ms (B-OYF7E2E7LV7L2ODN), the 20 dearest of the game's own at most 7.86 ms. The time decides: the game's dearest near 7.9 ms at the slowest median, the worst near 420 and 550 ms, none worse by more than a few percent; over that, the lead hears of it before anything else. Before and after are taken from one base, `task/building-plans` at `29a12cbd8`. Came to 443 ms standing (+2.5 %), 586 failing (+3.6 %) and 7.79 for the game's slowest (+1 %), accepted (STATE, Evidence).
     - *Zombies:* one near a player and a far one get in over a porch and out again, on level ground and on a slope. If `movement` would have to change for it, the lead hears of it first. It did not.

     *What makes blocks, as built (2026-12-28).* Porch and chimney are part of the compiled plan and worked out voxel by voxel from the placed building, so a square keeps nothing new. The deck is `PORCH_DEPTH` = 3 deep and has no word for it; its door's landing is as deep, with up to six steps after it. The deck keeps to the ground rule of a landing, with a margin of one voxel on its open sides; a chimney's ground only has to be within its foundation's reach and unbored. Nobody is set down where a chimney stands, and on a porch it is on the deck. The loft house has a deck 10 wide with posts at 0, 5 and 9, 4 high, where the study's is 9 wide with a post beside the doorway: the pictures' page has to name it.

     *The posts' height, on paper (2026-12-28): 4 blocks, 2.0 m, stays,* and trim lifts the roof off them. In metres over the deck: the eave's underside is at 3.0, about 2.84 with gutter and soffit. The post row's middle is 1.25 out from the wall, the deck's edge 1.5. Posts of 5 blocks would put the tin at 2.8 and more there, so it would lie flat under the eave or not fit. Laid as the study has it on posts of 2.0 (beam right on the posts, slope 1 in 4, edge 0.5 past the deck) the tin's edge is at 2.20, which clears a player of 1.8 on the deck but not on a first step *up* from it, where the head is at 2.3; and the beam, from 2.0 to 2.17, goes through that head and the eye at 2.1. Of 74 porches on the generated ground 35 are level, 31 have steps down and 8 one up. So in part 2 the tin's underside goes from 2.70 at the wall to 2.38 at an edge 0.1 past the deck (slope 1 in 5), 2.45 over the posts; the beam hangs right under it, from 2.28 up, on short trim posts that go on from the blocks. Then a head on the deck has 0.48 under the beam, and one on a step up 0.08 under the tin's edge, while the beam is 2 cm into its top and clear of the eye. The pictures have to show it.

     *A square's room.* The lists of a square get fixed room (client-squares, step 3), and a push past it ends the program. Whoever makes `place_buildings` place more than `max_buildings` and `MAX_LONE` allow, or gives a plan more outside doors than `most_entrances` says, changes `Room::of` with it. Porch and chimney do neither: a porch lies at a door the plan already had. `what_stands_in_a_square_with_porches_and_chimneys_is_within_its_room` holds real squares of the trial's set to it.

   **The owner's gate:** the loft house alone on the new ground, in the client, by noon and by torch. They walk in, climb to the roof, break blocks and put them back, and see another body do it.
2. **From afar.** *Built and reviewed, 2026-12-30 (sections 5 and 6, STATE).* The joined mesh with its new quad, the seam test at all pairs of levels, the far trim. The house at 30, 60 and 120 m, whole, with holes, and with a lamp on its wall. Then the street again, dressed. Then the shipped plans may take the roof.
   - **Before shipped plans take porches,** settle whether a house goes without one where it does not fit; until then there is no such rule. Counted with a porch and a chimney on every plan (STATE, Evidence): farms lose 7.0 % of their houses and squares without a settlement 5.4 %, over the mark of 1 in 20; villages 2.6 % and towns 1.0 %, under it. A town's cap on its buildings hides some: later plots fill in for those given up.
     - *And in time:* with both words on every shipped plan the game's slowest square takes 8.98 ms at the median and its 20 dearest 7.71, against 7.79 and 6.22 to 6.25 without (2026-12-28), as more spots are tried.
     - *Count the houses again then, with the words each plan really gets.* In that run five of the dearest squares lost 15 to 21 % of their houses, more than the count above. The run gives every plan the same deck, past its wall's end or before another door too, which a load would refuse, so neither figure is that of real plans.
   - **The dressed street's before and after are of the same placed houses,** with trim, porch and chimney drawn or not. A plan that gets a porch changes which houses stand where, so a street from before it is another street.
3. **Zombies.** A horde on the house, with `task/hordes-on-facets`.
4. **The other plans,** after the owner's word on rooms, stairs and exits.

**The gates**, on the reference machine: terrain 7 ms p99 and frame 14 ms p99 of GPU time, in all three street runs. If one is missed, work stops and the figures go to the owner, by part.

**The marks.** Each compares a build with its parent, taken in turn A B B A; a difference counts if both pairs show it.

| What | Work | Read from | Samples | Mark |
|---|---|---|---|---|
| Trim in the street | the three runs, trim on and off | GPU time of the terrain pass, and of trim's pages | 4 visits, 1,200 frames each | terrain under its gate; the rest is written down |
| Slope light | `trial-new-ground-d256-night-lit` and the night street, the exact slant on and off | terrain and crowd passes, p99; groups in the fullest box | the same | 0.1 ms, a *guess*; came to 0.13 and 0.19, accepted |
| 256 zombies, half on roofs and in lofts | a new bench beside the facet body's | a tick's step part, p99 | 3 runs of 1,000 ticks | 1.3 ms |
| The same on ground without shapes | the facet body's bench | the same | the same | 3 % over the parent |
| A player's step; 12 replayed | the loft house, eave to ridge | per call, p99 | 10,000 | 50 µs; 500 µs |
| A house chunk's mesh job | the loft house on a chunk corner, trim on and off, near and far | `mesh_job::bench`, and the client's own time a job, as the bench leaves part out (`workers.rs:711`) | 1,000 | 1.5 × without trim |
| The same on ground without shapes, for the word in `lay` and the coverage (set 2026-12-27, before 1c) | the mesh jobs `mesh_job::bench` has today, near; `mesh_job::street`; the client's own on `town-street-walk` | the same | 1,000 | 3 % over the parent |
| The loft house's near job in 1c, for the shapes in place of cubes (the same day) | each chunk of the loft house that holds slants, without trim (the one with the most faces is another chunk once shapes are drawn) | the same | 1,000 | 1.5 × the parent, which draws them as cubes |
| The figure's height (the same day) | feet over the loft house's hole, ridge and eave at 60 fps | the most it moves in a frame beyond the slope's own rise | the test's ways | 2 cm |
| A break | the same house: one block at a chunk corner; then 40 in a second | frames from the (last) edit's arrival until every visible mesh it made due is published, trim too; jobs run, jobs open, tries that found no page | 100; 10 bursts | one: 8 frames, a *guess*; the burst is written down |
| The same, centre chunk only | the same | `viewer.edit_drawn` as it is (`server/tests/world.rs:1127`), to compare with before | 100 | 4 frames, today's limit |

**Risks:**
- *The street misses a gate.* The far mesh is the likeliest: 61,000 quads where today's 2 m cubes take a seventh. Rooms left out beyond 48 m saved 0.3 to 0.5 ms (L-DGMFRUBAOGZIK6KN).
- *Trim costs more a triangle than in the trial,* as each is a strip with an empty second triangle (`terrain.c:168`). Then its pages draw three vertices.
- *Porch and chimney crowd the map.* The mark is 1 house in 20 lost; the count and what is open are in step 2.

## Questions for the owner

1. **The open door.** Your pictures show it outside, at a slant. This design makes the leaf of blocks that lie along the grid, so it can only lie flat or square. That is a consequence of this design, not an impossibility. *Recommended:* flat against the wall inside, where the plans keep room.
