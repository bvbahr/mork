# How breakable blocks get the finish of the study's buildings

The owner said yes to pictures in which each building was one fixed model. In the game a building is half-metre
blocks that players and zombies break. This says how such blocks get that finish, what it costs and what is lost.
**It can be had, near enough to be judged, without more triangles. Four things are lost: long slanting folds,
chipped outer corners, brick patches with fine edges, and a wall that knows how high above the ground it stands.**
The owner saw it in the real client and said yes to all of it on 2026-12-25 (section 6). What is still to be shown is
that it fits the budgets beside the cracks and the new light.

Each figure is marked: *measured* (reference machine), *mock* (counted or seen in a throwaway drawing of the
study's own buildings on this host), *worked out* (from code or other figures), *guess*.

## 1. What makes the finish

Looked at: the study's rural (near, warm, cold, night), utility (near, far) and military (near, far, night)
pictures, round two's brick house, and the dug ground with rough cuts. Most telling first:

1. **Colour from panel to panel.** A wall is flat pieces 1 to 3 m long and one or two blocks high, each a little
   lighter or darker. It still reads at 30 m. Without it the building is a box.
2. **What is not wall**: roof, porch, frames, shutters, chimney cap. They give most of the outline; all are models.
3. **Slanting borders.** Corners slid up to 7 cm along the wall, so no border is quite level. It looks hand-cut,
   not tiled.
4. **Soiling**: dirtier panels toward the foot, a dark foot course, streaks under sills, bare brick patches.
5. **Chipped outer corners**, 5 to 9 cm, seen near by; and **folds**, which stand out on the garage only.

At night outline and lit windows are most of it. Round two's square house read as patchwork: point 3 must be there.

## 2. How blocks get it

| | A. Painted in the pixel stage | B. Told to each block's face by the mesh | C. Real panels over several blocks |
|---|---|---|---|
| How | each pixel works out panel, tone and dirt from its place | the mesh job gives each face a tone, a dirt step and four corner slides | the mesh job joins faces into panels, as the study did |
| Triangles, farmhouse blocks | 3,472, as today (*mock*) | 3,472, as today (*mock*) | about 1,240 (*mock*) |
| Pages | as today | as today | fewer, but of a new kind of shape |
| Mesh time | none | +0.07 to 0.13 ms for a chunk of 960 to 1,792 faces (*worked out*: 74 ns a face in a throwaway on this host), on 0.96 ms (*measured*) | more than B (*guess*) |
| Pixel and vertex time | 0.5 ms or more, for all terrain (*guess*) | 0.2 to 0.4 ms (*guess*, see below) | under today's (*guess*) |
| Sent to the client | nothing | nothing | nothing |
| Does badly | square borders, already seen to fall short | no long folds | one broken block cuts its panel anew, so a wall changes metres away; cracks need a face to name one block; slivers of sky show where joined faces meet small ones, which is why the mesh joins none |

**Recommended: B.** The rules:

- **Panels follow from place.** They lie on a pattern fixed in the world: rows by height, joints by a hash of
  place, side and the block's name, never its id, which a new block moves. Tone and dirt are the panel's. No block has to know its panel's other blocks.
- **Each corner has one slide in the world**, up to 7 cm on each axis, from its place alone. A row's border is set
  at every fourth block and runs straight between, so it is a long slant. A broken block shifts none of it.
- **A corner slides along an axis only if the surface goes on flat both ways.** The eight cells round it make four
  pairs across that axis, and in each pair both must be full or both empty; which kinds they are does not matter.
  So it slides in the plane of a wall, along an outer or inner edge, and nowhere where three edges meet.
- **It stays put** where it touches ground, a cell the ground's surface or a slope passes through, or a block
  without a finish (glass, ladder, lamp; air is no block), and on the chunk's border. That is asked of the cell
  itself. The trial guessed it from the block below, which misses a ramp laid on a finished block and lets a slid
  wall part from it. A wall face that touches faceted ground and is cut up into triangles keeps all its lattice
  corners where they are and keeps its block's tone and dirt (in the facet's spare block bits); adjoining wall faces
  follow, while natural facets stay unfinished. Where kinds with different slides meet it takes the smallest. It is
  rounded to its 3 bits once, in the world's axes, before any face reads it, and downward: a slide never passes what
  the block states.
- **So every point drawn is still a point of the true surface**; faces only share it out differently. No outline
  changes, no triangle tilts, facing and culling are as today, and blocks that touch at an edge or a tip agree.
  A torch, a beam and the never-darker check go by the pixel's own point, and stay right as they are.
- **The settled light is the exception.** Sky and lamp light are blended between a face's corners and would slide
  with them, up to 0.28 of a level too dark (*worked out*), where the check allows 0.02. So a corner also stays put
  if any face at it is unevenly lit. The price: borders are square under eaves and near lamps, and may move when the
  light does. If that shows in the pictures, look here first. Shade in the corners slides; it is not checked.
