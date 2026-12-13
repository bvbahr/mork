---
created: 2026-12-11
---

# B-OR5TBSTDW5PE2OA5 The trial test's SIGTERM-ignoring run is not ended in time under host load

## Why
`a_trial_reruns_a_void_rung_walks_to_its_limit_and_writes_its_report` (tools/harness/tests/trial.rs:68) failed once at load average about 22, "what the 32 m run left, ignoring SIGTERM, was made to end", passing on rerun (log `merge-digest-test.log` in the build host's scratch). The harness's escalation from SIGTERM to SIGKILL, or the test's wait for it, has a fixed deadline that host load can outrun. Seen on the task/digest-gate merge.

## Notes
- D-XZPKTZAKR3B25SHE's rule holds for this deadline, which is none of its named margins: "One that flakes moves to a measured figure; it gains no slack". Fix it by a wait ordered by events (the run's end as the harness sees it), not by a longer deadline or a rerun. Overarching review 36, finding 4.
- Overlaps with B-NR6TG2GNWA4IRIYX (same `sleep 4243` test under concurrent host load): address both when touching `tools/harness/tests/trial.rs`.
