---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - the per-block check returns its own reason; the content caller names the block by its key and the table caller by its id, with no message parsing
  - tests check the key in the message for both emission faults and the opacity fault
  - CI green
---

# task/block-key-reasons

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-UTNSYI7UAKWH5JEE Name an invalid block at the boundary that knows its key

### Why
core/src/content/blocks.rs's validate turns the block table's numeric ids back into content keys by replacing "block {id} " in the table's English message. core/src/world/block.rs says both "block {id} is opaque" and "block {id}'s emission …", and only the first matches, so a block with too much emission is reported by its number, not the key the modder wrote. The caller owns the identifying prefix (D-P47MGYQK4IQPVQZO); parsing prose for it is the wrong shape.

### Notes
- From overarching review 7 (F3). The per-block check returns its own reason; the content caller adds the key and the table caller the id. Test the key for both emission faults (the test at core/src/content/blocks.rs checks only is_err() for excess emission).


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
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
