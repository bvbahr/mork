# Stair blocks: the contracts shared with slice/ramps (draft)

Flow's step 3a opens with these (PLAN.md 3a; DESIGN.md, Stair blocks, Shared with ramps). Ramps (U-QK36SQWLGL4C4XC2)
changes the same block record, collider and quad, so each side says yes or no to the forms below before either
implements its part. Ramps' model is read as it stands on `task/ramps-model` (held by the owner, 2026-12-16): it adds
`ramp_length` and `slopes_from` to blocks and `MorkBlock`, and a `Ground` query beside `Solids`
(`core/src/world/slope.rs#Ramps` on that branch).

## 1. Shape in content, expanded at load

Fixes: a block entry's required `shape`, `cube` or `stair`. A stair entry expands at load into four palette ids, its
key with a fixed facing suffix (`_pz`, `_px`, `_nz`, `_nx`), so the facing is the id and the world, the codecs, the
save and the protocol keep one id per voxel. Facing k is k quarter turns of yaw (0 faces +z, 1 faces +x, as
`core/src/movement.rs#heading_radians`), so building work later takes a placed stair's facing from the look by
rounding the yaw. The facing is the direction a walker climbing it faces. Validation refuses a stair that is opaque,
not solid, or outside fixtures until 3c, and an expanded key that collides with an authored one.

Why: four ids need no per-voxel channel, which mork has none of (ramps' DESIGN, Storing ramp modes); a name-numbered
id makes the expansion structural, like the names (`core/src/content/blocks.rs#Structural`).

Flow needs all of it (3a). Ramps needs only that a shape is in the id and never in its mode channel, and one rule
where both fields meet: a stair with a nonzero `ramp_length` is refused.

Shared form: the `shape` field and the expansion are flow's; ramps' fields stay as on its branch. Both edit
`core/src/content/blocks.rs`, a source of the structural schema and protocol digests, so whichever merges second
re-pins them.

## 2. Collider: one answer per voxel

Fixes: `Solids::solid` (`core/src/movement.rs#Solids`) becomes a shape answer: empty, full, or a stair of a facing;
unheld stays full. In voxel units, a full voxel is one box; a stair is a lower box over the whole footprint to half
height and an upper box from half height to the top over the half its facing points to. Slides stop at the nearest
box face, the walk's lifts try box tops within step_height, and `overlaps`, `stand` and `jump_clears_step` read the
same boxes. Every `Solids` (residency, `WorldSolids`, the replica, the overlaid predicted view, the test scenes)
answers from the block table, so the server and prediction step the same stair.

Why: one movement for every actor (D-BN5TKHGKJBAZO7PI) and navigation reading movement's own collider
(`Collider`, flow DESIGN, Cells and transitions) mean a voxel's geometry must have one source. Every stair edge lies
on a half-voxel grid, exact in f32, so no rounding rule is needed; a stair reads nothing past its own voxel, so it
adds nothing to ramps' read radius (`slope/reach.rs` on ramps' branch).

Flow needs the boxes (3a), and navigation's half-layer rests in 3c. Ramps needs the rule that keeps its ground query
from contradicting them.

Shared form: a voxel answers boxes from `Solids` or a surface from ramps' ground query, never both. A shaped voxel
is not ground to the slope model: it is neither sloped nor support for `highest_surface` or `plane_at`, and the
voxel a slope rises into is empty to `Solids`. Movement's rest under a footprint is the higher of the boxes' tops and
the ground query's surface, and navigation, `stand` and the walk's lifts take rests from that one function. Today
ramps' `Ramps::support` takes any solid voxel as ground, so over a stair's tread it would answer the stair's full
top, half a voxel above the boxes.

## 3. Quad encoding and neighbour faces

