---
phase: execute
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The trial driver's poll finds a rung run's processes by walking the supervisor's subtree through /proc/<pid>/task/<tid>/children, falling back to the full /proc scan where that file is absent, with the same coverage and cadence
  - A test proves the subtree walk finds a grandchild and a process started between passes, and the fallback finds the same set
  - A pass's CPU before and after, measured on the build host (and on the reference machine when it is free), shows the walk cheaper
  - mise run check and mise run test pass
---

# task/poll-subtree

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-YJNWLJNVBZNCWEA4 perf: the trial driver's poll walks the supervisor's subtree, not all of /proc

### Why
perf (task/trial-driver). The driver finds a rung run's processes by reading every process's /proc stat on each pass: 7.4 to 9.6 ms of CPU a pass on the reference machine, a pass every 250 ms (tools/harness/src/trial/rung.rs `POLL`), and every 20 ms while ending a run. The stamp counts it among others' share, about 3 % of one thread.

### Notes
Read less with the same coverage and cadence, e.g. walk only the supervisor's subtree through /proc/<pid>/task/<tid>/children, which the kernel keeps for each thread (CONFIG_PROC_CHILDREN), falling back to the full scan where that file is absent. The loop's exit rests on the supervisor's end, not on a pass, so a cheaper pass changes no guarantee.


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
- 2026-12-11 phase initialize → execute
