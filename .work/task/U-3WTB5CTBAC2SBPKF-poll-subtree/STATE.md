---
phase: finalize
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The trial driver's poll finds a rung run's processes by walking the supervisor's subtree through /proc/<pid>/task/<tid>/children, falling back to the full /proc scan where that file is absent, with the same coverage and cadence
  - A test proves the subtree walk finds a grandchild and a process started between passes, and the fallback finds the same set
  - A pass's CPU before and after, measured on the build host (and on the reference machine when it is free), shows the walk cheaper
  - mise run check and mise run test pass
---

# task/poll-subtree

## Purpose
The trial driver's poll costs the machine a run measures on several ms of CPU a pass, counted among the others' share of every rung run's stamp; reading only the run's own processes makes that share the run's neighbours' again.

## Scope
In: how a pass finds the supervisor and every process below it (tools/harness/src/trial/rung.rs `Find`), its fallback, its tests, the CPU a pass costs before and after.
Out: the poll's cadence (`POLL`, the 20 ms of `Processes::end`), what is read of each process found (`resident`), the supervisor itself.

## Context & constraints
The supervisor is the run's subreaper (`sys::adopt_orphans`), so the run's processes stay below it until reaped; the full scan followed only the parent relation from the supervisor (its group map only marked a process as there), so a walk down the kernel's children lists covers the same set. The kernel keeps those lists only when built with CONFIG_PROC_CHILDREN; the full scan stays as the fallback.

### Origin
Promoted from backlog: B-YJNWLJNVBZNCWEA4 perf: the trial driver's poll walks the supervisor's subtree, not all of /proc

### Why
perf (task/trial-driver). The driver finds a rung run's processes by reading every process's /proc stat on each pass: 7.4 to 9.6 ms of CPU a pass on the reference machine, a pass every 250 ms (tools/harness/src/trial/rung.rs `POLL`), and every 20 ms while ending a run. The stamp counts it among others' share, about 3 % of one thread.