Fixes: a stair draws up to ten quads: the bottom, the back, the lower riser, the tread and the top, and the two sides
as two quads each. All are axis faces (0 to 5), so the run facings in the page header
(`core/src/session.rs#page_header`) and the client's cull are unchanged. Word 0 of `core/src/world/mesh.rs#Quad` uses
bits 0 to 25; stairs take bits 26 to 30, each half a voxel: an inset that moves the face's plane back into its block,
and trims of the quad's low and high u and low and high v edges. Bit 31 and face values 6 and 7 are left to ramps,
and when bit 31 is set, bits 26 to 30 mean whatever ramps decides. Coarse quads carry no trims: a coarse mesh draws a
stair as a cube, as it keeps plain steps. `MAX_QUADS` becomes the chunk's voxels times the most quads one voxel can
show (6 for a cube, 10 for a stair), a chunk of stairs whose neighbours all differ, so a worker's scratch goes from
about 288 KiB to 480 KiB. The vertex stage of `client/src/terrain.c` builds corners in half voxels. The inset rides
in `v_face`'s spare bits, with no new varying (L-Q3SNOLQFDSZW5XB5), and every lookup on `v_face` masks it.

Light: for an inset face (the tread and the upper riser), the voxel in front is the stair's own voxel, which is open
because a stair is never opaque. The mesher's corner light and AO, and the fragment stage's carried-light rebuild,
take that voxel (for inset faces, the out-of-face step is zero), so the face is never drawn darker than the sim
(D-DN5S2O3ILYK6OQWP). Every other stair face reads its neighbour, as a cube's does.

Neighbour faces: today a face shows unless the neighbour is opaque or the same block (`mesh.rs#shows`). With shapes,
a same-block neighbour hides a face only where its face on the shared plane is the same mirrored shape: sides of
stairs of one id, and every face between two cubes. Otherwise two stairs of one id in a row would hide the back
face's upper half, which the next stair's tread looks at. An opaque neighbour still hides everything, and a stair,
never opaque, hides nothing, so a face behind its open quarter is drawn. An inset face never meets a neighbour.

Why: three words keep the page bytes and the GPU's per-quad cost (L-GD2FKL5WRNUN7H5R), and the terrain stays one
paged draw (D-ZS43UVPNS5JBWJAV). Taking five bits now and leaving a discriminator gives ramps all of word 0's spare
room for its own quads, where splitting the bits by guess would fit neither.

Flow needs bits 26 to 30 and the culling rule (3b). Ramps needs the reserved bit 31, face values 6 and 7, the same
culling rule (a face is kept unless what is across its plane covers it), and the `MAX_QUADS` rule.

## 4. What crosses the C API

Fixes: `core/src/world/block.rs#MorkBlock` gains one byte, `shape`: 0 cube, 1 to 4 a stair of facing `shape - 1`.
Values are appended, never renumbered, and held by a capi const assertion (PILLARS, Agreements). It reaches the
session through `MorkContent.blocks` (`capi/src/actors.rs#MorkContent`); the C client reads no block field, only
the quads. The quad's words cross as now (`MORK_QUAD_WORDS` stays 3), and the bit layout is pinned by
`a_quad_keeps_what_it_was_made_of` and the shader-copy test (PILLARS, `mesh.rs` ↔ `terrain.c`). Nothing new goes on
the wire or into the save.

Why: one byte where shape and facing would be two, since a facing means nothing on a cube and a pair has
combinations validation must refuse. With ramps' two bytes the table grows from 196 to 388 B, which ramps already
passes by reference.

Flow needs `shape` (3a). Ramps adds `ramp_length` and `own_slopes`; field order carries no meaning, and the second to
merge appends after the first.

## Open questions for ramps' owner

1. Shapes as hard edges: does the slope model take a non-cube block as neither ground nor a raised block, ending a
   run as a column bearing no ramp does? And for `slopes_from` on a stair, does content give `own`, or may it give
   any value?
2. The ground query and shapes: is contract 2's form acceptable (a shaped voxel is no support for the query, and
   movement takes the higher of boxes and surface)? Or does the query read shapes' box tops and answer the whole
   surface itself?
3. Quad room: are bit 31 of word 0 as a discriminator (bits 26 to 30 reinterpreted under it) and face values 6 and 7
   enough for slope tops and trimmed sides within three words? Or does ramps need a fourth word, which leaves stairs'
   bits as they are?
4. Rest unit: what is the finest rest height a slope gives movement (64ths of a voxel, `RISE_ONE`, or `HEIGHT_ONE`)?
   Navigation's cell rest is sized once in 3c, and stairs need halves.
5. The most quads one sloped ground voxel can show, for the shared `MAX_QUADS` rule.
6. Ramp modes on a stair voxel: is the tool's write (task 7) refused, or kept and ignored?
