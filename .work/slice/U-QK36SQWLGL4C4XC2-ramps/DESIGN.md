# Design

## Problem
mork's terrain is whole 0.5 m voxels: a walker steps a one-voxel rise at once (D-4DJW22T654YXHX4K), and a body or a prone player has only flat cells to rest on. Skelly's drive spike found that cars stop at a voxel step (its ADR 0013); mork's vehicles will meet the same ground. The vehicles milestone needs ground that eases where nature would, while built work and two-block rises stay square.

## Approach

### The model
- Ported from skelly's ADR 0013: a one-block rise eases into a slope over the flat cells before it. A cell slopes only when it is solid, eases, has open air above, takes the raised block's slopes and is not held square by a ramp mode (below). The shorter run of the two governs, shortened further by the flat run to the nearest drop, wall or hard cell, so terraces meet flush. A rise of two or more stays a wall
- Each sloped cell holds four corner rises and a diagonal. Neighbours share one height per corner, so no cracks open between fine cells; a step of up to one block remains where a rise and a drop meet at a corner
- Slopes are derived, never stored: a pure core module computes them from blocks and ramp modes. Nothing else keeps a copy that can drift
- Corner rises are fixed point, which makes the encoded corners exact and shared. Floats are allowed outside worldgen (cone.rs is exempt from the world module's float ban), so movement and rays may compute in floats. Server and client may run different builds (D-SD7M4DRPYS7VCG7N), so their agreement rests on the canonical corners, the query rounding task 1 specifies and simulation semantics the protocol identity covers, not on identical builds; the server/prediction agreement tests hold it. The triangles stay canonical so later hulls and prone bodies can take them, with no promise of a particular physics integration

### Content
- A block states a ramp length and which slopes it takes (any, or only its own). Both are required fields, 0 meaning square: no silent default (PILLARS: missing content is an error at load)
- Their values are typed, validated, shared tuning, not structural (D-4LRBHAGACUTIZZP6): no stored data depends on them, because ramp modes are stored independently of tuning (below). A retune of the values changes the content digest, and saves keep their structural identity
- Adding the fields is a schema change: `content/blocks.rs` is a source of the structural schema digest and of the protocol digest, so task 1 itself breaks save compatibility and the protocol, before task 2 changes the save format
- Activation is gated: until the tracer (PLAN task 6), content validation refuses a nonzero ramp length outside the tests' own fixtures, so no content or mod can draw a slope before every consumer meets it
- Every natural block eases once the gate opens. The cap on ramp length follows from the read radius (below)

### Ramp modes, per voxel
- A voxel's mode is default (never set: content decides), off, or on with a length. Dig and place write off; a player tool writes off, on with a length within the cap, or default
- An explicit mode is kept as written and never normalised to the content default, even where they agree today, so a player's mark survives any retune and an edit made before the tracer keeps its meaning after it
- Dug air carries off. A ground cell's own explicit mode wins over the mark on the air above it; a ground cell whose own mode is default is held square by an off on the air above. So the tool re-enables dug ground by writing the ground cell's own mode. Task 2's tests cover edits made before the tracer, same-material replacement, retuning and rejoin
- A diff against worldgen cannot tell a same-material replacement, or a removal by something other than the player, from untouched ground, so modes are real state

### Storing ramp modes
- mork keeps one block id per voxel and nothing beside it: the store, the codecs, the chunk hash, the save format and the protocol have no per-voxel channel, and the store discards an edit that leaves the block id unchanged
- Task 2 designs the channel before any code, and its design is reviewed: a bounded representation with its allocated and encoded worst cases and its common case, a chunk with no modes costing nothing, and the mode-only edit with its version and hash semantics. Whole edited chunks keep travelling whole (D-XKHGXTMKAA3T5NQO) and allocation stays static (D-PSG42SGCEEZ762OS), with capacities declared and counted
- For scale: a dense plane of one byte per voxel adds 4 KiB to each copy of a 16³ chunk, 50 % of the server's block payload and 100 % of a one-byte client slot, across the store, the capture image, resident copies, worker buffers and predicted overlays. A sparse table bounded by a declared capacity per chunk is the other candidate
- The save format, the protocol digest and their Agreements rows change on purpose; old saves are refused as any format change refuses them

### Read radius
- Task 1 establishes one combined bound: slope classification (vertical and diagonal reach included) and side trims, added to the farthest any consumer already reads: actor boxes and jump probes at the largest legal habitus, aim and sight rays
- It is held against residency, prediction readiness (D-4CXQJOFPTWSCCYRH) and remesh invalidation (a mesh reads its 26 neighbours). Where the sum does not fit what is resident and remeshed today, the ramp-length cap, the content limits on habitus, or the residency and readiness bounds change, as task 1 shows; a change to a settled bound goes to the owner
- Tested with the maximum legal actor reach and the maximum ramp length together, across chunk edges and corners, with neighbour edits

### Drawing
- Task 3 opens with an encoding contract, reviewed before code: the bit layout, the corner precision, the diagonal, how trimmed sides are represented, the worst-case page and scratch bound, and how runs that hold inclines are published to the culler and the shader
- Today's arithmetic: the page header spends 7 + 4 × 6 = 31 bits, so a seventh facing per run (35 bits) does not fit; the quad's three words use 26, 32 and 32 bits
- Geometry belongs to the ground voxel. A slope on a chunk's top layer rises above that chunk's box, so chunk and sector bounds grow conservatively to hold it, and culling never rejects a visible incline. Tested with top-layer ramps at frustum and sector edges
- The terrain stays one paged draw (D-ZS43UVPNS5JBWJAV); if no encoding fits it, a decision change goes to the owner before anything is built
- Lighting and AO on slopes follow the ground top's corners
- Coarse meshes keep plain steps (owner). Where a fine sloped mesh meets a coarse stepped one, the seam shows no hole. That is required and tested on the actual adjoining meshes, after an edit and across a level transition. The change of shape at distance is allowed
- The Agreements rows the encoding touches (mesh.rs ↔ terrain.c and its shader-copy test, the culler, the uniforms) are extended in the same change

### Movement and standing
- One geometry query is added beside `Solids` and served by every terrain view: server residency, the replica and the overlaid predicted view. Each keeps its uncertainty and overlay semantics, so an unknown cell stays unknown; prediction's collision and aim reads stay distinct
- The query answers two questions from the canonical triangles: the highest surface over a footprint (for boxes), and the height under a point with the surface normal there (owner, 2026-12-16, relayed by mork2ag2 from a reviewed reading of Veloren, gpc21:/opt/coding/share/mork/research/veloren.md). Point samples serve whatever samples the ground at points (wheel probes, a body's tilt); they set tilt and never replace hull collision. Task 1 defines both, task 4 serves them over every view. The probes' own reach enters the read radius once a driving model is chosen, in the driving slice
- It covers walking up (a slope never stops a rise), landing on a slope, staying grounded downhill (sills and ledges still drop the body), head clearance, and colliding flight
- Standing uses it too: `stand`, behind spawn for players and mobs, sets feet on the surface with headroom, over the authoritative store, overhangs included. A saved pose that a retune or an edit leaves inside a slope is recovered, by a rule task 4 states and tests
- An edit that changes the surface under or into an actor (enabling or lengthening a ramp, or changing a block next to one) is resolved for every actor it reaches, not only at the edited voxel, as today's occupancy rule checks. Task 4 states the rule (refuse the edit, or lift the actor as a rising slope does) and tests it with a neighbouring actor, a low ceiling and a rejected predicted edit; it holds for ordinary edits by task 6 and for tool edits by task 7
- Hard edges keep stepping per D-4DJW22T654YXHX4K. Their tests stay

### Rays and sight
- Aim and the server's re-trace hit the slope. A hit's owner is the ground block, so break targets it
- Placement keeps whole cells, by an explicit rule: a top hit fills the cell above the slope's ground, a side hit goes sideways
- Gameplay sight (perception through cone.rs's walk) sees slopes. Beam lighting keeps its opaque-voxel walk (owner). The two are separated in code, and the cone ↔ beams Agreements row says which is which

### Performance
- Slope fields are built on the worker threads with the mesh job, into pools sized from declared capacities
- The drawn cost is judged on `scenarios` with ramp-bearing content and the world cost on `scenario-world`, against the standing budgets; a figure over its budget goes to the owner, who rules on budgets
- Context: terrain was measured at or just over its 7 ms budget with several carried lights (D-POPK6KKQKG2YHS3Z); the old GPU pays per quad slot (L-GD2FKL5WRNUN7H5R)

## Alternatives considered
- Plain voxels with a taller step: vehicles still stop, and D-4DJW22T654YXHX4K keeps step_height below two voxels
- A smoothed heightfield: it cannot show overhangs or tunnels (skelly's spike)
- Player work derived from a diff against worldgen: no new state, but it misreads same-material replacements and non-player removals
- Explicit modes normalised to the content default to save space: a retune would then flip the player's marks
- Slopes on coarse meshes: a one-voxel slope is below what a coarse cell shows (owner: steps)
- Beams that see slopes: exact, but it changes a structural decision, the shader and the terrain budget for a sub-voxel error at grazing angles (owner: not now)

## Risks & open questions
- The draw encoding and the mode storage are the largest unknowns; each has a reviewed contract before its code
- The combined read radius may force a ramp-length cap below skelly's 8 cells, or a change to residency or habitus bounds
- Two backlog items may shrink or close once slopes exist: B-KISFOVBG2CZ3RQO7 (the doll stutters downhill) and B-F72HWL3DLI2HOHJE (aim trails the eye on a step). Each is judged when the tracer runs, not assumed
- The ramp tool's interaction (which item, which input, how a length is chosen) is designed in its task, with the owner for anything felt in play
