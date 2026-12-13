---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you write or change a bench, a frame measurement or a scenario that reports timings
  - you compare or quote a measured number
refs:
  - tools/harness/src/stamp.rs
  - tools/harness/src/machine.rs
  - scripts/bundle.sh
  - scripts/scenarios.sh
---

# D-RD4M4XKIL3AKTVZI Every measurement records the machine, its load and the code it measured

## Context
Numbers were quoted without saying which GPU drew them, how busy the machine was or which code ran: the reference machine's display runs on its iGPU, agents build on shared hosts, and worktrees once ran each other's binaries.

## Decision
By the owner (2026-12-04): every benchmark and measurement records which hardware was active (CPU, and the GPU that drew, by renderer), the machine's load around the run, the git commit, and whether the checkout was clean (with a hash of the changes when not). A result without that record is not a measurement.

## Why
A number that cannot say what produced it cannot be compared with another, and the wrong GPU, a busy host or a dirty tree each move it more than the change under test.

## Consequences
One shared stamp writes the record, so benches cannot each describe themselves differently, and the client must report the GPU it drew on. Numbers already in records carry no stamp and are re-measured before budgets rest on them (D-NDLPFZEBKPAENHEZ).
