---
date: 2026-12-28
read_if:
  - you call a new core or server test passed
  - a test puts a building down by hand
refs:
  - core/src/world/buildings/compile.rs#place
  - core/src/world/ground/column_tests.rs
---

# L-HPPPQ7NNHRWF2CUT A test run with cargo test --release has not passed: its debug assertions are off, and the gate's profile has them

## Observation
Two new tests of task/roof-shape (4ffdc0553, and the one of cde0c1410) laid a house on odd coordinates. `CompiledLibrary::place` refuses those by a `debug_assert`: plans stand on even voxels on every axis. Both tests passed under `cargo test --release`, and only the gate, whose profile keeps debug assertions, found them out.

## Why it matters
A gate takes many minutes and a merge waits on it. So a new test is run once as the gate runs it before it is called passed: `mise x -- cargo nextest run -p <crate> -E 'test(<name>)'`, with no `--release`. A release run is for speed while the code is being worked out, and proves less.
