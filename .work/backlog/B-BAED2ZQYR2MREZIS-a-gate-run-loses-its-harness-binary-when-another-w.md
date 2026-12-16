---
created: 2026-12-16
---

# B-BAED2ZQYR2MREZIS A gate run loses its harness binary when another worktree rebuilds the shared build folder The suite's 'build linux' step ran, then scripts/env.sh:121 found no cargo/debug/mork-harness in /scratch/<user>/mork/<hash>/, and the test task failed before any test ran (the Tick+BBR merge gate, 2026-12-16). The Tick+BBR coder saw an unexplained 'task failed' the same day, and the integrate coder named the shared build folder as a race. Worktrees of one checkout share one build folder, so a build in one can replace or remove the other's binaries mid-run. It has blocked a game merge's gate twice in a day, which is the cost.

Done when: a gate run's binaries cannot be replaced by another worktree's build while it runs (a folder per worktree, or a lock held for the run), and a merge gate run beside a worktree build passes.

## Why
TODO: the need or problem, and who has it.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
TODO
