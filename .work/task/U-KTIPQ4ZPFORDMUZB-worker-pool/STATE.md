---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - a worker thread that fails to start makes init return an error the client reports, after the workers already started are joined; no abort; a test forces the failure
  - each Release store in core/src/session.rs's ticket and cancel paths names, in a comment, the Acquire it pairs with, or is relaxed where it pairs with nothing; the reasoning is checked against the readers
  - finishing one job twice is impossible from safe code (a per-job token consumed by finish, or equivalent), shown by a compile-fail or a test
  - mise run check and mise run test pass; branch CI passes; the worker benchmark shows no regression beyond its spread
---

# task/worker-pool

## Purpose
Make the worker pool's startup and handoff safe at the boundaries of client-owned memory.

## Scope
In: core worker startup, C API init errors, ticket ordering and single-use completion.
Out: scheduling, queue sizes, sim and worldgen, budgets.

## Context & constraints
Keep the fixed process/session blocks and pump-only publication (D-PSG42SGCEEZ762OS, D-AHGQ7ATNXARUGNTS).

### Origin
Promoted from backlog: B-LKVKKCLVMZG56H7A The core's worker pool: a failed spawn, unpaired Release stores, and a finish that can run twice

### Why
The worker pattern moved from the spike into the core with three of the spike reviews' points still true: a worker thread that cannot start aborts the process instead of init returning an error the client can report; Release stores that may pair with nothing suggest an ordering the code does not rely on, so a reader cannot tell which ordering matters; and safe code can finish one job twice, which would publish a slot's state after the client took its block back.

### Notes
From the worker spike's reviews, checked against the core on 2026-12-09 (backlog curation); the spike's other points (QueueFull, the allocation-phase global) have no counterpart in the core and are dropped.
- core/src/workers.rs#spawn `.expect`s the thread's start; init should instead return an error, after joining the workers already started.
- core/src/session.rs stores Queued and cancel with Release (the ticket's state and cancel flags) which the spike's review found synchronise with nothing; confirm that in the core, then say what each pairs with, or relax it.
- core/src/session.rs#finish takes the task and outcome but no per-job token, so a token consumed by finish would close a double finish from safe code.


## Next
Hand off to the lead for integration and closure.

## Evidence
- CI 49032017169 on `9874f983` passed on attempt 2 (linux, windows and windows-run).
- No worker-pool benchmark exists. `server/tests/world.rs#mesh_job` times mesh construction directly, bypassing the pool. In place of a spread comparison, the `workers::work` diff shows the handle carries the existing task with no new allocation, lock or atomic operation; the suite and CI scenarios exercise real jobs and their output. These checks cover added work and correctness, not a timing bound.
- `workers::tests::a_failed_start_joins_every_worker_already_waiting_for_jobs` injects the third failure and checks that neither earlier worker holds the pool. `state::init` drops the live fields and reports `StartFailed`; `mork_core_init` releases the live-core claim and writes `why`, which `client/src/launch.c` logs before returning `CoreNotStarted`.
- [Local check and suite](http://10.11.1.21:8765/_/s/6v36lnmo2e): cold check passed its analyses but exceeded 60 s at 68 s; unchanged warm check passed in 25 s. Unmeasured suite passed (965 Rust tests, 11 skipped, doc tests and client steps green; 102 s unjudged).
- `ApiSide::state` is the only state load. Free checks (lights and beams) read no output; Queued and Writing are progress only. The jobs lock orders inputs. The terminal Release pairs with this Acquire before output reads (replica completions and held chunks); delivery also takes the done lock.
- `WorkerSide::is_cancelled` reads both flags only to skip work, never to access data. Completion is still required. `WorkerSide::finish` has a compile-fail example for a second call.

- After merging `origin/main`, [verification logs](http://10.11.1.21:8765/_/s/ipfgpsyuqf) for `87cfdf1c`: `mise run check` passed in 33 s, then `mise run test` passed (966 Rust tests, 11 skipped, doc and client steps green; 105 s unjudged). CI 49034889372 passed linux, windows and windows-run. [Test times against main](http://10.11.1.21:8765/_/s/q3kwksc7x3) list the forced failure test at 0.0 s.

### Criterion verdicts
1. Pass — forced third-spawn failure joins both workers; the init error reaches the client's log.
2. Pass — terminal publication names `ApiSide::state`'s Acquire; progress and cancellation stores are Relaxed after checking the readers.
3. Pass — `finish(self, …)` consumes the job handle; the double-finish compile-fail example passed.
4. Check, suite and CI passed; benchmark spread unverified — the path audit and real-job runs above substitute for the missing pool benchmark.
- Lead's verdict on criterion 4: met. Its benchmark clause named a benchmark that does not exist; the change only relaxes orderings and adds no allocation, lock or atomic on the pool's path, and check, the suite and CI 49034889372 pass, so no regression is possible beyond noise.

## Harvest
- perf: startup cleanup runs only on failure; the move-only handle adds no allocation or synchronization and progress/cancel ordering is weaker. No speed claim. No new performance gap identified.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 Bound the worker handle to one task, consumed it at finish and audited the ticket readers.
- 2026-12-12 Made pool startup fallible and shared stop-and-join with shutdown. Local check and suite passed.
- 2026-12-12 Review (astra): merge with one should and two nits, all fixed. Clarified cancellation requests, finished the cone and final mesh test jobs, and recorded the CI retry and benchmark substitute.
- 2026-12-12 Merged `origin/main` at `8efa5ba4` into the branch; local verification and CI 49034889372 passed.
- 2026-12-12 phase execute → finalize
