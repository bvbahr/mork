---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - A measured run counts on the performance governor only, on the measuring host and on the reference machine, and one on any other is void before it starts, each held by a test
  - Three counted runs on performance are in Evidence, and the owner has set the limit from them
---

# task/suite-governor

## Purpose
The suite's time is judged again, on the governor its measuring host runs.

## Scope
In: which governor each kind of measured run needs, and the suite's limit on performance.
Out: the reference machine's limits themselves, which stay as they are, and the suite's own speed.

## Context & constraints
- The limit of 151 s was set on powersave and judges no run on performance; until the owner sets one, such a run counts and its time is reported, not judged.

### Origin
Promoted from backlog: B-FZXQMP424PBAECAG Time the suite on the performance governor, as its measuring host now runs

### Why
Since 2026-12-20 the suite's measuring host runs the performance governor, and the harness refuses a measured suite run on any but powersave, so no change has been timed since. The owner (2026-12-22, sheet view-and-gates, on suite-time-gate) let such changes merge untimed for now and asked to switch the timings to performance instead.

### Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

### Notes
Support work; it unblocks the timings owed by task/largest-view and task/view-settings.
- tools/harness/src/verdict.rs#powersave is the one rule. It also covers the reference machine's frame and tick figures, whose budgets were set on powersave (D-CBCY4M2MH23FPM7A, L-B4FDU6J4UGHQGRBS): those stay on powersave. Only the suite's timed run changes, so the rule needs the kind of run.
- Amend D-4DCUEZRCVRYPM5K4. The 151 s was set on powersave: take three counted runs on performance and ask the owner what the limit becomes.


## Next
Step 2, the owner's ruling of 2026-12-23 (hunt-gates sheet, tick-clock: "let's measure only on `performance` setting"), read as every measured run, frames and ticks: built and reviewed on task/governor-everywhere, waiting for its turn to merge. With its merge the records that say powersave for the reference machine change (D-CBCY4M2MH23FPM7A, D-NDLPFZEBKPAENHEZ, L-B4FDU6J4UGHQGRBS, L-G7PS3MIVRPPJ5CTQ, milestone/horde's budgets). The suite's limit is the owner's, 158 s, set on the same branch: D-4DCUEZRCVRYPM5K4 and D-RU5OXNOXJ2EKDEIZ still name 151.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Built on task/suite-governor (bda5838b): the suite's timed run and its harness build count on performance alone, the reference machine's runs on powersave alone, checked before the wait, again under the lock, and at the end; a measured suite run is also void when the governor changed during its Rust tests. With no performance limit set a counted run reports its time and is not judged by it. check, analysis and the suite pass (2068 passed). Its review left 2 open (1 high, 1 medium); both fixed and verified closed.
- Merged as 1ea2b031 (branch cfbf71d9, CI 51301817201; main's CI 51304654978 green).
- The first counted run (1ea2b031) was void before its start: the measuring host's governor is powersave (intel_pstate, all 8 CPUs), as the change is meant to say. Only root can set it there.
- Three counted runs of 91db3d58 on deb15, governor performance, 2026-12-23: 137 s, 135 s, 134 s (others at most 0.3 % in the first two; logs /scratch/agent2/mork/suite-measure/run1..3.log, and each exited 0). The limit is asked on the sheet drive-calls/2026-12-23-suite-limit.
- Step 2 is built on task/governor-everywhere (1fab78c8): the reference machine's runs count on performance alone too, on the wait, at the start and on the exit, and a scenarios run confirms another only on the same setup. check, analysis and the suite pass (2167). Its review left 1 medium and 1 low on confirmations; both fixed and verified closed. rob1 was on powersave when last read, so its measured runs are void from the merge until it is set.
- One more counted run on performance: main at 423e2718, deb15, others 0.0 %, 136 s.
- The owner, 2026-12-23 (sheet suite-limit, slowest-plus-15): 158 s on performance, and the 151 goes. Set in 1ca4b9de on task/governor-everywhere.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
