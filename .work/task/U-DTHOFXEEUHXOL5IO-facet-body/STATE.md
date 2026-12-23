---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - 'A player''s and a mob''s box walk, land and stand, and a player''s jumps, on facets and on cut or placed blocks without sticking, sinking in or passing through: in low tunnels, at the seam between facets and blocks, at cliff edges and under roofs of rock, on the trial''s rough field and on a calm one, shown by tests that each fail with the fault they name'
  - On gentle natural ground a single block is walked up wherever it stands and two are a wall, for a player and for a mob that slides along a wall; or the owner is asked again with what was found
  - What a body does on ground past the steepness limit, going up, going down, jumping and falling onto it, follows one stated rule
  - The server's step and prediction's replay of the same input agree, over edits as well
  - What a body's step costs on facets is measured against today's on the same machine, for one player and for 256 hunters, against a limit written down before the first run, and the choices that would make it cheaper are weighed
---

# task/facet-body

## Purpose
Show that a body's box can move on facets at all, before anything else of the faceted ground is built (D-BBQJOQ6UQIO44Q34).

## Scope
In:
- the shape a body meets: a voxel's part of the field where it is unmarked, a whole cube or nothing where it is marked (D-BBQJOQ6UQIO44Q34)
- walking, landing, standing, jumping and stepping up on it, for a player and for a mob in the full tier, and the questions beside the step: whether a body overlaps the ground, what it rests on, what bears it
- a rule for ground past the steepness limit, and a step that counts blocks
- what it costs, and what could make it cheaper
- what a mob in the reduced tier would read to stand on the same ground, as a design; its code is slice/faceted-ground's
Out:
- anything a player of main meets: main's step on main's voxels stays as it is, bit for bit
- the generator, drawing, rays, digging, the wire and the save (slice/faceted-ground)
- a car (milestone/vehicles)

## Context & constraints
- The step is one pure function every actor and prediction's replay share, and a replay on another host has to land where the server's step did: basic f32 arithmetic in a fixed order, no host trigonometry (core/src/movement.rs, D-PEN2IMC2LDAPWBO2, D-276Z5EFVMZJ73CIW).
- The trial's field and its rules for digging and placing are on task/look-ground (core/src/look_ground), in f64 and not to be merged. Its walk follows the height under one point, so it says nothing of a box.
- task/look-study's DESIGN.md, "The ground", holds the design and what the trial left open.
- slice/tiers and slice/bashing work in the same code on main, led by mork-lead-2. This is proved on a branch beside them.
- The owner, 2026-12-23: up to 50 degrees, players and zombies alike; a single block is walked up and two are a wall; "let's also measure and see if there are choices we can make to improve performance".


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
A design (DESIGN.md, PLAN.md), read by the reviewer, before code.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
