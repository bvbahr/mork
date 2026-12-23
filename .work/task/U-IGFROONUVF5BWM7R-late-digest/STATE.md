---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - 'A digest older than what the client has already been told of a chunk never makes that chunk current: a test drives a failed install followed by a delayed digest, and fails without the fix.'
  - 'A chunk so held is read by no prediction until it is current again, and is always asked for or healed: no order of digests, edits and failed installs leaves it stuck.'
---

# task/late-digest

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-D7OAZXGAZPYV6UDR A digest that comes late makes a chunk current again though a newer edit of it was heard

### Why
Prediction then walks on a block the client has been told is gone, until the next digest or the chunk sent whole.

### Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

### Notes
- Hold a chunk at 1, hear a digest of 4, let the install of 4 fail, then get a delayed digest of 1: `reconcile` in core/src/replica.rs finds the held version equal to the server's word and clears `needs_full`. A failed install forgets the server's word, so nothing says that 4 was ever told.
- It takes a failed install and a reordered digest in one chunk. Main did this before task/late-edit (seen on main at d1b0bcac).
- Found by the verification of task/late-edit (2026-12-23, briefs/late-edit-verify-result.md on the shelf), rated high there.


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
