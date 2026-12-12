---
created: 2026-12-12
---

# B-L5AOQJTEEPPETLWC Check whether the doll watcher test fails under load

## Why
The loaded run's available log says SLOW, not why the watcher stopped or even whether it failed. A slow notice alone is not a correctness failure.

## Notes
- task/flake-hunt: capture the final result and diagnostics of server/tests/doll.rs#a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch under load at six threads before changing the test.
