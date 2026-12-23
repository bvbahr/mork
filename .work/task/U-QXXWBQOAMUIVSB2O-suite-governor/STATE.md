---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - A timed suite run on the performance governor counts, one on any other is void before it starts, and the reference machine's runs still count on powersave only, each held by a test
  - Three counted runs on performance are in Evidence, and the owner has set the limit from them
---

# task/suite-governor

## Purpose
The suite's time is judged again, on the governor its measuring host runs.

## Scope
In: which governor each kind of measured run needs, and the suite's limit on performance.
Out: the reference machine's budgets, which stay on powersave, and the suite's own speed.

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
1. Three counted runs on deb15 at 91db3d58 (its governor is on performance since 2026-12-23, the owner): logs /scratch/agent2/mork/suite-measure/run1..3.log. Then the owner's limit: TEST_PERFORMANCE_BUDGET_SECONDS is empty; 1.15 x the slowest of three was the rule before. Ask in the same question whether TEST_BUDGET_SECONDS = 151, set on powersave and read by no script, goes.
2. The reference machine too. The owner, 2026-12-23 (hunt-gates, tick-clock, no option taken): "let's measure only on `performance` setting". So every measured run, frames as well as ticks, counts on performance only. In tools/harness/src/verdict.rs Measurement::Reference still needs powersave; its tests, scripts/measure-test.sh and the comments follow. The limits themselves stay as they are. With it: D-CBCY4M2MH23FPM7A's sentence on powersave, D-NDLPFZEBKPAENHEZ, L-B4FDU6J4UGHQGRBS, L-G7PS3MIVRPPJ5CTQ and milestone/horde's Budgets line. Figures from before are not compared with those after.
3. rob1's governor is powersave (read 2026-12-23 14:41) and needs the owner's root. Until step 2 is in the measured branch a run there on performance is void, so step 2 merges first or the branch has it.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Built on task/suite-governor (bda5838b): the suite's timed run and its harness build count on performance alone, the reference machine's runs on powersave alone, checked before the wait, again under the lock, and at the end; a measured suite run is also void when the governor changed during its Rust tests. With no performance limit set a counted run reports its time and is not judged by it. check, analysis and the suite pass (2068 passed). Its review left 2 open (1 high, 1 medium); both fixed and verified closed.
- Merged as 1ea2b031 (branch cfbf71d9, CI 51301817201; main's CI 51304654978 green).
- The first counted run (1ea2b031) was void before its start: the measuring host's governor is powersave (intel_pstate, all 8 CPUs), as the change is meant to say. Only root can set it there.
- Three counted runs of 91db3d58 on deb15, governor performance, 2026-12-23:  s,137 s, s,135 s, s,134 s (others at most 0.3 % in the first two; logs /scratch/agent2/mork/suite-measure/run1..3.log, and each exited 0). The limit is asked on the sheet drive-calls/2026-12-23-suite-limit.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
