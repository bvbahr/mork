---
status: accepted
importance: structural
date: 2026-12-08
read_if:
  - you change how the suite runs tests
  - a test needs a process or a core to itself
  - you add a doctest
refs:
  - .config/nextest.toml
  - scripts/test.sh
---

# D-LBWFFPODJ6TRMWGB Rust tests run under nextest, one process a test

## Context
A failing assertion in a server test reaches the panic hook, which aborts the process on purpose so a panicking sim or network thread cannot leave a half-alive server. Under cargo test one abort ended the whole test binary, so one red test on CI hid every test after it. Some tests also need a process to themselves: the C API allows one live core per process, and the counting-allocator tests count every thread's allocations.

## Decision
The suite runs the Rust tests with cargo-nextest, which gives every test its own process, with a slow-test timeout that ends a stuck test; the longest tests start first. Test code holds no locks to serialise tests; a run of one test binary by itself is the only place that needs --test-threads 1, and says so where it applies.

## Why
One process a test keeps the deliberate abort and still names every failing test. It makes "the process to itself" the runner's property rather than a lock each test file must remember.

## Consequences
nextest runs no doctests, so the suite runs them in a step of their own, "rust doc tests" (`cargo test --doc --workspace`); today they are `Content`'s `compile_fail` fixtures (task/one-load). Process start-up costs a little per test.
