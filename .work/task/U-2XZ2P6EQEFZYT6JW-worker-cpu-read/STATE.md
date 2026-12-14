---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - 'The cause is named: where a job''s thread CPU read can be skipped or raced (`capi/src/state.rs#worker_timings` and the worker''s timing path), with a test that fails on it.'
  - 'The fix holds: the service and latency counts agree by construction, or the test reads them only once both are complete.'
  - the cause of a worker job's unread CPU time is named, with a test that fails on it
  - the worker pool's service and latency counts agree by construction, or the world test reads them only once both are complete
---

# task/worker-cpu-read

## Purpose
Main went red once on a worker job whose thread CPU went unread; a red main teaches rerunning reds

## Scope
In: worker timing recording, snapshot and clear paths (`core/src/workers.rs`, `capi/src/timings.rs`) and deterministic unit tests in `mork-core` and `mork-capi`.
Out: changing `Histogram::totals` (stays lock-free per D-I5GSIHYGAOW5AU7W), adding a server test, or changing `server/tests/world.rs`.

## Context & constraints
- `Pool` lives in the client-lent process block (D-PSG42SGCEEZ762OS): recording allocates nothing, and `Timings::begin_frame` keeps its lock-free `Histogram::totals` reads (D-I5GSIHYGAOW5AU7W).
- Unreadable thread CPU (`thread_cpu::since` returning `None`) must stay uncounted in `service` while `latency` still counts, so `server/tests/world.rs#Scenario::run` still detects a broken thread-CPU clock.

### Origin
Promoted from backlog: B-7CO75WAKE5XRBRJI A worker job's CPU time can go unread, failing the clean-link world test on CI

### Why
Main went red at the predict-walk merge (d0e41cac, run 49177733069, attempt 2):
- `world::clients_agree_on_every_chunk_after_edits_on_a_clean_link` failed its assertion that every worker job's thread CPU was read (`server/tests/world.rs#run`): 268 service samples against 269 latency samples.
- It was seen once on CI's linux runner. Every other test passed.

Either a job can finish without its CPU read, which would be a measurement gap the frame and world budgets rest on (D-CBCY4M2MH23FPM7A), or the test reads the two distributions at a moment when one job is half-recorded. A red main teaches re-running reds, so this is priority 1.

### Done-when
- The cause is named: where a job's thread CPU read can be skipped or raced (`capi/src/state.rs#worker_timings` and the worker's timing path), with a test that fails on it.
- The fix holds: the service and latency counts agree by construction, or the test reads them only once both are complete.

### Notes
- Not yet known whether predict-walk task 2 (d0e41cac) made it likelier, since it changed the client's pump.


## Next
Wait on dispatched CI for `task/worker-cpu-read` and record its run id.

## Evidence
- **Cause:**
  - `core/src/workers.rs#Pool::timings` took two uncoordinated, lock-free `Histogram::snapshot` scans in sequence (`self.service.snapshot()` then `self.latency.snapshot()`, each scanning 2,240 `AtomicU64` buckets in `core/src/metrics.rs#Histogram::snapshot`) while workers in `core/src/workers.rs#work` recorded `service`, the job-kind histogram, and `latency` in separate calls with no synchronisation against snapshots.
  - In `server/tests/world.rs#Scenario::run`, `settle` waits only for chunk voxel agreement (`ScriptedClient::held`), not for follow-up `Task::Mesh` or `Task::Column` jobs queued by `core/src/replica.rs#Replica::complete` and `Replica::advance` (including `Scenario::measure`'s `client.view()` pump), so `self.clients[0].worker_timings()` (`capi/src/state.rs#CoreApi::worker_timings`) ran while workers were still finishing jobs. Any job recorded after `service.snapshot()` passed its bucket and before `latency.snapshot()` passed its bucket landed in `latency` without `service` (producing 268 vs 269); the reverse interleaving yields `service > latency`.
  - `core/src/workers.rs#Pool::clear_timings` and `capi/src/timings.rs#Timings::clear` likewise cleared worker histograms one by one without excluding concurrent recording, allowing a job to be half-cleared across `service` and `latency`.
  - Audited every path in `core/src/workers.rs#work`: no early return, cancelled job, failed job, or mismatched job skips either histogram. The only path that records `latency` without `service` is `thread_cpu::since` returning `None` (`core/src/workers.rs#Pool::record_job_timings`), which intentionally leaves `service` uncounted so a broken thread-CPU clock stays visible.
- **Fix:**
  - Added `timing_gate: RwLock<()>` to `core/src/workers.rs#Pool`. Workers take the shared side (`read`) in `Pool::record_job_timings` (concurrent workers do not block each other; `Histogram` atomics serialise writers), while `Pool::timings` and `Pool::clear_timings` take the exclusive side (`write`) so no job can be half-recorded or half-cleared across `service` and `latency`.
  - `capi/src/timings.rs#Timings::clear` clears `Timings`'s own histograms (`Place::Own`) and delegates the workers' histograms (`Place::Pool`) to `Pool::clear_timings` via `Timings::locate`.
- **Unit tests (no server, no wall waits):**
  - `core/src/workers.rs#tests::timings_never_split_a_job_between_service_and_latency`: failed before the fix (`left: 121376, right: 121492`); passes after. Review pass replaced the tautological `progressed`/`last = 0` check (which passed in 0.00 s with one pre-seeded job and no spawned workers) with a post-spin baseline snapshot, 200 unthrottled snapshot checks, a spin until `latency.totals().count > first_latency.count()`, and a final snapshot assertion; verified the restructured test fails (`timeout 2s` exit 124) both with worker spawns commented out and with one pre-seeded job plus worker spawns commented out.
  - `core/src/workers.rs#tests::clearing_timings_never_splits_a_job_between_service_and_latency`: failed before the fix (`left: 235, right: 374`); passes after.
  - `core/src/workers.rs#tests::an_unread_thread_cpu_leaves_service_short_of_latency`: confirms `took == None` leaves `service` and `meshing` uncounted while counting `latency`.
  - `capi/src/timings.rs#tests::clearing_forgets_every_timing`: extended to populate and clear `Pool`'s five worker histograms as well.
- **Checks and suite (rebased onto `main` `0b06eb0e`):**
  - `mise run check`: passed in 33 s (budget 60 s).
  - `mise run test`: passed (1,110 Rust tests, 1,576 C unit checks, 628/631 UI checks, client/window/ASan suites; suite 105 s, unmeasured).
  - `dp check`: `ok (1 root)`.
- Merged at 7b6ca3b1 after carbon's review (merge; its Should and Nits applied in 66cc3383): check 24 s, suite 107 s unmeasured; two pool tests that split a job before the fix pass at 0.0 s

## Harvest
- [x] perf (to the closing commit): one uncontended shared `RwLock::read` per completed worker job (zero worker-worker contention, zero heap allocation); no main-thread or pump hot-path change; `Timings::begin_frame` stays lock-free (D-I5GSIHYGAOW5AU7W); no measured-run gap left.
- [x] learning (L-H546MQYPGIWTA3RB): taking two lock-free `Histogram::snapshot` scans sequentially (`Pool::timings`) races with active workers across the 2,240-bucket scan window; coupled histograms need a shared/exclusive gate around recording and whole-pool reads or clears.

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 named the race in Pool::timings and Pool::clear_timings, reproduced it in unit tests, and fixed it with Pool::timing_gate
- 2026-12-14 addressed review Should (non-tautological progress check in timings_never_split_a_job_between_service_and_latency) and Nits (Place enum for Timings::locate, Pool::timings doc comment), rebased onto main
- 2026-12-14 phase execute → finalize
