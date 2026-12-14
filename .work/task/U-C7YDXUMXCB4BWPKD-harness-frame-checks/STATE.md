---
phase: execute
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - Every test of DESIGN.md passes, and the ones marked written first were seen to fail before their code
  - rg finds no live reference to a deleted script or frames_check* outside .work history
  - Locally, MORK_SOFTWARE_RENDER=1 harness run passes doll-grounded, sky-day, glow and coarse-look-48 (shots in its viewpoints folder), and darkened-actors passes by failing; each stamp is ended and the verdict printed before any failure
  - CI is green, Scenarios included, running the same nine check runs
  - check and analysis each within 60 s with local totals before and after; timeout 10m mise run test within 151 s; the new integration tests start no Xvfb and use no sleeps
---

# task/harness-frame-checks

## Purpose
Move the stamped-run gate and a frames runner into the harness, and run the 19 frame check and evidence runs (doll-grounded, glow, sky, darkened, coarse-look) from its run table, deleting their five scripts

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

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
