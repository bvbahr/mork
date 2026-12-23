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
awaiting: owner
awaiting_since: 2026-12-23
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
Hold: The owner sets the measuring host's CPU governor to performance, which needs root there (asked in chat, 2026-12-23)

Then three counted runs (mise run suite-measure 1ea2b031, or a later main) and the owner's limit: TEST_PERFORMANCE_BUDGET_SECONDS is empty; TEST_BUDGET_SECONDS = 151 was set on powersave and no script reads it, so ask whether it goes. The rule was 1.15 x the slowest of three.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Built on task/suite-governor (bda5838b): the suite's timed run and its harness build count on performance alone, the reference machine's runs on powersave alone, checked before the wait, again under the lock, and at the end; a measured suite run is also void when the governor changed during its Rust tests. With no performance limit set a counted run reports its time and is not judged by it. check, analysis and the suite pass (2068 passed). Its review left 2 open (1 high, 1 medium); both fixed and verified closed.
- Merged as 1ea2b031 (branch cfbf71d9, CI 51301817201; main's CI 51304654978 green).
- The first counted run (1ea2b031) was void before its start: the measuring host's governor is powersave (intel_pstate, all 8 CPUs), as the change is meant to say. Only root can set it there.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
