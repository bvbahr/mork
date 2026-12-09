---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - a measured run waits for a quiet host before it takes the exclusive measurement lock, and judges the load again under it, so builds under flock -s are not blocked while it waits
  - 'the owner''s call holds: a measured run starts only on a quiet host (D-4DCUEZRCVRYPM5K4, quiet-rob1 = wait-quiet)'
  - the scripts' comments, AGENTS.md and the records that describe the wait say what the code does
  - CI green
---

# task/quiet-before-lock

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-UCR4M424T5FAWCH3 A measured run waits for a quiet host before it takes the measurement lock, and checks again under it

### Why
A measured run that waits for a quiet host while holding its host's exclusive measurement lock blocks every shared-lock build and the judged suite for as long as another project loads the host (40+ min on 2026-12-09), so agents' work stalls while the measurement gains nothing.

### Notes
- 2026-12-09: with another project loading rob1 (load 18 on 8 cores), mesh-p50's measured run held flock -x for 40+ min waiting for quiet, and every flock -s build (the keys-stop debugger, validate-one-way's targeted test) and the judged suite run queued behind it. scripts/test.sh's budget_wait_quiet waits while holding the lock by design (D-4DCUEZRCVRYPM5K4, owner quiet-rob1 = wait-quiet). Waiting before taking the lock, then judging the load again under it, keeps the owner's call (a run starts only on a quiet host) and lets builds through. Changes D-4DCU's mechanism, not its call; found by task/mesh-p50 and the lead's harness census.
- Related, not merged: B-AHDLGENGYCIIONZC judges every measured run by the host's load; this item, which blocks builds now, does not wait for it.
- From task/reference-machine: for deploy runs the wait belongs on the target, not on the build host (see B-AHDLGENGYCIIONZC's note). mesh-p50 hit this on rob1 2026-12-09: a measured run waiting for quiet under flock -x held every flock -s build for up to an hour.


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
