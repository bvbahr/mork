---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The terrain step's timing is split so a run names which part of a frame's terrain step spiked (pages copied, the pump's completions, or other)
  - That part is bounded per frame, with the bound's reason in the code
  - Three judged runs on the reference machine keep terrain's system.max under 3 ms, and terrain's GPU and the frame's p99 are no worse than the merge base's
  - mise run check and mise run test pass
---

# task/terrain-spike

## Purpose
One frame's terrain step took 3,368 us in a frame-unsynced visit, over the 3 ms system.max; the owner keeps 3 ms and treats the spike as a cost to fix (sheet scenario-breaches, system-max: fix-spike).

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
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
