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
In: how a pass finds the supervisor and every process below it (tools/harness/src/trial/rung.rs `Walk`), its fallback, its tests, the CPU a pass costs before and after.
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
The reference machine's figure is the lead's to take, once it is free of the other unit's runs: a view rung run alone through deploy (L-FZJWGOXKLMO5GD3P), its report's `polls.cpu_us` over `polls.count` against L-VCVFIH5LDN32DY64's 7.4 to 9.6 ms.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Walk and fallback: tools/harness/src/trial/rung.rs `Walk` (`Children` down `/proc/<pid>/task/<tid>/children`, every thread's list; `Table`, the full scan, where `/proc/thread-self/children` is absent), chosen once per rung run in `Processes::new`. Coverage: the full scan matched by the parent relation alone (its group map only marked a process as there), the relation the kernel's children lists hold, so both find the same set; orphans stay in the subtree, re-parented to the supervisor, the subreaper (tests/supervise.rs proves the orphan's parent is the supervisor). Both walks can miss a process for one pass (`Processes`' comment names the races); `POLL`, the 20 ms of `end`, and `end`'s exit on the supervisor's end are unchanged.
- Tests: rung.rs `the_walk_finds_a_grandchild_and_a_process_started_between_passes_as_the_fallback_does` (a shell, a shell below it and its sleep; then a sleep started between the passes, its pid said; each pass's set exact and the fallback's equal) and `neither_walk_finds_a_process_that_has_ended`; 50 stress iterations passed.
- CPU a pass, build host (gpc21, 16 threads, about 400 processes), the release harness over a stand-in view trial (7 rung runs, about 170 passes each trial; each run a bash script, two python3 of 24 threads, a bash and a sleep below the supervisor), before and after alternated, each pair started at a 1-minute load under 3:
  - a first full scan alone, load 3.28 to 1.80: 8435 us a pass;
  - pair 5, load 2.79 to 5.34 to 4.45: full scan 4580 us a pass, walk 264 us;
  - pair 6, load 2.90 to 1.65 to 0.90: full scan 4282 us, walk 559 us.
  Under load (1-minute 9 to 24) the full scan was 4.9 to 6.4 ms, the walk 0.25 to 0.58 ms. The reference machine's figure is pending (Next).
- `env -u MORK_OUT mise run check`: passed, 35 s of 60. `mise run test`: passed, 815 tests, the suite 84 s of its 151 s (unjudged on the build host); no known flake showed.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: done: a pass reads only the run's processes, 4.3 to 8.4 ms of CPU a pass down to 0.26 to 0.56 ms on the build host at a quiet load (Evidence). Not done: the reference machine's figure, which the lead takes there once it is free. Gap: a pass's cost now grows with the run's threads, one read of each thread's list, not with the machine's processes; a run of hundreds of threads would cost a few ms again, and the reference figure on a real view rung says where the game's runs sit.
- [ ] learning: amend L-VCVFIH5LDN32DY64: the poll's pass walks the supervisor's subtree (`Walk`), its CPU 0.26 to 0.56 ms a pass on the build host against the full scan's 4.3 to 8.4 ms, the reference figure pending; B-YJNWLJNVBZNCWEA4 is done.

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 the poll walks the supervisor's subtree; build host figures taken, the reference figure left to the lead
- 2026-12-11 phase execute → finalize
