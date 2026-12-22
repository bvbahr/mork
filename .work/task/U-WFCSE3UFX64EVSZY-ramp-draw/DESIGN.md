# Design: how sloped ground is drawn

## Problem

The model on main (`core/src/world/slope.rs`) gives a flat cell four corner rises, 0 to 64, and a diagonal. The terrain can draw only squares on the voxel lattice, its quad has two bits left once the ladders join, and the reference machine's GPU pays for each quad slot it is given (L-GD2FKL5WRNUN7H5R). The encoding has to carry the slope without more slots or more words, leave room for stair blocks, and leave a later look a place for its normals, so that it is done once.

## The encoding: rises packed in the quad, three words kept

A slope's four rises need 28 bits. They fit because two things the quad says today say nothing: every quad is one cell wide, so its size is its level's, and its corner is its voxel plus the side its face is on.

| Word | Bits | Hold |
|---|---|---|
| 0 | 0-11 | the voxel, x, y, z, 4 bits each (a coarse quad: its cell's low voxel) |
| | 12-22 | the block, 11 bits, as wide as step 2's voxel word |
| | 23-30 | each corner's occlusion, 2 bits each |
| | 31 | `ANTI`: a sloped top is split along (0,1)-(1,0); else 0 |
| 1 | 0-27 | the field: what it holds depends on bit 31 |
| | 28-30 | the facing, 0 to 5, always a true one |
| | 31 | `SLOPED`: the field is four rises |
| 2 | 0-31 | each corner's light, a byte each |

| The field | Bits | Hold |
|---|---|---|
| `SLOPED` | 0-27 | corner k's rise in 64ths, 7 bits each, by the quad's own corner order: the model's rises in the order 0, 1, 3, 2 |
| else | 0-1 | the level, 0 to 2 |
| | 2 | the ladder's tag |
| | 3-5 | the rungs' axis, joined low, joined high |
| | 6-12 | reserved for stair pieces: B-M2JZ2DIJE4SPQOWB's seven bits |
| | 13-27 | free |

**The field is a tagged union, and is read only as one.** Ordinary rises set the bit that is a ladder's tag elsewhere. So the core reads the field through one answer that is a face, a ladder or a slope, and the shader drops the level inside its one branch on `SLOPED`. Its ladders' pipeline reads no slope at all, since no page of ladders holds one, which `page_header` asserts. `is_ladder`, `paged` and `page_header` go through it.

**What navigation reserved.** The slice flow gave its claim up to stair blocks. A quad is sloped or a stair piece, never both, so a top whose edge a stair splits must stay square. The model gives that if it takes a stair's neighbours as hard ground.

**The page header does not change.** Only what sets a facing's bit does (The culler).

**No varying is added.** The flat `v_block` holds the block in bits 0-15 and the level in 16-17, always masked. For a slope it also says whether the triangle is an interior (Light) and the parity of its voxel along each axis. The ladders' bits stay at 24-27. The flat `v_face` holds an interior's shade in the bits above its facing (Shading), so a reader of either masks. The strip's two triangles end on different vertices, so each has flat bits of its own.

### Two shapes are sloped

- **A top** (facing +y): the ground cell's top face with its corners lifted.
- **A riser** (a side facing): the strip between a cell's flat top and its lifted edge. Its two lower corners have rise 0 and its two upper ones the edge's rises.

**Both are of the air voxel over the ground, in which the slope lies whole, and are drawn by the chunk that holds that voxel.** Their block is the ground's. A corner lies at `voxel.y + rise[k] / 64`, and across as its facing says. The fraction is a power of two, so two chunks that share a corner round to one point.

A riser is a quad of its own, and no side face is ever stretched. A side lifted from `y` to `y + 2` would pass the vertex its neighbours have at `y + 1`: the T-junction that task/terrain-pinholes removed.

The strip is split along the quad's corners 0-2, which is the model's `Main`. `ANTI` turns the corner order by one. A ladder's panel lies on the far side of its own voxel, so under `LADDERS` the vertex stage takes the opposite side for a panel.

### What the mesher draws

| Face | Rule |
|---|---|
| top of a ground cell | left out where this chunk draws the slope over it; else flat, as today. So a chunk's topmost layer is always flat |
| sloped top | in each air voxel of this chunk with a slope under it, the ground of the chunk below included |
| side | as today, but left out where a slope this chunk draws meets it with both corners at 64, which hides all of it. One a slope hides in part is drawn whole |
| riser | on each lifted edge, unless this chunk draws the same two rises across it, or the voxel across it is **opaque** |

**What hides a riser is what hides any face.** An opaque cube does. A ladder or a cube that can be entered does not: seen from inside, its own face is culled, and the slope's side would stand open. A solid cube light passes gets a riser nobody sees, as stone against it has a face today. An opaque cube that can be entered would show the world open from inside, but it does so with every face of flat ground today: content has none, and refusing it is content's matter, not the slope's.

**Each chunk draws only inside its own volume, so nothing has to know a neighbour's level.** Had the ground's chunk drawn the slope, a top-layer one would lie in the chunk above, and where that is coarse a riser and a coarse cell's side could cover one area at one depth. As it is, a coarse chunk above draws its cells over the flat tops below, as today. No level reaches the mesh job, and an edit or a level change re-meshes what it does today. The price is a flat top left under each slope on a chunk's floor. Two rules follow:
- Where all three rises of a floor slope's triangle are 0 it would share its plane with that top. The vertex stage lays the triangle's own corner on the diagonal, so only the flat top shows. Along any other zero edge the depth buffer tells the two apart within a few centimetres, a pixel or two at the farthest fine chunk by estimate, and there they differ only by the shade of a shallow tilt.
- `has_faces` counts a slope on the floor, as a chunk with no block of its own may now draw one.

### Merging

None, on slopes as on flat ground: a merged edge passes its neighbours' vertices, and the light differs from corner to corner. It would save at most 2.3 %.

## The count

Throwaway count, 2026-12-22, on generated ground of the base set: three seeds, each view's whole square of chunks at its real levels, every natural block given the run. `Listed` is the runs the facing mask lets through for an eye on the ground, all round, with no frustum. Rejection was fixed first: listed runs growing by more than about 60 % at the measured view, or 4 % at the shipped one, would spend what terrain has left (2.65 and 0.28 ms).

| Run 5, against today | Measured view | Shipped view |
|---|---|---|
| quads | -2.8 to -3.3 % | -3.6 to -3.9 % |
| pages | -2.0 to -2.5 % | -2.7 to -2.9 % |
| listed runs | -0.6 to +2.2 % | -0.7 to +1.2 % |
| most quads in one fine chunk | 1586, was 1610 | the same |

Runs of 1, 3 and 15 give the same within 0.6 points. For seed 5 at the shipped view, run 5:

| Of 1,372,158 quads today | |
|---|---|
| tops that become sloped ones, of 201,750 | 150,083 |
| sloped tops on a chunk's floor, the flat one kept | +3,849 |
| chunks that draw nothing today and would | 7 of 10,969 |
| sides left out | -142,836 |
| risers inside a chunk, at chunk sides | +71,409, +18,787 |

**Slopes cost no slots.** The sides they hide pay for the risers. The listed runs do not fall with the quads because a run that holds a slope is also listed for the ways it tilts. What is left is arithmetic in the vertex stage, which every quad pays for, sloped or not, and the fragment work on sloped pixels. The reference machine judges both: the first cost 5 % of the terrain until the slope's part stood in one branch.

## Shading

- **The normal, now.** An interior takes its triangle's own normal, from its rises and in the vertex stage, which hands on the finished shade. Derivatives in the fragment stage would do, but are inexact at a triangle's edge. Content's shade by facing becomes the sum over the axes of the normal's square times that side's factor. Every other pixel keeps today's factor exactly. Without this a hillside would have one flat colour and its shape would not show.
- **The normal, later.** The look study shades by a slope smoothed over the columns around, which no triangle gives. That is a corner's own value, and takes **a fourth word**, a byte a corner. The first three words keep their bits. The quad's stride, the page's bytes, the storage limit and every upload change: a third more, 11.3 MB in the session block and again on the GPU at the shipped view's 44,248 pages. It costs no slots, and nothing reads it now.
- **What a scalar can carry of it.** Today's shade is one for the triangle, so flat bits carry it. A smoothed one varies, and the vertex stage would fold the shade into the scalar the occlusion rides in, as a vector across the stage costs about 0.5 ms (L-Q3SNOLQFDSZW5XB5). The normal is gone after that. One more scalar, the steepness, still lets a fragment pick turf or earth by a threshold. A choice by direction, as moss on the north side, or a texture laid by the smoothed normal, would need the vector, the triangle's own normal, or to be made at the corners.
- **Corner shade.** Occlusion is what stands over the surface where the corner is. A corner lifted the whole way takes that of the layer above, where the raised block beside it is floor and no wall, unless the voxel over its cell there is shut; any other corner takes today's.
- **Material, now.** The block names the pair, turf and earth, and the triangle's own steepness picks between them. No bit is spent.

## Light

**A pixel of terrain is an interior or on the lattice.** On the lattice are all faces of today, risers, and a sloped top's triangle whose three rises are all 0 or all 64. They are lit as today, from the voxel in front: for a triangle at 64 that is the voxel above, as for the raised top it continues. Every other triangle of a sloped top is an interior: its points lie inside one open voxel, and are lit from there. The vertex stage has all four rises, so it decides, and says so in the triangle's flat bit.

| | An interior | On the lattice |
|---|---|---|
| beams | end at the point itself, with no nudge | a 256th out of the face |
| carried light | the layer of its own voxel, nine reads a light | the layer in front, nine reads a light |
| the check | `Surface::Slope`: in the point's own voxel | as a fine face |

- **The voxel is told, not found.** Rounding would put a point near a side or the ceiling in the next voxel. The three parity bits name the voxel, as `ODD_ACROSS` does for a ladder's, and the point is held inside it, moving by no more than its rounding.
- **Baked light** is today's: the brightest open voxel round the corner in the slope's own layer. A corner lifted the whole way also takes the layer above, where the voxel over its cell there is open. It adds that and never replaces its own, so every blend is at least as bright as the voxel the slope lies in (D-DN5S2O3ILYK6OQWP), and a triangle at 64 as the one above it.
- **A riser** is lit as a side face, by the voxel across the edge.
- **Carried light meets the raised top's layer in a step** of at most one level. Blending the two layers would hide it and read eighteen, against a terrain p99 already at its budget with seven carriers (D-POPK6KKQKG2YHS3Z), so it is held back unless the owner sees the line.
- **The check skips no interior.** It walks to the point as it is, as for an actor. Within a 1024th of a voxel's side, where rounding leaves the voxel in question, it holds the pixel to the least lit open one of those it may be, a tenth of the band it skips on flat ground today. A picture wrong inside that band alone passes the check, so the light's own test covers it.

## The culler

- **Boxes stay as they are.** A slope lies in the volume of the chunk that draws it, so its own box and its sector's hold it.
- **Facings.** A slope can be seen from under its chunk's floor, from the side it falls toward. A run that holds one sets +y **and each side facing either of its triangles tilts toward**. The eye is then in front of a listed facing whenever it is in front of the triangle, so `facing_eye` stays as it is. `page_header` asks the quad for its facings instead of its face.

## Bounds

| | Today | With slopes | Why it is enough |
|---|---|---|---|
| `MAX_QUADS` | 24,576 | unchanged | an air voxel draws nothing today, and a slope in it at most five quads of its six |
| `MAX_PAGES_PER_MESH`, page scratch | 385 | unchanged | follows |
| a worker's slopes | none | 20 KiB | one `Option<Slope>` an air voxel, made once; its 5 bytes are asserted |
| the derivation's columns | none | 31 × 31 of them on the worker's stack | the size is asserted, and the stack is the worker's to hold |
| `mesh_pages_per_column` | 72, 21, 13 | unchanged | the count falls |

- **The longest run stays 15.** The mesh works out slopes for its own voxels only, so its sides need nothing past a chunk, and `SIDE_TRIM`'s present reason goes. The cell stays reserved for the smoothed normal, which reads the rises one cell out. The constant is renamed `NORMAL_RING`, and its text says this.
- **The run drawn** is the smaller of the block's or mark's and the server's cap, which the replica puts into the mesh job.
- **Work.** Only an air voxel over ground with a run is worked out, so shipped content pays two reads a top. A sloping cell reads 121 columns at the cap of 5 and walks them five times: about 186,000 visits for 256 such tops, against the light flood's 110,592 voxels. At 15 it is eight times that. Sharing a window between cells is the remedy if `mesh_job::bench` shows the need.

## Unknown ground and the seams

The mesh reads block and mode from the job's 27 source slots through a `Ground` of its own, and an absent slot is `None`. The light volume shows an absent chunk as air and cannot be asked.

**Unknown is settled by corner, not by cell.** A corner that needs ground that is not held is drawn at 0, for every cell that touches it. Squaring whole cells would leave a sloped cell standing beside a squared one for as long as the chunk is absent, with a fractional edge between them. A corner reads the columns within a run of itself, and every chunk that touches the corner has all of those in its 27, so all of them answer alike. The model gains this answer beside `Ramps::slope`, from the same derivation; movement keeps `Unknown`.

Two invariants follow, and they are proved apart:

| | What holds | Why |
|---|---|---|
| **One snapshot**: every fine mesh made from the same held chunks | each corner has one rise; a riser that shows ends on lattice points; no T-junction | the cells at a corner agree, so a riser shows only at a drop or beside what can be entered, where the model gives 0 or 64 |
| **Mixed**: meshes of different age | no hole that flat ground does not have; a hairline is possible | each draws its own risers at its sides whatever is across, so the higher of two edges is closed, crossing ones too. But a fractional end may meet another mesh's vertical edge between its vertices |

**How long mixed lasts.** An edit, an arrival or a refusal marks the chunk and its 26 neighbours due at once, so it ends when the last of those meshes is swapped in, as the light of an edit does. It is longer only while a chunk waits for a neighbour on its way or for a predicted edit to be laid, or while the page pool is out, which is a defect of the budgets. Letting a chunk go marks nobody today, so a later re-mesh of one neighbour alone would leave the pair mixed for good. So **a held neighbour whose mesh holds a slope becomes due when a chunk is let go**, and one whose mesh was then being made is asked when it completes. Shipped content has none, and coarse meshes neither.

| Across the side | |
|---|---|
| fine | the invariants above |
| coarse, or changing level | no hole: its cells hold every voxel it has, and leave out a face only where this chunk's voxels hide all of it; what a slope stands above that, its riser closes |
| not held | the corners at the side are 0 |
| above or below, of any level | each draws in its own volume; between them lie flat tops, as today |

Where fine meets coarse, a fine vertex already lies inside coarse edges two and four voxels long, slopes or none (task/terrain-pinholes left those specks to the backlog). A riser's fractional end there is one more of that kind, and the evidence counts them.

A block taken away across a side leaves open what it hid until this chunk is meshed anew, as for flat faces today. So does a chunk that arrives over one meshed before it: ground not held is taken for opaque below the column's top, so the lower chunk has left out its flat top there, and a floor slope's collapsed triangle shows that gap until the lower mesh is swapped, as flat ground does today.

**If distant ground sloped too:** coarse tops would carry rises, scaled by their cell, with the two level bits found by keeping a coarse rise in 32nds. The page header and the culler's rule would hold.

## Alternatives considered

| | Bytes a quad | Slots at the shipped view | Why it lost |
|---|---|---|---|
| **Rises in the quad (chosen)** | 12 | -3.6 to -3.9 % | |
| Rises in a buffer a chunk | 12, and 4 a sloped cell | the same | ground under ground makes a chunk no single height field, so it needs an entry a cell, and with it a pool, a capacity and a way to fail |
| Two triangles as two quads | 12 | +2.8 to +7.6 % | loses on what the old GPU charges for, and still has nowhere to put the heights |
| A fourth word for the rises | 16 | the same | the three hold everything, and the fourth is the later normals' place |

- **The ground's chunk draws its slope**: no flat top is left under it, but every box grows by a voxel, the bounds grow by four quads a column, and the chunk above must be asked its level or overlapped. A square top layer under a coarse chunk was the fallback: the level of the chunk above in the mesh job, and a chunk re-meshed whenever the one above it changes between fine and coarse.
- **Working a chunk square whenever a neighbour is missing** is simpler, but squares ground for a chunk no slope reads.

## Tests

In `world/mesh.rs` where no place is named.

| Test | What breaks it |
|---|---|
| `a_quad_keeps_what_it_was_made_of`, for a top, a riser, a ladder and a coarse quad | either side's layout moving alone |
| `an_ordinary_quad_decodes_to_what_it_did`: vertices, facing, block, level, rungs, joins, parity, occlusion and light of a fine, a coarse and a ladder mesh, through the shader's copy, against a digest taken before the layout moved | a picture changed by the new bits |
| `every_rise_stays_a_slope`: rises with each bit set, bit 2 above all, through `paged`, `page_header` and the shader's copy | a slope read as a ladder or a level |
| `the_copies_stand_for_the_shaders_as_they_are_written`, with the lines that lift, turn, collapse, hold and nudge | the shader placing or lighting a corner its own way |
| `a_sloped_top_is_drawn_at_the_model_s_corners`, both diagonals | a corner order or diagonal swapped |
| `a_riser_is_hidden_by_what_is_opaque_alone`: an enterable cube, a ladder and an opaque cube over a drop | a side open to an eye in a legal place |
| `sloped_ground_leaves_no_edge_open`: every point of every edge is covered and no vertex that shows lies inside a drawn edge, across chunk sides, a corner of four chunks and a floor, at runs of 1, 5 and 15, and with each neighbour absent in turn | a missing riser, a side left out wrongly, a T-junction |
| `missing_ground_at_one_end_keeps_the_raised_side_whole`: a raised neighbour touches both ends of an edge and missing ground holds one of them down, so it goes from 64 to 0, with no riser against the opaque block | a side left out by its cell, not by its corners |
| `a_corner_is_one_height_from_every_job`: one corner worked out by jobs centred on each chunk that touches it, below zero and across a floor too | a corner read by its place in the job |
| `meshes_of_two_ages_leave_no_hole`: fractional ends that show, and old and new edges that cross | coverage argued from lattice ends |
| `a_slope_meets_a_chunk_of_any_level`, beside, above, below and across a corner: no hole, no two quads of one facing over one area | a riser and a coarse side in one place |
| `an_empty_chunk_draws_the_slope_on_its_floor`, its flat triangle collapsed | `has_faces` by blocks alone; a shared plane |
| `a_marked_edge_beside_an_absent_neighbour_stays_down`, and one that no missing chunk touches, which slopes (`workers.rs`) | `NO_SLOT` read as air |
| `letting_a_chunk_go_makes_its_sloped_neighbours_due` (`replica.rs`) | a pair left mixed |
| `a_slope_is_no_darker_than_the_sim_where_it_lies`, baked, carried and by beam, over both triangles, at .998 and, inside the check's margin, at .9995 under a shut and under a darker voxel, by a beam that grazes an opaque corner, and at three rises of 0 and of 64. It asks the sim directly, with no margin of the check's | the half-voxel step; a nudge on an interior |
| `a_slope_s_pixel_is_judged_in_the_voxel_it_lies_in`, up to its sides (`replica/check.rs`) | a slope judged as a wall, or skipped |
| `a_run_says_every_way_its_slopes_tilt`: a triangle that faces a random eye has a listed facing (`session.rs`) | the mask from the face alone |
| `a_floor_slope_is_seen_at_a_frustum_s_and_a_sector_s_edge` (`terrain_cull_test.c`), and each sloped vertex lies in its chunk's box | a slope drawn outside its volume |
| `ramps_and_a_checkerboard_mesh_within_the_capacity` | the bound |
| `marked_ground_meshes_square_while_the_gate_is_closed`: `On` marks on the ground and on the raised block, through the mesh job; with step 2's `a_chunk_meshes_the_same_whatever_its_marks`, which stays | play changing before the slice's step 6 |

The Agreements rows: `mesh.rs` ↔ `terrain.c` keeps its two tests and gains the decoding ones. A new row: `core/src/session.rs` (`page_header`) and `world/slope.rs` (`RISE_ONE`) ↔ `client/src/terrain_cull.c`, held by the two culler tests.

## Order of work

Each commit builds and passes. Commits 1, 3 and 4 need nothing of step 2 (task/ramp-modes), though they meet it in `session.rs` and `replica/check.rs`.

1. The quad's new layout with nothing sloped, `Quad` and shader together, read through the tagged accessors on both sides. The digest of the old decoding is taken first. The picture is unchanged.
2. **Withdrawn**: the higher boxes, which nothing needs.
3. The interior's light: beams, carried light and the check, with the flat bits.
4. The sloped forms: `Quad`'s top and riser, the vertex stage's lift, turn and collapse, the normal's shade, `page_header`'s facings. Tested on quads made by hand.
5. *After step 2 merges:* the mesh job's `Ground` over its slots, the cap, the model's answer by corner, the let-go rule, and the unknown-ground tests.
6. The mesher draws tops, risers and hidden sides; the crack, seam and light tests; `NORMAL_RING`. What the job derives a slope with is the cap in it, and nothing on coarse levels.
7. The evidence: `scenarios` against main with shipped content, one run on sloped ground, and the clear-pixel count of task/terrain-pinholes at the level borders, sloped against square.

**The gate stays one constant.** While `RAMPS_OPEN` is false the replica gives every mesh job a cap of 0, so marks slope no more than content does. Fixtures give the mesher a cap themselves. There is no cargo feature: a release could be built with it.

**The run on sloped ground** is taken from a commit on a branch of its own that opens the gate and never merges, named by its hash in the evidence. Actors in it still walk on steps, so it measures the drawing and shows nobody play.

## Risks & open questions

- The arithmetic on the reference machine is a forecast until commit 7. If the slope's fragment work shows, the shade moves to the vertex stage as a flat triangle's.
- The count has no frustum and three places. A view along a ridge may list more tilted runs than an all-round one.
- The triangle's own normal shows facets on ground that bends. The fourth word is the remedy, and the look decides whether it is wanted.
- The step of one level in carried light at a slope's top.
- For the owner, already on the look study's sheet: whether distant ground may keep its steps.
