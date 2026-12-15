---
status: accepted
importance: structural
date: 2026-12-11
read_if:
  - you count allocations in the client or in tests
  - you install a global allocator
refs:
  - heap/src/lib.rs#CountingAllocator
  - scripts/build.sh
  - test-support/src/lib.rs
---

# D-VAAD24RDEIIVB3Y6 The process's heap totals are one leaf crate, mork-heap, installed in the shipped client under a feature

## Context
The shipped client counted no allocation; test-support's counting allocator was the tests' alone. slice/perf-hud (U-GEEC7FCEUHFLLWEH) needed the Rust heap's counts in the client's rows.

## Decision
The process's heap totals are one leaf crate, `mork-heap`, depending on nothing. The client's library installs its allocator only under the `heap-counts` feature, which the client's build names; test-support counts its process totals through it, keeping its own thread groups on top.

## Why
One counting mechanism, not a second beside the tests'. Not in the core: the core's tests install test-support's allocator, so the dev-dependency cycle would link two copies of the core and two sets of totals. Behind a feature, because a server test binary links the client's library and installs test-support's allocator, and a process has one.

## Consequences
Allocation by code owner would build on this mechanism (B-HFQL4VYHNZAJF3MU, not pursued). The suite's play run fails unless the shipped library counted an allocation, so a build without the feature is caught.
