---
created: 2026-12-11
---

# B-OR5TBSTDW5PE2OA5 The trial test's SIGTERM-ignoring run is not ended in time under host load

## Why
`a_trial_reruns_a_void_rung_walks_to_its_limit_and_writes_its_report` (tools/harness/tests/trial.rs:67) failed once at load average about 22, "what the 32 m run left, ignoring SIGTERM, was made to end", passing on rerun; log /scratch/agent1/mork/merge-digest-test.log. The harness's escalation from SIGTERM to SIGKILL, or the test's wait for it, has a fixed deadline that host load can outrun. Seen on the task/digest-gate merge.

## Notes
TODO
