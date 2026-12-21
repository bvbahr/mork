---
phase: finalize
parent: U-QK36SQWLGL4C4XC2
owner:
  - BR
  - claude
created: 2026-12-16
success_criteria:
  - A pure core module derives sloped cells (four fixed-point corner rises and a diagonal) from blocks per the slice's DESIGN.md model, with unit tests of eligibility, shared corners, terraces, residual steps, two-block walls and maximum length across chunk edges and corners
  - It answers the highest surface over a footprint and the height and normal under a point, from the canonical triangles, with rounding specified and unknown terrain kept unknown
  - Blocks declare ramp length and which slopes they take as required, typed, validated fields; validation refuses a nonzero length outside test fixtures (the activation gate), and every shipped block states 0
  - The combined read radius (slope classification and side trims added to the farthest actor and ray reads) is derived, enforced as a cap, held against residency, prediction readiness and remesh, and tested with maximum actor reach and maximum ramp length together; any change it forces to a settled bound is raised to the owner, not made
  - Play with shipped content is unchanged; the structural and protocol digest changes are stated in the task's Evidence
---

# task/ramps-model

## Purpose
The core slope module of slice/ramps (PLAN step 1): the model, block fields, queries and the read radius, inert until the slice's tracer opens the gate.

## Scope
In: `core/src/world/slope` (model, shapes, reach), the block fields `ramp_length` and `slopes_from` through content, `MorkBlock` and the TypeScript schema, the activation gate, and the unit tests of all of it.
Out: any consumer of the module (drawing, movement, rays, sight, meshing), the per-voxel ramp mode storage (task 2), and any change to a settled bound.

