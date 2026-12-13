---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-13
success_criteria:
  - The cause of the bright spot the owner saw on a flat roof from afar (gone up close) is found and named, with a reproduction
  - The spot no longer appears at any distance, shown by before/after shots from the same far and near viewpoints
  - check and test pass
---

# task/roof-glow

## Purpose
The owner saw a bright, blurred spot on a flat grey roof from afar that is gone up close (shots `/opt/coding/share/mork/roof-glow/`): a far-view render defect the shared world's demo shows.

## Scope
In: finding the cause and fixing it where it lives.
Out: other far-view looks no one has reported.

## Context & constraints
Seen on the demo (main 6aba8deb, one-zombie content) at dusk or night. Candidates the records name: carried light blended across voxel corners (D-POPK6KKQKG2YHS3Z), coarse terrain meshes by distance (D-ZNEPML7YU2PGJMU4), fog by sky light (L-5GIKIV5HAOJP4F54), light rendered never darker than the sim (D-DN5S2O3ILYK6OQWP).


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
- 2026-12-13 initialized
- 2026-12-13 owner (drop 20261213-152319): weird 'light' spot on a flat grey roof that disappears when approaching; shots /opt/coding/share/mork/roof-glow/
- 2026-12-13 phase initialize → execute
