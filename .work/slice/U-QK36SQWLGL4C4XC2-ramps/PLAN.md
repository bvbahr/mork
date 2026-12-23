# Plan

Tasks 1 to 5 leave play with the shipped content unchanged. Content validation refuses a nonzero ramp length until task 6, so neither content nor a mod can show a slope early, and positive-length fixtures live only in tests. The compatibility breaks are intended: task 1's new block fields change the structural schema digest and the protocol digest, so old saves are refused from task 1; task 2 then changes the save format and the protocol again. Later retunes of the values change only the content digest. Task 6 opens the gate and every surface agrees at once. This follows AGENTS.md's tracer rule: no knowingly wrong behaviour reaches main, and a slope is never drawn without being walked.

The owner chose the facets as the ground on 2026-12-23 (STATE.md, constraints). Steps 4 to 7 are stopped, and are planned again or dropped once a body's box against the facets is shown to work.

## Steps
- [x] 1. Core slope module and block fields: the model, fixed-point corners and query rounding, the footprint and point-height (with normal) queries, the activation gate, and the combined read radius with its cap (and any bound change it forces, to the owner if settled). Unit tests only, no server
- [x] 2. Ramp modes per voxel: first the reviewed storage contract (representation, worst and common cases, mode-only edits, capacities), then the store, codecs, chunk hash, save format, protocol, replication, predicted edits and rollback; dig and place write off
- [x] 3. Drawing: the reviewed encoding, the shader, the seams and the Agreements tests, by task/ramp-draw (U-WFCSE3UFX64EVSZY, closed at 4070dbc4). No bound grew and both page capacities stand; `SIDE_TRIM` went, and `NORMAL_RING` leaves a mesh a longest run of 15. The mesher takes block and mode from its job's slots, so a neighbour the job does not hold is unknown ground, never air
- [ ] 4. Movement and standing: the geometry query (footprint and point height) over every terrain view, unknown terrain kept unknown; walk, land, descend, head clearance, flight; slope-aware `stand` for spawn and saved poses; the rule for edits that change the surface under or into actors; server and prediction agreement
- [ ] 5. Rays and sight: aim, the server's re-trace, break, the placement rule, perception's walk; beams kept on voxels
- [ ] 6. Tracer: the gate opens and every natural block eases in content. Then the measured runs (`scenarios`, `scenario-world`), the demo and the client manual, the "what it taught" note and the milestone's direction review
- [ ] 7. The ramp tool: a player sets a block's mode (off, on with a length, default), predicted and acknowledged like any edit, the edit-overlap rule applied, with the manual updated

Steps 4 and 5 re-derive the row of each read they teach about slopes (`slope/reach.rs`, `consumers`), since the longest ramp counts today's reads. Navigation is not among them: it probes the ground too, and the activation gate of step 6 covers it.

## Children
Tasks, one per step, each on its own branch, coded by the coder role and reviewed by the reviewer role. Tasks 2 and 3 each open with a contract that the reviewer judges before code.

## Verification
- Slope shape and crack-free fine boundaries: unit tests of the module, at maximum length across chunk edges and corners
- Reach: maximum legal actor reach with maximum ramp length, across chunk corners, with neighbour edits
- One surface: tests that stand, walk, land, aim, break and place on the same slope, on the server and in prediction, including rejected predicted edits
- Spawn: players and mobs spawn on slopes and under overhangs with headroom; a saved pose inside a slope after a retune is recovered
- Edits under actors: a neighbouring actor and a low ceiling, for ordinary edits and tool edits
- Player work and modes: round trips through save, codec, hash and rejoin; marks made before the tracer, same-material replacement and retuning keep their meaning
- Content: the gate refuses a nonzero length before task 6; digest and save-restore tests after a retune; a new easing block added in content alone
- Drawing: top-layer ramps at frustum and sector edges; the fine/coarse seam after an edit and across a level transition
- Cost: `scenarios` and `scenario-world` on the reference machine against the standing budgets, and the `perf:` line in Harvest
- Hard edges: the one-voxel step and two-voxel wall tests still pass
