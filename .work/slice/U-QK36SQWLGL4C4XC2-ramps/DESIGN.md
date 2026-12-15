# Design

## Problem
mork's terrain is whole 0.5 m voxels: a walker steps a one-voxel rise at once (D-4DJW22T654YXHX4K), a vehicle stops at it, and a body or a prone player has only flat cells to rest on. The vehicles milestone needs ground that eases where nature would, while built work and two-block rises stay square.

## Approach

### The model
- Ported from skelly's ADR 0013: a one-block rise eases into a slope over the flat cells before it. A cell slopes only when it is solid, eases, has open air above, and takes the raised block's slopes; the shorter run of the two governs, shortened further by the flat run to the nearest drop, wall or hard cell, so terraces meet flush. A rise of two or more stays a wall
- Each sloped cell holds four corner rises and a diagonal. Neighbours share one height per corner, so no cracks open; a step of up to one block remains where a rise and a drop meet at a corner
- Slopes are derived, never stored: a pure core module computes them from blocks and ramp modes. Nothing else keeps a copy that can drift
- Corner rises are fixed point. Floats are allowed outside worldgen (cone.rs is exempt from the world module's float ban), but fixed point makes shared corners exact, and server and prediction agree bit for bit. Rounding is defined at each query boundary. The triangles stay canonical so later hulls and prone bodies can take them, with no promise of a particular physics integration

### Content
- A block gets a ramp length (0 = square) and which slopes it takes (any, or only its own)
- These are typed, validated, shared tuning, not structural (D-4LRBHAGACUTIZZP6), since no stored data depends on them: a retune changes the content digest, but saves keep their structural identity
- Every natural block eases. The cap on ramp length follows from the read radius (below)

### Ramp modes, per voxel
- A voxel's mode is one of: default (content decides), off, or on with a length. Dig and place write off. A player tool writes any mode, its length within the cap
- A diff against worldgen cannot tell a same-material replacement, or a removal by something other than the player, from untouched ground, so modes are real state
- Modes live with the voxels: versioned with their chunk, in its hash, in the full and incremental codecs, in predicted edits and their rollback, in saves (a new save-format version), and restored on rejoin
- A mode that equals the content default is stored as default. The common chunk stays as small as today

### Read radius
- Derived once for every reader: corner classification, side trims, movement footprints and rays, vertical and diagonal reach included
- It is reconciled with residency, prediction readiness (D-4CXQJOFPTWSCCYRH) and remesh invalidation (a mesh reads its 26 neighbours). The ramp-length cap is what keeps every read inside what is already resident and remeshed
- Tested at the maximum length across chunk edges and corners, with neighbour edits

### Drawing
- A bounded encoding for sloped tops and trimmed sides inside the existing paged single draw (D-ZS43UVPNS5JBWJAV): corner heights at a fixed precision and the diagonal. Runs that hold inclines are culled conservatively, never by axis facing alone, and the worst-case page capacity is restated
- The page header has one spare bit, so a new facing per run does not fit. The encoding goes in the quads' words or a run kind, chosen in the task with its arithmetic shown. If no encoding fits the one draw, a decision change goes to the owner before anything is built
- Lighting and AO on slopes follow the ground top's corners. Coarse meshes keep plain steps (owner)
- The Agreements rows the encoding touches (mesh.rs ↔ terrain.c and its shader-copy test, and the uniforms) are extended in the same change

### Movement
- One geometry query is added beside `Solids` and served by every terrain view: server residency, the replica and the overlaid predicted view. Each keeps its uncertainty and overlay semantics, so an unknown cell stays unknown
- It covers walking up (a slope never stops a rise), landing on a slope, staying grounded downhill (sills and ledges still drop the body), head clearance, and colliding flight
- Hard edges keep stepping per D-4DJW22T654YXHX4K. Their tests stay

### Rays and sight
- Aim and the server's re-trace hit the slope. A hit's owner is the ground block, so break targets it
- Placement keeps whole cells, by an explicit rule: a top hit fills the cell above the slope's ground, a side hit goes sideways
- Gameplay sight (perception through cone.rs's walk) sees slopes. Beam lighting keeps its opaque-voxel walk (owner). The two are separated in code, and the cone ↔ beams Agreements row says which is which

### Performance
- Slope fields are built on the worker threads with the mesh job, into pools sized from declared capacities
- The drawn cost is judged on `scenarios` with ramp-bearing content, the world cost on `scenario-world`

## Alternatives considered
- Plain voxels with a taller step: vehicles still stop, and D-4DJW22T654YXHX4K keeps step_height below two voxels
- A smoothed heightfield: it cannot show overhangs or tunnels (skelly's spike)
- Player work derived from a diff against worldgen: no new state, but it misreads same-material replacements and non-player removals
- Slopes on coarse meshes: a one-voxel slope is below what a coarse cell shows (owner: steps)
- Beams that see slopes: exact, but it changes a structural decision, the shader and the terrain budget for a sub-voxel error at grazing angles (owner: not now)

## Risks & open questions
- The draw encoding is the largest unknown: terrain is at or just over its 7 ms budget (D-POPK6KKQKG2YHS3Z), and the old GPU pays per quad slot (L-GD2FKL5WRNUN7H5R)
- The read radius may force a cap below skelly's 8 cells; mork's voxels are 0.5 m, so the length is retuned in content either way
- Two items may shrink or close once slopes exist: B-KISFOVBG2CZ3RQO7 (the doll stutters downhill) and B-F72HWL3DLI2HOHJE (aim trails the eye on a step). Each is judged when the tracer runs, not assumed
- The ramp tool's interaction (which item, which input, how a length is chosen) is designed in its task, with the owner for anything felt in play
