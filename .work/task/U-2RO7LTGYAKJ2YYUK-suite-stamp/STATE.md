---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - The stamp records the CPU governor (scaling_governor of every core; says when cores differ); a run whose governor is unknown is refused like an unknown GPU, one off powersave is flagged
  - Off CI, scripts/test.sh stamps the whole suite's run and, beside 'the suite took N s of the 120 s', prints the other processes' share of the machine's CPU during it, the governor and whether it held the rob1 lock exclusively; the run is judged void (neither pass nor fail, its own exit status or line) when the share is over 7 %, the lock was not exclusive or the governor is unknown
  - The 7 % threshold lives in one place (mise.toml beside TEST_BUDGET_SECONDS) and the decision is cited where it is applied
  - CI green; one rob1 run of the whole suite under flock -x by the lead, its lines in Evidence
---

# task/suite-stamp

## Purpose
Make a rob1 run of the whole suite judge itself against D-4DCUEZRCVRYPM5K4: stamp the whole suite (not only the Rust step), record the governor, and print beside the 120 s line whether the run counts (owner, 2026-12-08: other processes at most 7 % of the machine's CPU during the run).

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-XZMOP5WJUTK5QBYO The measurement stamp records the CPU governor

### Why
D-RD4M4XKIL3AKTVZI has the stamp record whatever moves a number, and the CPU governor roughly doubles rob1's CPU timings (L-B4FDU6J4UGHQGRBS), with budgets judged on powersave (D-CBCY4M2MH23FPM7A). scripts/stamp.sh records no governor or frequency, so units write it into their Evidence by hand and a run on the wrong governor passes as evidence.

### Notes
From the overarching review of 2026-12-08 (part 1, B1). Read scaling_governor under /sys/devices/system/cpu into the stamp, say when cores differ, and judge it like the gpu line: refuse a run whose governor is unknown, flag one off powersave.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
