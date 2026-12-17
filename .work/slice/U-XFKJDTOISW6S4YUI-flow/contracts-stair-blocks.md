# Stair blocks: the contracts shared with slice/ramps (draft)

Flow's step 3a opens with these (PLAN.md 3a; DESIGN.md, Stair blocks, Shared with ramps). Ramps (U-QK36SQWLGL4C4XC2)
changes the same block record, collider and quad, so each side says yes or no to the forms below before either
implements its part.

Ramps' model is read from the unmerged branch `origin/task/ramps-model` at 3756f743, held by the owner (2026-12-16,
per that branch's task STATE). Claims marked (branch) were checked there with `git show`: the block fields
`ramp_length` and `slopes_from` in `core/src/content/blocks.rs`; `MorkBlock` gaining `ramp_length` and `own_slopes`
(`core/src/world/block.rs`); and `core/src/world/slope.rs`'s `Ground` trait, `Ramps::support` (any solid voxel is
ground), `RISE_ONE` (64ths of a voxel) and `HEIGHT_ONE` (4096ths). Nothing else here depends on that branch.

## 1. Shape in content, expanded at load

Fixes:
- **The field.** A block entry gains a required `shape`, `cube` or `stair`.
- **The expansion.** A stair entry expands at load into four palette entries, its key with a fixed facing suffix
  (`_pz`, `_px`, `_nz`, `_nx`). The facing is the id, so the world, the codecs, the save and the protocol keep one id
  per voxel.
- **Numbering.** The expanded palette is numbered as authored blocks are, by bytewise key order
  (D-KXNRJ3JUHPPXMNEZ). Validation counts it against the 63 non-air ids (`MORK_BLOCK_KINDS` is 64, air included),
  after expansion, so a stair costs four.
- **Facing.** Facing k is k quarter turns of yaw (0 faces +z, 1 faces +x, as `core/src/movement.rs#heading_radians`),
  the direction a walker climbing it faces. Building work later takes a placed stair's facing by rounding the look's
  yaw.
- **Identity.** Each id's shape and facing (`MorkBlock.shape`, contract 4) is fed to the structural identity beside
  its name and opacity (`core/src/content/blocks.rs#Structural`).
- **Validation.** Refused: a stair that is opaque, not solid, or outside fixtures before 3c; an expanded key that
  collides with an authored one.

Why:
- Four ids need no per-voxel channel, which mork has none of (ramps' DESIGN, Storing ramp modes).
- Names alone do not identify geometry. Four authored cubes carrying the suffixes would give the same names, so
  peers could accept one identity and collide differently.
- Shape thus joins opacity as structural, which amends D-4LRBHAGACUTIZZP6 ("only opacity is structural").

Who needs it: flow needs all of it (3a). Ramps needs only that a shape is in the id and never in its mode channel,
and one rule where both fields meet: a stair with a nonzero `ramp_length` is refused.

Shared form: the `shape` field and the expansion are flow's. Ramps' fields stay as on its branch (branch). Both
slices edit `core/src/content/blocks.rs`, a source of the structural schema and protocol digests, so whichever
merges second re-pins them.

## 2. Collider: shapes, rests and unknown terrain

Fixes, the shapes:
- `Solids::solid` (`core/src/movement.rs#Solids`) becomes a shape answer: empty, full, or a stair of a facing.
- In voxel units, a full voxel is one box. A stair is a lower box over the whole footprint to half height, and an
  upper box from half height to the top over the half its facing points to.
- Slides stop at the nearest box face. `overlaps`, `jump_clears_step` and the clearance test of `stand` read the same
  boxes.
- Every edge lies on a half-voxel grid, exact in f32. A stair reads nothing past its own voxel, so it adds nothing to
  ramps' read radius.

Fixes, the rest query. Movement gains one query, which the walk's lifts, `stand`, the fall's landing and navigation's
anchors all use. Its inputs are a footprint and a height interval [low, high], set by the caller:
- the walk's lift: from the feet to the feet plus step_height;
- the fall: the Y slide's swept span;
- `stand`: the column search's current window, as its descending loop holds it today;
- navigation: one window a level, below the previous rest less the clearance.

It answers the highest height h in the interval such that:
- h is a box top under the footprint, or a ground-surface height there (ramps);
- the box stood at h, the actor's height tall, overlaps no box and lies wholly above the ground surface over the
  footprint (its clearance).

A ceiling or an upper storey cannot win, as it lies above `high` or fails the clearance. If any voxel it needs is
unknown, the answer is Unknown: never a lower rest found past it, and never open ground.

Fixes, unknown terrain:
- Prediction keeps its two cases (`core/src/predict.rs#ReplicaTerrain`, `core/src/predict/view.rs#Overlaid`). The
  world's edge answers full. Unready answers full and records the gap that makes the replay give up.
- Shapes are read through that same `collision` path: a `Block` id's shape comes from the table, and an overlay entry
  applies only over a held block. They never come from the table around it. The same holds for ramps' ground query.
- The server's unheld voxel stays full.
- Test: a replay walking up a staircase into an unready chunk records the gap and gives up, with and without
  predicted overlay entries beside it.

Why:
- One movement for every actor (D-BN5TKHGKJBAZO7PI), and navigation reads movement's own collider (`Collider`; flow
  DESIGN, Cells and transitions). So a voxel's geometry has one source and a rest one definition.
