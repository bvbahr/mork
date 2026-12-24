---
created: 2026-12-15
priority: '1'
---

# B-Y24TB653ZKTTFV66 measure-test's --harness-build case reads the host's real CPU and goes void on a loaded host

## Why
scripts/measure-test.sh's --harness-build case (suite-measure.sh --harness-build on an older commit) runs the real void judge, which reads this host's own CPU. On the build host, loaded by parallel agents, other processes passed 100 % and the case exited 3, failing the suite on a change that did not touch it (devtools-playtest's merge, 2026-12-15). A test of the glue must not depend on the load of the host it runs on.

## Done-when
- the case judges stand-in CPU figures, as the other measure-test cases do, and passes on a loaded host

## Notes
Seen in the same merge: main's content folder lost the new playtest set and kept the deleted devtools-denied during a suite run, as if a second content compile from the old tree ran concurrently, though content.sh holds a lock. Not reproduced; watch for it.
- 2026-12-15 backlog cull: priority cleared, as the cull ranks game-facing work first; pick it up when the case fails a merge again.
- 2026-12-22: failed a merge gate again (task/ramp-modes, others 102.9 %), and it runs before the game's tests, so none of them ran. Rerun until it is fixed.
- 2026-12-24: voided two of three suite runs of task/straight-walk (load 50 to 60), and with two coders at work on this host it will go on. It blocks the horde's merges, so it is next as the one support item once a slot is free.
