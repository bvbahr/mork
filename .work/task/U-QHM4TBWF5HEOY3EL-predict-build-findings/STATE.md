---
phase: execute
parent: U-MTZREF7D7WPMUOWO
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - scenario-world's walk.network.live_bytes_growth reads, its cause explained, and the network group's live bytes judged without a refused figure or a hidden shrink
  - the builds report line names each unjudged build's cause, so a run says why a build went unjudged
  - frame-build's unjudged builds and shown-slot waits are explained from the run's logs or a local repro, with a proposed fix the lead can put to review
---

# task/predict-build-findings

## Purpose
Step 4's measured runs on the reference machine (af39b39c) showed two things to settle before the owner plays predicted builds: scenario-world exited 1 because its figure reader refuses walk.network.live_bytes_growth -2394 bytes (0 in every earlier run), and frame-build's builder left 20 of 45 builds unjudged and waited up to 2.25 s (10 waits, 7.2 s in all) for a shown slot.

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
