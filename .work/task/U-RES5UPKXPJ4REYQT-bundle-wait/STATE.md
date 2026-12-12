---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - measure-test's bundled case waits on bundle.sh's wait line, with no fixed window and no shared stale marker
  - three consecutive loaded whole-suite runs on gpc21 pass with no rerun
---

# task/bundle-wait

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-DK4TGFGXNF4FHYD2 measure-test's bundle case gives bundle.sh a fixed 10 s to reach its wait

### Why
scripts/measure-test.sh's `bundled` gives bundle.sh a fixed 10 s to reach its wait on the build lock, then lets the lock go either way. On the build host under load (2026-12-11, load average 31) bundle.sh had not reached it in time, so the case failed with the right refusal but no waiting line. A bound on time is a guess at the machine's speed; the case should wait on bundle.sh reaching its wait.

### Notes
Log: merge-ans-test3.log in the build host's build folder (regenerable, may be gone).
Failed again at load 17 in task/size-trend. Wait on bundle.sh's wait line through waitfor, with no fixed window.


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
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
