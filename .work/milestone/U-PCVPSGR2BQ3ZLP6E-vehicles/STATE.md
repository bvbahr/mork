---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - mork1ag2
created: 2026-12-15
success_criteria:
  - Natural ground eases its one-block rises into slopes that drawing, movement, rays and sight meet as one surface, and a player can set a block's ramp mode
  - A player drives a vehicle defined in content over eased terrain, simulated by the server and seen by every client
  - Bodies rest and tumble on the terrain, simulated by the server, by a physics engine a decision chooses before the bodies slice
  - A player goes prone and lies along the ground beneath them
  - Each slice names the measured run that judges it, and its figures are within the standing budgets or budgets the owner rules before the slice closes
---

# milestone/vehicles

## Purpose
Vehicles, bodies and a prone player meet voxel terrain: they drive, rest and lie on it. Skelly's drive spike found that cars stop at a voxel step (its ADR 0013), which is why eased terrain comes first (owner, 2026-12-15, ramps sheet).

## Scope
In:
- eased terrain (slice/ramps), first, because every later slice stands on its surface
- vehicles built from content, driven over that terrain
- physics bodies on the terrain, by an engine a decision chooses first
- the prone stance
Out:
- pathing for actors (milestone/horde)
- manufactured blocks and roads, beyond the ramp rule the owner set for asphalt (eased by default)

## Context & constraints
- The owner opened and started this milestone on 2026-12-15, on the ramps sheet (gpc21:/opt/coding/share/mork/ramps/ramps.ask.json), where ramps' scope was ruled "with vehicles"
- Rapier is named in the founding decision (D-EXHBTKQYWWCHTYMC, "deterministic f64 rapier") and allowed as an allocation exception (D-PSG42SGCEEZ762OS), but no decision has chosen it yet. The shared-world review (review-whole-picture.md beside milestone/shared-world) keeps walkers on a kinematic box in the core, with rapier only once bodies need it. Choosing rapier, and its precision against f32 chunk-local positions, is this milestone's decision, made before the bodies slice
- Skelly is the reference: its ramps (ADR 0013), its drive spike's vehicle models and its groundLie prone fit, at https://github.com/roobie/skelly


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-15 initialized
- 2026-12-15 phase initialize → execute
- 2026-12-17 darg-meta-lead-1's vehicles brief (Rapier, cast wheels, predicting nearby cars, a two-car impaired-link test) reviewed by astra: Rapier as first candidate probed before the engine decision, cast wheels as the first model, remote easing kept pending a separate decision, the two-car test accepted; owner's calls on drive-calls/2026-12-17-vehicles-brief
- 2026-12-17 owner (drive-calls/2026-12-17-vehicles-brief): the amended plan after ramps — probe Rapier 0.36.0 as first candidate (precision in a local physics frame, seams, save and replay, allocation) and record the engine decision before bodies; authoritative bodies, then one content-defined car with cast wheels as the first model; a two-car test comparing easing with experimental prediction over the impaired link before settling wheels or prediction. Owner's note: Rapier supports f32, not shipped by default — the f32 build is the rapier3d crate (0.36.0 exists; skelly's alternate lock pins it), so the probe compares rapier3d and rapier3d-f64. Remote prediction: keep easing, decide after the two-car test, as a netcode decision of its own. Sim-thread allocation: decided with the engine decision, on the probe's figures.
