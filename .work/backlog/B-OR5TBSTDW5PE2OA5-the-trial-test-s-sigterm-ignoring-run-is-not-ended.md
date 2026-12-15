---
created: 2026-12-11
---

# B-OR5TBSTDW5PE2OA5 The trial test's SIGTERM-ignoring run is not ended in time under host load

## Why
`a_trial_reruns_a_void_rung_walks_to_its_limit_and_writes_its_report` (tools/harness/tests/trial.rs:68) failed once at load average about 22, "what the 32 m run left, ignoring SIGTERM, was made to end", passing on rerun (log `merge-digest-test.log` in the build host's scratch). The harness's escalation from SIGTERM to SIGKILL, or the test's wait for it, has a fixed deadline that host load can outrun. Seen on the task/digest-gate merge.

## Notes
- D-XZPKTZAKR3B25SHE's rule holds for this deadline, which is none of its named margins: "One that flakes moves to a measured figure; it gains no slack". Fix it by a wait ordered by events (the run's end as the harness sees it), not by a longer deadline or a rerun. Overarching review 36, finding 4.
- Absorbed B-NR6TG2GNWA4IRIYX: the same test proves its run left nothing behind by looking for a `sleep 4243` anywhere in /proc, so another checkout running the suite at the same moment fails it without any fault in the trial (the task/poll-subtree merge, U-3WTB5CTBAC2SBPKF, 2026-12-11, three worktrees; then passed alone and 10 of 10 under `--stress-count`). Make the leftover process the test's own: a marker unique to the run (its folder or pid in the argument), or a look only under the run's subtree.
- 2026-12-15 backlog cull: if the trial test leaves the suite, drop this item with it.
