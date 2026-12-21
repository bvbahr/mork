---
phase: execute
parent: U-QK36SQWLGL4C4XC2
owner:
  - BR
  - claude
created: 2026-12-21
success_criteria:
  - DESIGN.md settles the representation, its allocated and encoded worst cases and common case, overflow, mode-only edits, save, hash, wire, prediction and tests, and the reviewer has judged it before any code
  - A chunk without modes costs nothing on the wire and in the save, and every capacity is declared and counted in the permanent block
  - Dig and place write off, an explicit mode is kept as written, and round trips through save, codec, hash, rejoin and a refused predicted edit are tested
  - Play with shipped content is unchanged, and scenarios and scenario-world on the reference machine stay within the standing budgets
---

# task/ramp-modes

## Purpose
A voxel's ramp mode is real state: stored, versioned, hashed, saved, sent and predicted, inert until the slice's tracer opens the gate (PLAN step 2).

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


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
