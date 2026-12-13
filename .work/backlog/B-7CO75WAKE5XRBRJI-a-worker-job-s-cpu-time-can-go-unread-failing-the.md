---
created: 2026-12-14
priority: '1'
---

# B-7CO75WAKE5XRBRJI A worker job's CPU time can go unread, failing the clean-link world test on CI

## Why
Main went red at the predict-walk merge (d0e41cac, run 49177733069, attempt 2):
- `world::clients_agree_on_every_chunk_after_edits_on_a_clean_link` failed its assertion that every worker job's thread CPU was read (`server/tests/world.rs#run`): 268 service samples against 269 latency samples.
- It was seen once on CI's linux runner. Every other test passed.

Either a job can finish without its CPU read, which would be a measurement gap the frame and world budgets rest on (D-CBCY4M2MH23FPM7A), or the test reads the two distributions at a moment when one job is half-recorded. A red main teaches re-running reds, so this is priority 1.

## Done-when
- The cause is named: where a job's thread CPU read can be skipped or raced (`capi/src/state.rs#worker_timings` and the worker's timing path), with a test that fails on it.
- The fix holds: the service and latency counts agree by construction, or the test reads them only once both are complete.

## Notes
- Not yet known whether predict-walk task 2 (d0e41cac) made it likelier, since it changed the client's pump.