- A plain "higher of box tops and surface" lets a ceiling win over the floor, and says nothing of what is unknown.

Who needs it: flow needs the boxes and the rest query (3a), and navigation's half-layer rests in 3c. Ramps needs the
rest query's definition, and the rule that keeps its ground query from contradicting the boxes.

Shared form:
- **The solid base.** A sloped ground voxel keeps its block's shape and collides as that box from below and
  sideways. The slope is an added surface above the voxel's top, in the voxel over it, which `Solids` calls empty.
- **Shaped voxels.** A shaped voxel is not ground to the slope model: it is neither sloped nor support for
  `highest_surface` or `plane_at`. Today `Ramps::support` takes any solid voxel as ground (branch), so over a stair's
  tread it would answer half a voxel too high.
- **What blocks under a slope.** Whether the space under a slope's surface blocks motion sideways or upward (flight,
  a head) is ramps' (question 2).

Navigation (3c) rederives, not resizes:
- `server/src/nav/graph.rs#Cell` packs a target's rest in four bits beside a two-bit chunk-layer offset. Half layers
  need five, which still fit the byte, but the packing changes.
- `server/src/nav/class.rs#BodyClass::levels`, the rest enumeration, the step and drop limits and their rounding all
  assume whole layers, and are rederived in half layers.

## 3. Quad encoding and neighbour faces