## Context & constraints
- Nothing consumes the module, and the gate refuses a nonzero `ramp_length` in loaded content, so play with shipped content is unchanged.
- The model is skelly's ADR 0013 ported on integers: `world` denies float arithmetic.
- `MorkBlockTable` is 388 bytes (the two ramp fields are two of a block's six), past clippy's limit for passing by value, so `Residency::new` and `Sim::new` take it by reference.

## Next
Close.

## Evidence
- The cap follows the loaded content (success criterion 4; the reach sheet's `reach-rule`), and shipped content leaves 5 cells, bound by the player's 5 m aim. No residency, wait set or settled bound changed. A step holds `STEP_REACH_CHUNKS * 16 = 16` voxels past the faces of the actor's own chunk (D-4CXQJOFPTWSCCYRH). A slope needs `run` more beside a read (Chebyshev, diagonals too) and `READS_ABOVE_GROUND = 2` above it, so a consumer leaves `min(16 - beside, MAX_RUN)` cells if `16 - above >= 2`, else 0; the cap is the least over every consumer of every loaded kind (`slope/reach.rs`, `ActorsContent::ramp_cap`). `MAX_RUN = 16 - SIDE_TRIM (1) = 15` is what a chunk's mesh holds, and is all that `MorkBlock::validate` checks.

  | consumer | metres past a face, a voxel being 0.5 m | on ground not held |
  |---|---|---|
  | movement, beside | radius + the fastest horizontal speed of any mode (walk, flight, fly-through, climbing) / tick rate | the server does not step the actor (`holds_around`), a client's prediction answers `Unready` and defers |
  | movement, above | height + 2 step_height (a grounded walker lifts on x and on z in one tick) + the fastest upward speed (jump or a mode's climb) / tick rate | the same |
  | jump probes | beside as movement; above, the kind's own jump rise (`jump_apex_y`) + height, no higher than the 16 m neighbourhood `MAX_JUMP_NEIGHBOURHOOD_M`, and no lower than its two lifts | the same |
  | aim | reach beside, eye_height + reach above, and the voxel a face at exactly that distance opens | declines: `block(at)?` aims at nothing past ground not held |

  Shipped kinds at the shipped 30 Hz, as voxels beside/above:

  | kind | movement | jump probes | aim | run |
  |---|---|---|---|---|
  | `mork.body:player` | 2 / 7 | 2 / 6 | 11 / 14 | 5 |
  | `mork.bestiary:zombie_1` | 1 / 7 | 1 / 6 | 4 / 7 | 12 |
  | `mork.bestiary:bogling` | 1 / 7 | 1 / 6 | 4 / 7 | 12 |
  | `mork.bestiary:gorehorn` | 2 / 8 | 2 / 7 | 5 / 8 | 11 |

  The test content pack is also 5 (`mork.test:player`, aim). The review's arithmetic charged `terminal_speed` to the movement beside; terminal speed is a fall's, which never feeds horizontal velocity, so the figure here is smaller and the cap is the same. At the legal maximum reach (8 m) the aim alone passes what is held and the cap is 0, so content with such a kind and any ramp is refused.
- Enforcement: `ServerLocal::load` refuses a block whose run is past the cap at the server's tick rate, naming the block, the cap, the kind and the consumer. With the gate closed, `BlocksContent::validate` refuses every nonzero length first, so the cap's refusal is tested on the functions themselves until the gate opens. Residency and prediction readiness are the ring above; remesh is `MAX_RUN`.
- The speeds the cap counts bound a restored actor too. A save keeps a mob's velocity and a step only approaches a kind's speed, so a kind retuned slower would outrun its reads: `Sim::restore` holds each axis to the loaded kind's own (`movement::held_to_speeds`, across and up from the functions the cap reads, down the faster of a fall and those), one within them unchanged. A character enters at rest.
- Ground under a block neither solid nor air, as a ladder is, is hard flat ground (a run of 0): the corners it touches stay down, so it meets the open ground beside it at one height.
- Gameplay sight binds no cap, because nothing guarantees it held: its range is 3D from the eye, validation ties it to the sim's horizontal reach only, and a mob is guaranteed its step's chunks, not a full sim ring. A slope it needs and does not hold is unheld ground, which is opaque already (`Residency::opaque`).
- Digests against main (computed from the files' bytes; `identity.rs` and `protocol.rs` both list `content/blocks.rs`, the only source of either that differs): `STRUCTURAL_SCHEMA_DIGEST` fbb73c554679ce5f to 6746d776c233dca9; `PROTOCOL_DIGEST` 570dabf4920e65d0 to bfc4e47f8f3400ba. The new fields are tunable, so no stored data changes meaning; the content's full digest moves for every set, as it holds the new fields.
- On be01778e (the code as handed over): `mise run check` and `mise run analysis` pass, and `timeout 10m mise run test` passes, 1826 tests with 21 skipped, nextest 78 s, whole suite 187 s against a budget of 151 s at a load of 32 to 51, on the build host, which is unmeasured and whose time is judged only by `mise run test --measured`. The 40 tests the task adds (35 in `world::slope::tests`, 1 in `world::block`, 3 in `content::blocks`, 1 in the server's `sim`) run in well under a second together and start no server.
- Merged as d6086c04: the reviewer's last word is that nothing is open, the merged tree's CI run 50914566002 (Linux, Windows, and the run on Windows) is green, and so is main's, 50917354730.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: the longest ramp follows the loaded kinds' own reads (D-QZISIUP3SJF32466)
- [x] backlog (B-WWIQH6MH24QLKADM): pre-existing defect: `MorkHabitus::validate_against_tick` charges one `step_height` of vertical reach, but a grounded walker lifts on both x and z in a tick (`movement.rs` `walk`, `step`) and a jump does not stop them, so a legal actor (4 m tall, 1.5 m step, 60 m/s jump) can put its head in the seventeenth voxel above its chunk, outside what a step holds. The cap's derivation counts the second lift itself, so the validation is not changed by this task.
- [x] backlog (the slice's PLAN, after its steps): the reads the cap counts are those of today's consumers. Navigation probes the ground too and is not among them, and movement, rays and sight change when they meet slopes: each slice step that does so re-derives its row in `slope/reach.rs`, and the activation plan's navigation gate covers navigation.
- [x] backlog (settled in task/ramp-modes' contract): `RampMode` and `Voxel` are the model's own types until task 2 stores modes; task 2 confirms where they live and what the default rule is (`Off` in the air over a cell with no mark of its own keeps it square).
- [x] backlog (the slice's PLAN, step 3): `SIDE_TRIM = 1` is assumed for the mesh's side-face trims; step 3 (meshing) confirms or changes it, and with it `MAX_RUN`.
- [x] learning (dropped into the closing commit, as clippy says it to whoever meets it): `MorkBlockTable` passes clippy's 256-byte `large_types_passed_by_value` limit at 5 bytes a block, so a further block field is no longer free in the server's signatures.
- perf: the module is not used yet. A cell's slope classifies its own column and the (2 * longest + 1)^2 columns of its window, up to three voxel reads each (the ground, the one above it and the one over that), and derives its four corners and the cell's middle, which picks the diagonal, with a scan of that window each, with no caching and no allocation (fixed arrays on the stack); a consumer that asks per frame or per probe needs a batch or a field builder, which is for tasks 3 and 4 to measure. The cap is derived once, at content load. No measurement was taken, as nothing runs the module.

## Log
- 2026-12-16 initialized
- 2026-12-16 phase initialize → execute
- 2026-12-16 slope model, queries, block fields, gate, tests and the read-radius derivation written
- 2026-12-16 second review: movement counts a second lift, sight leaves the cap as availability-dependent, the derivation's inputs are stated, and real movement and jump-probe walks test the extrema
- 2026-12-16 review fixes: the read radius derived per consumer, the aim's endpoint counted, a rise's half rounded up, and tests for a residual step, warped cells and parameterised bounds
- 2026-12-21 brought up to main, and the cap made to follow the loaded content
- 2026-12-21 review fixes: restored velocities held to the loaded kind's speeds, covered ground hard, neighbour edits across the chunk's corner and edge ownership tested
