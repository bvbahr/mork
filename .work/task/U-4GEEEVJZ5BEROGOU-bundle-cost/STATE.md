---
phase: initialize
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'TODO: observable outcome that proves this unit is done'
---

# task/bundle-cost

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-EUUGFBCFZL2CCRLN perf: measure the bundle archive's size and the packaging's time

### Why
perf (task/trial-driver). Nothing measures the bundle archive's size, nor the time `mise run bundle` (scripts/bundle-archive.sh) and trial.sh's results archive (`trials-<host>-<name>.tar.gz`, rewritten after every trial) take, so the packaging's cost is unknown before the owner's machine runs it.

### Notes
Measure both on the build host and the reference machine and record them: the archive's bytes, `mise run bundle`'s wall time cold and with the build already made, and trial.sh's archive step after a full view trial. Related: B-QC7NA3U4P2F2E7IH (shrink the deploy bundle).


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
- 2026-12-11 initialized
