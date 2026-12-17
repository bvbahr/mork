---
phase: execute
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-17
success_criteria:
  - 'Rejection criteria written before measuring: whole-suite turnaround, runtime-sensitive scenarios, disk use'
  - An isolated local iteration mode in build.sh, never used for review candidates, CI, bundles, deploys or measured runs
  - Representative edits, cold and warm builds, whole-suite turnaround, runtime-sensitive scenarios and disk use compared against the canonical build; adopt or reject by the criteria written first
---

# task/incremental-trial

## Purpose
The owner chose to trial incremental release builds for local iteration now (drive-calls/2026-12-17-suite-cost): one warm Rust rebuild after a one-line edit took 15.7 s, 1.7 s incremental, unmeasured for the C build, the suite's features and runtime speed.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
Tolerances approved (see Log). The plan at a47ea5a2+ on worktree-agent-a68a5e9ef1c2136d3 merges as records, then the trial runs when the support slot frees (suite-provisions holds it).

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
- 2026-12-17 initialized
- 2026-12-17 phase initialize → execute
- 2026-12-18 owner (drive-calls/incremental-trial, 2026-12-18): payoff net-cycle, timing fifteen (payoff 15 %, regression 15 %), disk reserve (25 % free, growth 5 %), cold-start in-cycle