Fixes, crack-free geometry. The mesher keeps every face apart because a vertex inside another quad's edge
(a T-junction) cracks under rasterisation (`core/src/world/mesh.rs`'s module doc). So no drawn vertex lies inside
another drawn edge:
- **Stair faces.** A stair's faces are drawn as quarter quads, half a voxel square, on the half-voxel lattice of their
  plane. Every stair edge is then a half edge, and the stair is conforming within itself:

  | face | quarter quads |
  |---|---|
  | bottom | 4 |
  | back | 4 |
  | each side (an L) | 3 |
  | lower riser | 2 |
  | tread (inset) | 2 |
  | top over the upper box | 2 |
  | upper riser (inset) | 2 |
  | in all | 22 |

- **Split edges.** A unit edge of the voxel lattice is split at its midpoint exactly when any of the four voxels
  around it holds a stair. That is a property of the edge alone, so every face on it, of whichever block or chunk,
  agrees.
- **Faces with split edges.** Any other face with a split edge is drawn as a fan around its centre, through its
  corners and those midpoints and no other vertex. Each quad is the centre and three consecutive boundary points. Odd
  counts repeat one triangle, whose identical vertices give the same depth and light, so it draws nothing new. That is
  three or four quads, and an interior centre makes no T-junction.
- **Reads.** The four voxels about an edge lie within one voxel of the face's own, which the light volume holds
  across chunk faces (`core/src/world/light.rs#SIDE`).

Fixes, the bits. Word 0 of `core/src/world/mesh.rs#Quad` uses bits 0 to 25; bits 18 to 25 hold a size that both
mesher paths set to the grid's edge (`mesh.rs#Mesher::slice`, `#Mesher::coarse_slice`), which word 1's level
already gives. So the size is read from the level, and bits 18 to 31 are free:
- **Stairs take bits 18 to 24.** One bit says the quad is a fan or quarter piece. Three give the first boundary point
  of eight around the unit face (corners even, midpoints odd). Two give the steps to the next two points, one or two
  each. One is the inset, which moves the face's plane half a voxel back into its block: the tread and the upper
  riser.
- **Quarter quads.** A stair's quarter is the fan piece of centre, midpoint, corner, midpoint, so one form serves
  both.
- **Ramps' bits.** Bits 25 to 31 are left to ramps. When bit 31 is set, bits 18 to 30 mean whatever ramps decides.
- **The face field.** Stairs use only 0 to 5. Values 6 and 7 are not spare facings: `core/src/session.rs#page_header`
  gives each run six facing bits, so a 6 or 7 would spill into the next run's mask, and the vertex stage would derive
  axis 3 (`client/src/terrain.c`). They stay reserved as geometry tags only.
- **Coarse quads.** They carry no pieces: a coarse mesh draws a stair as a cube, as it keeps plain steps.
- **The vertex stage** builds corners in half voxels from these bits. The inset rides in `v_face`'s spare bits, with
  no new varying (L-Q3SNOLQFDSZW5XB5), and every lookup on `v_face` masks it.

Fixes, the bound:
- A stair shows at most 22 quads. A cube whose six faces all have four split edges shows at most 24, for example a
  cube among stairs whose neighbours all differ.
- `MAX_QUADS` is the chunk's voxels × 24 (98,304), and a worker's quad scratch grows from about 288 KiB to 1,152 KiB.
  Its page capacity follows from `MAX_QUADS` as now.

Fixes, light:
- For an inset face, the voxel in front is the stair's own, which is open because a stair is never opaque. The
  mesher's corner light and AO, and the fragment stage's carried-light rebuild (its out-of-face step is zero for an
  inset face), take that voxel.
- A midpoint or centre vertex takes the brightest open voxel in front around it, as a corner does.
- So the face is never drawn darker than the sim (D-DN5S2O3ILYK6OQWP), and two faces sharing a point light it alike.

Fixes, neighbour faces and rejection:
- **Same-block culling.** Today a face shows unless the neighbour is opaque or the same block (`mesh.rs#shows`). With
  shapes, a same-block neighbour hides a face only where its face on the shared plane is the same mirrored shape: the
  sides of stairs of one id, and every face between two cubes. Otherwise two stairs of one id in a row would hide the
  back face's upper half, which the next stair's tread looks at.
- **Other neighbours.** An opaque neighbour hides everything. A stair hides nothing, so a face behind its open
  quarter is drawn. An inset face meets no neighbour.
- **`has_faces`.** `mesh.rs#Mesher::has_faces` rejects a chunk before lighting and meshing
  (`core/src/workers.rs`, the mesh job). It becomes shape-aware: a chunk holding a stair always has faces, its inset
  ones.
- **Coarse cover.** Coarse `Cell::hides` takes a uniform same-id layer of another chunk as full cover. A stair id
  never covers, since the other chunk may draw that layer fine, with gaps.
- **The palette.** The mesher, `shows` and `has_faces` are given the palette (`MorkBlockTable`) to read shapes.

Tests (3b): every facing's quads and inset light; a stair beside cubes of every orientation and beside stairs, with no
vertex inside another drawn edge (checked on the quads, not by eye); a chunk wholly of one stair id, enclosed, is
meshed; fine/coarse seams with stairs on either side, at both coarse levels and after an edit; the Agreements test
`a_quad_keeps_what_it_was_made_of` and the shader copies.

Why:
- Three words keep the page bytes and the GPU's per-quad cost (L-GD2FKL5WRNUN7H5R), and the terrain stays one paged
  draw (D-ZS43UVPNS5JBWJAV).
- A rule of the edge alone keeps conformity without a cascade along a row of faces, or across chunks.
- Discarding fragments in a notched unit quad would avoid the split, at the price of early depth on the terrain's
  budget.

Who needs it: flow needs bits 18 to 24, the split rule, the culling rule and the bound (3b). Ramps needs bits 25 to
31, the same culling rule (a face is kept unless what is across its plane covers it), and the split rule wherever a
slope's edge meets a stair. It also needs the `MAX_QUADS` rule: the most quads any voxel shows.

## 4. What crosses the C API

Fixes:
- `core/src/world/block.rs#MorkBlock` gains one byte, `shape`: 0 cube, 1 to 4 a stair of facing `shape - 1`. Values
  are appended, never renumbered, and held by a capi const assertion (PILLARS, Agreements).
- It reaches the session through `MorkContent.blocks` (`capi/src/actors.rs#MorkContent`). The C client reads no block
  field, only the quads.
- The quad's words cross as now (`MORK_QUAD_WORDS` stays 3), with the size field's bits now free and the layout above.
  The layout is pinned by `a_quad_keeps_what_it_was_made_of` and the shader-copy test (PILLARS, `mesh.rs` ↔
  `terrain.c`).
- Nothing new goes on the wire or into the save.

Why: one byte where shape and facing would be two, since a facing means nothing on a cube and a pair has
combinations validation must refuse. With ramps' two bytes (branch), the table grows from 196 B to 388 B, which ramps
already passes by reference (branch).

Who needs it: flow needs `shape` (3a). Ramps adds `ramp_length` and `own_slopes` (branch). Field order carries no
meaning; the second to merge appends after the first.

## Open questions for ramps' owner

1. **Shapes as hard edges.** Does the slope model take a non-cube block as neither ground nor a raised block, ending
   a run as a column bearing no ramp does? And for `slopes_from` on a stair, does content give `own`, or any value?
2. **The rest query and the solid base.** Contract 2's rest query: the caller's height interval, clearance above the
   surface, and Unknown on any unknown read. Does it serve ramps' walk, landing, descent and `stand`? Is the base the
   block's own box, with the slope an added surface in the voxel above? Does the space under that surface block a
   flier or a head, sideways or upward? And is a shaped voxel no support for the ground query?
3. **Quad room and visibility.** Are bits 25 to 31 (bit 31 a switch that frees bits 18 to 30) enough for slope tops
   and trimmed sides within three words, or does ramps need a fourth word? Which six-bit facing mask does an incline
   set in the page header? A fourth word does not lift that limit. How does the vertex stage decode an incline's
   normal, with face values 6 and 7 left as tags?
4. **Rests for navigation.** What is a slope's chunk-local rest range, and its rounding: the finest rest a slope gives
   movement (`RISE_ONE`, `HEIGHT_ONE` or another unit)? Which place owns a rest exactly on a chunk's top face? 3c
   rederives the levels a column holds and the edge's packing from the answer and stairs' halves.
5. **Quads per sloped voxel.** What is the most quads one sloped ground voxel shows, splits included, for the shared
   `MAX_QUADS` rule?
6. **Ramp modes on a stair.** Is the tool's write on a stair voxel (task 7) refused, or kept and ignored?
