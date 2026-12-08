---
created: 2026-12-08
---

# B-JIGSNOXCL7GQDU6Q Cache or shorten the gcc analyzer build of the UI in CI

## Why
TODO: the need or problem, and who has it.

## Notes
perf. The gcc `-fanalyzer` UI build takes 94-132 s on every linux run, uncached; the largest fixed cost in the job after the Rust build (task/ci-timeouts).
