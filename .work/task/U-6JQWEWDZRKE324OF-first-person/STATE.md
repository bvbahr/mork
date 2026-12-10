---
phase: execute
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - the own player has its own actor row, drawn as the doll in first person; mork_core_actors_pump takes a nullable first-person eye (position, yaw, pitch), and with none the actors draw as before
  - the camera anchors horizontally at the posed eye and the bones DESIGN §4 names collapse, so no part of the head is seen from inside it; the check of the eye against the camera holds at content load, not only in a test
  - the own break or place plays the action layer on the click, before the server's echo, and the echo does not replay it
  - 'the sweep test passes: over the pitch range and the gaits, nothing the collapse hides is drawn in front of the camera'
  - 'shots linked through dert: ahead, down at the legs, walking, digging, placing; CI green on the branch'
---

# task/first-person

## Purpose
Avatar step 6 (slice/avatar PLAN and DESIGN §4): the own player is drawn as the full doll in first person, with the camera at its posed eye, and its own action shows at the click.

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
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