- **The chunk's border is pinned**, across it and along it. Slides then need the chunk's own blocks
  only, and the border is as today whichever mesh comes first, and beside one that is coarse or not there. The
  price: rows run level and joints straight on a line every 8 m. The owner was told of it and took it.
- **Room in the face's four words** (*worked out*; `task/new-ground` adds a
  fourth word whose bit 31 marks a slanted facet): two slides a corner of 3 bits each are 24 bits, and a near,
  ordinary face has bits 3–26 and `SLID_BIT` at bit 27 free in `w1`, leaving `w3` bits 0–30 and `v_block` bits 22–24
  free for pitched roofs. Slopes, ladders, facets and far, coarse faces get no slides. Tone (3 bits) and dirt (2),
  which coarse faces keep, go above the block's number in `w0` (bits 18–22); on cut built facets they use the five
  spare upper block-number bits in `w2` (bits 25–29, zero on natural facets), landing in the same `v_block` bits.
  The block's number is then read as six bits, in the core and in all shaders: enough for 64 kinds, air among them,
  today's limit too (`MORK_BLOCK_KINDS = 64`). The build must assert it.
- **Drawing** only unpacks. Nothing new is handed between the stages, since a new vector there cost 0.5 ms
  (*measured*). Adding `dirts[KINDS]` raises `GL_NEEDS_FRAGMENT_COMPONENTS` from 1,300 to 1,556 (*worked out*).
  Arithmetic that every face pays cost 0.1 to 0.18 ms before (*measured*), hence the guess above.
- **It is content.** Beside its colour a block may state panel length and height, upright or lying, how far tones
  differ, dirt colour and share, and slide; only a whole, opaque cube may. A mod's block does the same; one that
  states nothing is drawn as today. Changing these refuses no save. A new block, as below, is a structural change.

The mesh must not look for the ground under a wall: digging there would recolour the wall above. So a **soiled
foot is its own block**, "soiled plaster", which `slice/buildings` lays in the lowest metre or two (today's box
generator lays `brick` and `concrete` walls only). **Bare brick is brick blocks.** **Streaks are thin pieces** of the
sill or parapet model above them.

**Chips are left out**: they tilt faces, open gaps to coarse chunks and put pixels inside the block. Without them
a wall's outer edges are ruler-straight, most seen near by. The owner could ask for them back and did not.
*Mock:* the study's farmhouse, barn and garage, drawn by these rules but with chips and without pinned borders.
The farmhouse is close to the study's at 11 and 25 m, its brick plainly blockier. The garage looks like laid blocks.

## 3. What happens in play

- **Walking, aim, shots, sight** keep the cube, and so does what is drawn. Only painted borders are off it.
  Corners and door or window holes have straight edges, where the rows of both walls meet at one height.
- **A block broken in a panel**: a square hole opens. Only faces that touch the block change, 9 to 14 in three
  tries (*mock*): corners at the hole go back to its edge. They keep tone and dirt. Farther off only a slide may
  change, and only where what holds its corner does: some face there becomes evenly or unevenly lit, or the ground
  that touched it is dug away.
- **Placed**: the same backwards. The same kind put back gives the very same wall; so do two players' screens and a
  reload, once meshes have settled at the same detail. Another kind has its own panels.
- **Damaged**: cracks are on `main` (`dbffe653e`, `D-ZS43UVPNS5JBWJAV`) and draw damaged chunks on their own pipeline
  (`PIPELINE_CRACKED`). Both `PIPELINE_PLAIN` and `PIPELINE_CRACKED` share the finish code, so hitting a block never
  shifts the look of its wall. Cracks are looked up at the pixel's own point, so they lie on the true block, as the
  aim mark does, and both show the block that will break. The cracks' code gets the corner as drawn, and the finished,
  unlit colour in `cracked(albedo, footprint)`. Two changes. It pulls a corner toward its block's middle, which on slid
  faces must be straight inward only, or two faces disagree on where a crack ends. And the place looked up is held
  inside the face's own chunk (`[1/1024, 16 - 1/1024]`) before it is rounded, or a slid face that ends on a chunk's
  border reads the far side's cracks.
- **The inside just opened**: the block's own finish, the same on both sides. Blocks give no papered rooms.

## 4. What stays a model

**A block** fills whole half-metre cells and is what one breaks a way through. **A model** is thinner than a block,
slants, or moves: roof, door, frame, railing, pipe, sill. What stops a body, a shot or sight has the same shape on
the server. Trim goes with the block behind it. What else falls waits for the design of roofs and doors.

