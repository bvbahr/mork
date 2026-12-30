---
phase: execute
parent: U-PCVPSGR2BQ3ZLP6E
owner:
  - BR
  - claude
created: 2026-12-30
success_criteria:
  - 'milestone/vehicles has a PLAN.md: its slices in order, each with the run on the reference machine that judges it, reviewed'
  - 'A decision names the physics engine and its precision, after a probe on the new ground on the reference machine of what the spike left open: time, allocation and save, each against a limit written down first'
  - The calls that are the owner's are on one sheet, each with a recommendation
---

# task/engine-choice

## Purpose
Vehicles, loose bodies and wrecks need a physics engine that holds them on the new ground. This task finds out which, at which
precision and at what cost, and then plans the milestone's slices from what it found.

## Scope
In:
- whether stock Rapier keeps crates, a car's body and wheels out of walls, tunnel roofs and trunks: the first step, with its cases
  and rules in `vehicles/strikes.md` on the shelf
- after it, planned anew from what it finds: load, memory, saves and the whole tick, each against a limit written down first
- the owner's calls on one sheet, and the milestone's PLAN.md
Out:
- anything that goes to main: the probe is thrown away, its figures stay here
- vehicles as content, seats, prediction over the network: the slices after it

## Context & constraints
- The first plan had a ground of our own inside the engine's collision code. Its review and the check after it turned that down
  (`briefs/engine-choice-verify-astra.md` on the shelf), so the ground is now the drawn surface as Rapier's own triangle meshes.
- What the earlier spike measured is in the milestone's Evidence.
- The founding decision names Rapier with 64-bit numbers (D-EXHBTKQYWWCHTYMC), so another precision is the owner's word.
- Rapier allocates in every step: allowed only as a named and measured exception (D-PSG42SGCEEZ762OS, D-NQZOY45L24TQMRQ7).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
- The strike test (`vehicles/strikes.md`) is being built on branch task/engine-choice. It was reviewed, and may be built since the
  corrections its check named are in.
- The owner's sheet is out since 2026-12-30: `drive-calls/2026-12-30-vehicles-and-light.ask.json` on the shelf, eight questions. Six of them are
  this milestone's (how-many, server-time, small-numbers, jolt, car-slope, four-wheels). The strike test waits for none of them.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
