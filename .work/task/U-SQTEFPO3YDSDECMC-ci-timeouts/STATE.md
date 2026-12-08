---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - Each ci.yml job's timeout-minutes is a stated margin over a measured warm run, with the run ids in Evidence
  - CI green on the branch
---

# task/ci-timeouts

## Purpose
A hung CI job fails in minutes, not after 15

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-4HIJHV7WGT2HHLLC Tighten the CI job timeouts from a measured run

### Why
CI is the suite now (D-SC4FSQVV67QKFLLA), and both jobs keep the 15-minute timeout set before any run existed, so a hung job holds a runner for 15 minutes before it fails. A timeout a margin over the real run fails a hang in minutes.

### Notes
perf. The first green GitHub run (47376804089) took 2.5 min for linux and 1.8 min for windows cold. Measure a warm run (rust-cache restored), then set each timeout to a margin over it. The same pass can quiet zig's deprecated linker-optimization warning. (actionlint is already jactionlint.)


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
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
