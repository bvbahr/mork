---
created: 2026-12-11
---

# B-NR6TG2GNWA4IRIYX The trial test's leftover check sees other checkouts' runs

## Why
The harness's trial test `a_trial_reruns_a_void_rung_walks_to_its_limit_and_writes_its_report` (`tools/harness/tests/trial.rs`) proves its run left nothing behind by looking for a `sleep 4243` anywhere in /proc. Another checkout running the suite at the same moment starts the same `sleep 4243`, so the test fails without any fault in the trial. It failed that way once on the build host while three worktrees ran their suites (the task/poll-subtree merge, 2026-12-11), then passed alone and 10 of 10 under `--stress-count`.

## Notes
- The fix would be to make the leftover process the test's own: a marker unique to the run (its folder or pid in the argument), or a look only under the run's subtree.
- Where it came from: the task/poll-subtree merge (U-3WTB5CTBAC2SBPKF); like B-EMEVXT7YPIUHKKVM and B-DK4TGFGXNF4FHYD2, a fault of the loaded build host's shared state, not of the change.
- Overlaps with B-OR5TBSTDW5PE2OA5 (same `sleep 4243` test under concurrent host load): address both when touching `tools/harness/tests/trial.rs`.
