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
- Block and mode are one word, the same in every copy (D-WAOXUGTAMGD2HA2M). So an edit of the mode alone is an edit, and two ends agree on a chunk only when its modes agree too. A reader that compares blocks alone misses a mark
- A mark longer than the cap keeps its word, and its reader shortens it (D-VRK6YNZQP772FXA3)

### Read radius
- The longest ramp is what the loaded kinds' own movement, jump probes and aim leave, at the server's tick rate, of the ring a step holds (D-QZISIUP3SJF32466, `slope/reach.rs#run_allowed`): 5 cells with the shipped kinds. What a mesh reads, a run and the cell past it that a smoothed normal takes (`slope/reach.rs#NORMAL_RING`), has to lie in its 26 neighbours, and binds only a block's own longest run. A side takes nothing from there: a slope in another chunk hides none, as that chunk may be meshed without it
- Sight binds nothing: a slope it cannot work out is ground not held, which it takes for opaque. Movement and aim may never answer so, as the server and a prediction would then disagree
- That guarantee rests on the ring (D-4CXQJOFPTWSCCYRH). slice/tiers' step 6 lets a mob step on less than the ring, and carries the longest run and `READS_ABOVE_GROUND` in the box it waits for instead. Whichever of the two lands last tests a mob at the edge of held ground beside a slope

### Drawing
- The encoding is task/ramp-draw's DESIGN.md, reviewed before code: the rises packed in the quad's three words, and the page header as it is
- A slope is of its ground's voxel for the model and its block, and is drawn by the chunk that holds the air voxel it lies in, so every chunk draws inside its own box and the bounds stay. Culling never rejects a visible incline. Tested with slopes at frustum and sector edges
- Slopes are in the terrain's ordinary paged draw, never in the ladders' (D-ZS43UVPNS5JBWJAV)
- Lighting and AO on slopes follow the ground top's corners, but for a corner lifted the whole way, which meets the raised top: ramp-draw's DESIGN.md has the rule, under Light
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
- The largest unknown left is one geometry under every reader: movement, standing, rays and sight over views that each keep their own uncertainty
- The cap of 5 cells is below skelly's 8, and a faster kind or one with a longer reach shortens it for the whole content. The owner looks at the length again after play
- Two backlog items may shrink or close once slopes exist: B-KISFOVBG2CZ3RQO7 (the doll stutters downhill) and B-F72HWL3DLI2HOHJE (aim trails the eye on a step). Each is judged when the tracer runs, not assumed
- The ramp tool's interaction (which item, which input, how a length is chosen) is designed in its task, with the owner for anything felt in play