**A building whose models hide its blocks stands on whole metres**, its outer faces and its wall tops. Far chunks
draw a whole metre wherever half of one is filled. So a wall that ends inside a metre grows out through the roof
above it, from 55 m away at the measured view and 79 m at the shipped one (*measured* in the trial, plain walls as
much as finished ones). The farmhouse lost its door and most of its windows there too; moved by half a metre it kept
them, with windows still partly filled. Openings on whole metres would cure that as well. It is a rule for whoever
lays out a building, not for the mesh, and the farmhouse the generator lays has to follow it. Whole metres do not
help where a far cell is 2 m: a wall of 3 m still ends at 4 m there. So a building's chunks are never drawn coarser
than 1 m, which is the mesh's part (slice/buildings, DESIGN.md, "Far off").

## 5. The smallest trial

**For the pictures, on the study's branch** (`trial/look-models-cost`, never merged): the study's farmhouse as real
blocks in the real client, its models on it, and the garage, which loses most. Beside the study's own pictures
`rural-near`, `rural-warm`, `rural-night` and `utility-near`, from the same cameras.
- *For faults:* along a wall at a grazing angle over a chunk's border, near and coarse; a window against the sky;
  a doorway lit by a torch, with the never-darker check; a close aimed shot at a slid border, then the break.
- *For edits:* a block at a chunk's corner out, back, and after a reload, chunks arriving in another order. Tone,
  dirt and slides are compared, not pixels.
- *A provisional screen:* plain against finish, five runs each in turn, at those cameras and the `place` scene. **It
  is an indication and judges nothing.** The check of the trial found that its run could pass with the walls not
  drawn, or with chunks still arriving while it times. So a figure counts only if, read by hand, no setting of the
  look was given, all 240 frames were timed, each session's own picture shows its walls as it should, and the five
  runs of a side lie together. The combined build's run has to ask for all of that itself: the walls' runs drawn, the
  view whole in every timed frame, the frame count and valid times.
  *What it showed* (reference machine, a98f237e5, log `look-study/building-blocks-rob1.txt` on the shelf): the finish
  adds 0.02 to 0.04 ms to terrain's p99 at all four cameras, and no more than the runs differ among themselves to the
  frame, which stays under 11 ms. The control without walls gives 0.02 to 0.03 too, so nearly all of it is the shader
  that every face pays. All four conditions held, and each session's view was whole when its timing ended. Mesh jobs
  differed by no more than the runs do, but for one slow session with the finish. That is a tenth of the 0.2 to 0.4 ms
  guessed in section 2, on easy ground, with one building of some 1,300 to 1,600 wall faces, no cracks and no crowd.

**For the budget, on the build that has cracks and the planned light**, the light's own trial, with B in it: all its
scenes, the wall of cracks and the scattered cracks among them, at the measured view; the shipped view is reported.
Cracks across a slid border are looked at there, the first and last cell of a chunk among them, and the mesh job's
bench is run. The never-darker check has to run in the look's own light there: the trial for the pictures could run
it only in the client's.

**Tests the real build owes**, since the trial's let these pass: a face's panel is the one its place says, not only
one of several; each step of dirt; a far face's tone; a row's border between its set places; all 256 ways to fill the
eight cells, by a count that is not the rule's own; a ramp on a finished block; ground dug from under a wall; a
hillside doorway on faceted ground whose ground-cut wall faces stay watertight and keep their tone and dirt before
and after digging; and a corner that moves after an edit does so because its own light turned even or uneven, not
because some light changed.

**Known** (*measured*): with the look and all models the frame is 10.5 ms by day, 11.2 at night, terrain 4 to 5, on
easy ground. Terrain is 3.7 at the wall of cracks and 4.3 at the scattered ones; faceted ground has reached 7.9.

**The recommendation is wrong if**, settled before the runs:
1. on the combined build terrain and sky pass 7 ms p99, or the whole frame 14;
2. a face that does not touch the changed block has another tone or dirt, or another slide though nothing that holds
   its corners changed (first written "with its light unchanged"; the trial showed that a neighbour's light counts);
3. sky shows through a wall, or the never-darker check fails;
4. a player cannot tell at a slid border which block will break;
5. the owner does not call the farmhouse the same finish, or will not have the garage as it is.

More than 0.7 ms on the provisional screen, or a quarter more mesh time, is a warning (both bounds are mine, not
hard limits: worker mesh time is bounded by `world.edit_drawn <= 4` frames and `join <= 5 s`). If it is too dear,
dirt goes first; tone and slides stay. If only the folds fail, C is worth a trial.

## 6. What the owner answered

On the sheet `building-blocks` (shelf), with the trial's pictures, 2026-12-25. All five were yes, without a comment:

1. **The farmhouse of blocks is still the house they said yes to**, with its straight outer edges, and borders that
   are square near lamps and under eaves. So chips are not owed.
2. **The garage is good enough without its long slanting folds.** So way C needs no trial.
3. **Placed blocks have slid borders too**, or every repair would show. It amends "drawn square" in
   D-BBQJOQ6UQIO44Q34 for blocks that have a finish; the painted border is up to 7 cm off the block that breaks.
4. **Bare brick comes in half-metre steps**, as real brick blocks.
5. **Walls are the same inside and out, for now.** Papered rooms would be thin panels made later.