### Notes
Read less with the same coverage and cadence, e.g. walk only the supervisor's subtree through /proc/<pid>/task/<tid>/children, which the kernel keeps for each thread (CONFIG_PROC_CHILDREN), falling back to the full scan where that file is absent. The loop's exit rests on the supervisor's end, not on a pass, so a cheaper pass changes no guarantee.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Finding and fallback: tools/harness/src/trial/rung.rs `Find` (`Children` down `/proc/<pid>/task/<tid>/children`, every thread's list; `Scan`, the full scan over `Table`, where `/proc/thread-self/children` is absent), chosen once per rung run in `Processes::new`. Coverage: the full scan matched by the parent relation alone (its group map only marked a process as there, now `Table::there`), the relation the kernel's children lists hold, so both find the same set; orphans stay in the subtree, re-parented to the supervisor, the subreaper (tests/supervise.rs proves the orphan's parent is the supervisor). Either way can miss a process for one pass, the lists in two more ways than the scan (`Processes`' comment names the races); `POLL`, the 20 ms of `end`, and `end`'s exit on the supervisor's end are unchanged. Commits 052e025e, and the review's fixes after it.
- Tests, rung.rs, each set from the lists the kernel allows (`Find::available`) held against the scan's:
  - `the_lists_find_a_grandchild_and_a_process_started_between_passes_as_the_scan_does`: a shell, a shell below it and its sleep, then a sleep started between the passes, its pid said; each pass's set exact;
  - `the_lists_find_a_child_another_thread_started`: a child started from a thread not the process's first, found below the test process; a walk that read only the first thread's list fails it (tried);
  - `a_process_that_has_ended_is_found_until_it_is_reaped`: found as a zombie, gone once reaped;
  - `this_kernel_keeps_the_children_lists`: fails where a machine running the suite would prove only the scan.
  30 to 50 stress iterations of each passed.
- CPU a pass, the build host (16 threads, about 400 processes), the release harness over a stand-in view trial (7 rung runs, about 170 passes a trial; each run a bash script, two python3 of 24 threads, a bash and a sleep below the supervisor), the full scan (before) and the walk (after) alternated. Load is the 1-minute load at each run's start and end. The folder: /scratch/agent1/mork/U-3WTB5CTBAC2SBPKF-measure (`measure.sh`, `quiet-pairs.sh`, each run's `out-*/report.json`).

  | run | load | full scan, us a pass | load | walk, us a pass |
  |---|---|---|---|---|
  | 1 | 3.28 to 1.80 | 8435, unpaired: its walk ran at 9.62 | 9.62 to 9.91 | 467 |
  | 2 | 9.91 to 19.55 | 6354 | 19.55 to 14.35 | 582 |
  | 3 | 11.39 to 23.53 | 6278 | 23.53 to 17.49 | 361 |
  | 4 | 17.49 to 8.81 | 4902 | 8.81 to 5.72 | 254 |
  | 5 | 2.79 to 5.34 | 4580 | 5.34 to 4.45 | 264 |
  | 6 | 2.90 to 1.65 | 4282 | 1.65 to 0.90 | 559 |

  Pairs 5 and 6 waited for a 1-minute load under 3 before their full scan (pairs 3 and 4's wait was broken and did not hold); the host's load rose during pair 5 all the same. In the two quiet pairs the walk costs 0.26 and 0.56 ms a pass against the full scan's 4.6 and 4.3; over all six, 0.25 to 0.58 ms against 4.3 to 8.4.
- CPU a pass, the reference machine: a view trial deployed of 4335c5a0 (`mise run deploy U-3WTB5CTBAC2SBPKF trial-view`, measured, exit 0, 440 s; a rung run alone gives no `polls`, as only the driver polls), its report's `polls.cpu_us` over `polls.count`: 0.95 to 1.21 ms a run over its 9 rung runs (32 to 192 m, the real server and client below the supervisor), 1.08 ms over all 1125 passes, against L-VCVFIH5LDN32DY64's 7.4 to 9.6 ms for the full scan there. The report: /scratch/agent1/mork/5734970dbaa5/deploy/U-3WTB5CTBAC2SBPKF-4335c5a0e5/trial-view/run/trials/view/report.json.
- `env -u MORK_OUT mise run check`: passed, 20 s of 60. `mise run test`: passed, 817 tests, the suite 84 s of its 151 s (unjudged on the build host); no known flake showed.
- merged: check and test pass on the merge (/scratch/agent1/mork/merge-poll-check.log, merge-poll-test3.log; the suite 85 s of 151 on the build host); CI waived to main's run on the merge push

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf: carried to slice/limits' Evidence; done: a pass reads only the run's processes and threads: 1.08 ms of CPU a pass on the reference machine's view trial against the full scan's 7.4 to 9.6 ms, and 0.26 and 0.56 ms against 4.6 and 4.3 in the build host's two quiet pairs (Evidence). Gap: a pass's cost now grows with the run's threads, one read of each thread's list, not with the machine's processes; the view trial's server and client already make it 1.08 ms there, about 0.4 % of one thread at a pass every 250 ms. Disposition: the backlog item below.
- [x] backlog: B-3QG5W2WGPMNNQL4I, with the figure that makes it matter rather than a remedy; perf: the poll's pass reads one children list a thread of the rung run (1.08 ms a pass on the reference view trial); should a run's threads grow to hundreds, read only the lists of threads that start processes.
- [x] learning: L-VCVFIH5LDN32DY64 amended: the poll's pass walks the supervisor's subtree (`Find`), 1.08 ms of CPU a pass on the reference machine's view trial (0.95 to 1.21 a run) against the full scan's 7.4 to 9.6; B-YJNWLJNVBZNCWEA4 is done.

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 the poll walks the supervisor's subtree; build host figures taken, the reference figure left to the lead
- 2026-12-11 phase execute → finalize
- 2026-12-11 review FIX FIRST answered: per-thread test, the lists' own races named, `Find`, the reference figure taken
