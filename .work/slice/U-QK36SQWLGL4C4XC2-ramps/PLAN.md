# Plan

Tasks 1 to 5 merge with no change in behaviour: no content sets a ramp length, and no tool writes a mode, so nothing slopes in play. Task 6 turns ramps on, and every surface agrees at once. This follows AGENTS.md's tracer rule: no knowingly wrong behaviour reaches main, and a slope is never drawn without being walked.

## Steps
- [ ] 1. Core slope module and block fields: the model, fixed-point corners, the read radius and its cap, typed and validated content. Unit tests only, no server
- [ ] 2. Ramp modes per voxel: store, codecs, chunk hash, save format, replication, predicted edits and rollback; dig and place write off
- [ ] 3. Drawing: the encoding inside the single paged draw, the shader, conservative culling, page capacity and the Agreements tests, proven with test content
- [ ] 4. Movement: the geometry query over every terrain view; walk, land, descend, head clearance, flight; server and prediction agreement
- [ ] 5. Rays and sight: aim, the server's re-trace, break, the placement rule, perception's walk; beams kept on voxels
- [ ] 6. Tracer: every natural block eases in content. Then the measured runs (`scenarios`, `scenario-world`), the demo and the client manual, the "what it taught" note and the milestone's direction review
- [ ] 7. The ramp tool: a player sets a block's mode (off, on, length), predicted and acknowledged like any edit, with the manual updated

## Children
Tasks, one per step, each on its own branch, coded by the coder role and reviewed by the reviewer role.

## Verification
- Slope shape and crack-free boundaries: unit tests of the module, at maximum length across chunk edges and corners
- One surface: tests that walk, land, aim, break and place on the same slope, on the server and in prediction, including rejected predicted edits
- Player work and modes: round trips through save, codec, hash and rejoin, and tests of dig, place and the tool
- Content: digest and save-restore tests after a retune; a new easing block added in content alone
- Cost: `scenarios` and `scenario-world` on the reference machine, the `perf:` line in Harvest
- Hard edges: the one-voxel step and two-voxel wall tests still pass
