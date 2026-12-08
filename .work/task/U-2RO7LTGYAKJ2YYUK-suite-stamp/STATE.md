---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - The stamp records the CPU governor (scaling_governor of every core; says when cores differ); a run whose governor is unknown is refused like an unknown GPU, one off powersave is flagged
  - Off CI, scripts/test.sh stamps the whole suite's run and, beside 'the suite took N s of the 120 s', prints the other processes' share of the machine's CPU during it, the governor and whether it held the rob1 lock exclusively; a run not under the lock held exclusively is unmeasured and its time left unjudged; a measured run is judged void (neither pass nor fail, its own exit status or line) when the share is over 7 % or the governor is unknown or not powersave
  - The 7 % threshold lives in one place (mise.toml beside TEST_BUDGET_SECONDS) and the decision is cited where it is applied
  - A measured run waits, after the builds and before its stamp begins, until other processes' share of the machine's CPU keeps to the load rule, for at most TEST_QUIET_WAIT_SECONDS (mise.toml), past which it is void (exit 3), not failed; then it is judged as before. It is judged on every exit, failure included; a failure under conditions that make a run void is void (exit 3), not failed, and says it is no evidence against the code. One function holds the load rule, used by the wait and the judgement (owner, quiet-rob1 = wait-quiet; B-W5FFOKWP2UZURTDG)
  - CI green; one rob1 run of the whole suite under flock -x by the lead, its lines in Evidence
---

# task/suite-stamp

## Purpose
Make a rob1 run of the whole suite judge itself against D-4DCUEZRCVRYPM5K4: stamp the whole suite (not only the Rust step), record the governor, and print beside the 120 s line whether the run counts (owner, 2026-12-08: other processes at most 7 % of the machine's CPU during the run).

## Scope
In: scripts/stamp.sh (a `governor` part for every stamp, the others' share in the `others` line, online threads, a `suite` profile, `part`, `share`, `share-over` and `governor` commands), scripts/budget.sh (`budget_judge`, `budget_lock_held`, `budget_measured`, `budget_quiet`, `budget_wait_quiet`, `budget_void`, `budget_void_exit`), scripts/test.sh (the whole-suite stamp, the wait for a quiet host and the judgement on every exit off CI), scripts/stamp-test.sh (their enforcement), mise.toml (`TEST_OTHERS_PERCENT`, `TEST_QUIET_WAIT_SECONDS`), scripts/env.sh (`xvfb_render_path`; the virtual X server started and waited for by window_client, not xvfb-run), mise-tasks/prerequisites.tsv (Xvfb), PILLARS.md's lean-cycle paragraph, AGENTS.md's test bullet.
Out: judging other measurements (deploy's runs, benches) by load: B-AHDLGENGYCIIONZC; the host's own config (`MORK_MEASURE_LOCK`), which no repo file names.

## Context & constraints
- On CI nothing changes but what the stamps record: the suite stamp and the judgement run off CI only; the Rust step's stamp now carries the governor there too. GitHub's runners are virtual machines whose kernel may scale no core's clock, so such a machine's stamp reads `governor none, ...` (a fact, accepted by verify and flagged as not powersave), while `unknown` (some online cores name no governor, or the governor changed during the run) is refused like an unknown GPU.
- The lock (lead's call A1): off CI only a run under the lock held exclusively is measured. The suite checks it at judgement, through /proc/locks (an exclusive FLOCK on the file's device and inode under the pid of the run's shell or an ancestor's), and does not take it itself: the lead's `flock -x` already wraps every measured run on rob1 (deploy's too), so checking keeps one way of holding it, and a lock taken from inside would wait forever on the caller's. The file comes from `MORK_MEASURE_LOCK` in the host's own config, as deploy's target does (mise.toml: no repo file names a host path). A run without it, or with it only shared, is unmeasured: `time not judged: not run under <lock> exclusively; for a judged run: flock -x <lock> mise run test`, and its tests decide its exit.
- A measured run is void (lead's call A2 for the governor) when its stamp does not hold (unknown governor), its governor is not powersave (`none` included), or other processes used more than `TEST_OTHERS_PERCENT`, compared unrounded: `the suite is void, neither pass nor fail: <why>; run it again` on stdout, on a line of its own, exit 3 (`budget_void`), whatever its time. A stamp that cannot be ended for any other reason (no gpu line, a renamed log) fails the suite.
- The load rule is `budget_quiet <share> <limit>` (share at most the limit, unrounded), the one place it is applied: the judgement compares the run's share (`stamp.sh share`) with it, and the wait each 10 s look's (`stamp.sh share-over`, a stamp of the look itself read as `share` reads a run's, so both shares are one computation).
- The wait (owner, quiet-rob1 = wait-quiet): only a measured run waits, after the builds (not part of what it measures) and before its stamp begins, until one 10 s look keeps to the load rule; it says the share it started on and how long it waited, and the wait counts toward no budget. Past `TEST_QUIET_WAIT_SECONDS` (3600 s: the lead's earlier manual waits for a quiet rob1 ran to 71 min) the run is void, exit 3, as a run the host spoiled is: not failed. Load that comes back mid-run is judged at the exit.
- Judged on every exit (B-W5FFOKWP2UZURTDG): off CI, test.sh traps EXIT once its stamp has begun and judges with the status the run would exit with. A measured run that failed and misses any condition is void, its line ending `, so its failure (exit N) is no evidence against the code; run it again`; one that failed and counts exits with its tests' status; an unmeasured failure exits with its status and no line. A run that failed before its client named the GPU (the window smoke's log, cleared at the stamp's begin so an earlier run's cannot name it) is stamped headless; it drew nothing it can name.

### Origin
Promoted from backlog: B-XZMOP5WJUTK5QBYO The measurement stamp records the CPU governor

### Why
D-RD4M4XKIL3AKTVZI has the stamp record whatever moves a number, and the CPU governor roughly doubles rob1's CPU timings (L-B4FDU6J4UGHQGRBS), with budgets judged on powersave (D-CBCY4M2MH23FPM7A). scripts/stamp.sh records no governor or frequency, so units write it into their Evidence by hand and a run on the wrong governor passes as evidence.

### Notes
From the overarching review of 2026-12-08 (part 1, B1). Read scaling_governor under /sys/devices/system/cpu into the stamp, say when cores differ, and judge it like the gpu line: refuse a run whose governor is unknown, flag one off powersave.


## Next
Held open until one judged rob1 run, which is its evidence (owner, overarching-2 sheet: suite-stamp-close = hold). The wait for a quiet host and the judgement on every exit are in (B-W5FFOKWP2UZURTDG, owner quiet-rob1 = wait-quiet); the code work is done. The lead, once this branch is merged to main: on rob1, from a checkout of main with nothing else of mork's running, `flock -x /home/agent1/scratch/mork/rob1.lock mise run test` (rob1's mise config names that file as MORK_MEASURE_LOCK); run it in the background, as the wait may last up to TEST_QUIET_WAIT_SECONDS (3600 s) before the suite starts. Into Evidence: the wait's line(s) (`other processes used X % ... over the 10 s before the run started, which waited N s ...`), `the suite took N s of its 120 s budget`, `the run held ... exclusively`, the others' and governor lines, any void line, and the exit status. Exit 0 (or 1 over its time, or the tests' status on a counted failure) is the judged run: finalize. Exit 3 is void: run it again.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Governor (criterion 1), enforced in stamp-test.sh over made-up cores (`MORK_STAMP_CPU_SYS`, read by stamp-test alone): all powersave reads plain `governor powersave`; all performance, and mixed (`governor mixed (2 performance, 1 powersave cores)`), flagged `, not powersave: its CPU timings do not compare with the budgets (L-B4FDU6J4UGHQGRBS)`; no frequency scaling on any core `governor none, the kernel scales no core's clock` and flagged; an offline core skipped; a core without scaling among others, a missing or empty governor file, or no core at all, `governor unknown: ...`. A stamp without `governor`, or with an unknown one, is refused; `none` passes verify; a governor that changed during the run is recorded `governor unknown: it changed during the run, from ... to ...` and refused. On rob1: `governor powersave`.
- Judgement (criteria 2, 3), enforced in stamp-test.sh, `budget_judge` under `sh -euc` below a real flock(1) on a lock of its own: measured and counting, exit 0 within its time and 1 over it; measured on the good stamp's own ticks, the verdict its share calls for; measured with others at 7.04 % (7.0 rounded), within or over its time, off powersave, on `none`, or with a refused stamp, exit 3 with exactly one void line; the lock shared, not held (over its time too) or none named, exit 0 with exactly one `time not judged` line and no void line. `stamp.sh share` of 6.8 CPU-seconds over 50 s on 8 threads reads 1.7. Mutating the judge (no powersave check; a shared lock read as exclusive) makes stamp-test fail on those cases. Ad hoc, test.sh's tail through flock → mise → sh: under `flock -x` on a scratch lock, `the suite took 0 s of its 120 s budget` / `the run held <lock> exclusively` / `other processes used 0.6 % of the machine's CPU during the run; a run counts with at most 7 %` / `governor powersave`, exit 0; without it, `time not judged: not run under /home/agent1/scratch/mork/rob1.lock exclusively; for a judged run: flock -x /home/agent1/scratch/mork/rob1.lock mise run test`, exit 0. The 7 % is mise.toml's `TEST_OTHERS_PERCENT`, read only by test.sh, cited to D-4DCUEZRCVRYPM5K4 there, in test.sh and in budget_judge.
- The virtual X server's share (review fix 5): window_client now starts Xvfb itself (`-displayfd`), stops it and waits for it, so its CPU is the run's own. Measured on rob1 (window-smoke.sh and window-ui.sh on a 6391ec7 build, Xvfb's own CPU read before it was stopped): 1.89 CPU-seconds in the window smoke and 0.68 over the window UI's seven clients, 2.6 together, about 0.3 % of 8 threads over a 110 s suite, which xvfb-run's unwaited Xvfb would have added to the others' share. Both scripts pass with it.
- CI 47959679045 at 65cf4c6: green (linux, windows). The runner's stamps read `governor none, the kernel scales no core's clock, not powersave: ...` and were flagged (`stamp: flagged: ...`), not refused; stamp enforcement with the judgement cases passed; `the suite took 108 s of the 120 s it is held to on rob1`, `the suite but its drawn steps took 87 s of its 105 s budget`; nothing else changed on CI.
- CI 47960923311 at 412b55e: green (linux, windows). CI 47963649094 at 9da745b (the review fixes): green (linux, windows); every window smoke and window UI ok line under window_client's own Xvfb; `the suite took 134 s of the 120 s it is held to on rob1`, `the suite but its drawn steps took 91 s of its 105 s budget`. The window UI step read 28 s against 10 s the run before; an A/B on rob1 (window-ui.sh at 412b55e's tree, xvfb-run against the own Xvfb, alternately) read 15.6 / 11.8 / 11.2 / 12.2 s, so the change costs nothing and the 28 s is the runner's swing (D-4DCUEZRCVRYPM5K4's 18-47 s for the drawn steps).
- Merged as 69ca542. First rob1 run under flock -x (main 69ca542): not judged; two timing tests failed and the suite stopped before its judgement: world.rs:951 a_join_among_seven_idle_players_misses_no_tick ('the view did not open' within STEP_LIMIT) and world.rs:803 the roof test's missed_ticks 1. Load 11 on 8 threads from another project's vitest (skelly worktree), outside the rob1 lock. Log: scratchpad U-2RO7LTGYAKJ2YYUK/rob1-suite-1.log

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog: B-AHDLGENGYCIIONZC can judge every measurement by `stamp.sh share`, as budget_judge does the suite's (in B-AHDL's Notes)
- [ ] backlog: servers that the window and client scripts kill without waiting for still count as other processes in the suite's stamp (Xvfb no longer does); if a rob1 run is voided by them, wait for them in the scripts
- [ ] learning: mawk reads `>` in a printf's argument list as an output redirection; a comparison there needs parentheses
- [ ] decision: D-4DCUEZRCVRYPM5K4's refs gain scripts/stamp.sh, which computes the share and the governor it judges by
- [ ] perf: no runtime surface; the stamp adds a few sysfs reads and one more begin/end (two top samples, about a second) outside the counted steps' commands but inside the suite's wall time. Gap: the share counts the run's own unwaited servers as others (backlog above); Xvfb, 2.6 CPU-seconds a suite, is now the run's own
- [x] backlog: a measured run whose tests fail stops before its judgement, so a failure under heavy outside load reads as a plain fail; judge the load on every measured run's exit, failure included, and say a failure under more than the limit is not evidence against the code → B-W5FFOKWP2UZURTDG (overarching review 3, R3-D4)
- [x] backlog: the rob1 lock covers only mork; other projects' agents on this host (skelly's vitest) load it during a measured run → owner, quiet-rob1 = wait-quiet: this task's remaining work (Next)
- [x] backlog: a_join_among_seven_idle_players_misses_no_tick and the roof test's missed_ticks fail under a loaded host (load 11 on 8 threads); their wall-time asserts measure the scheduler (L-2F3F3OPZ7SQ2PKS6): in B-LCRKFUSRH743OFQ5, which absorbed B-YTLFD7BIR44M42EC
- [ ] decision: D-4DCUEZRCVRYPM5K4's Decision gains the owner's quiet-rob1 = wait-quiet (a measured run waits up to TEST_QUIET_WAIT_SECONDS for the load rule before it starts, void past it) and that a measured run is judged on every exit, a failure under a void run's conditions being void; refs gain scripts/stamp.sh#share-over

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 governor in the stamp, the share in `others`, the suite stamped and judged off CI (exit 3 void)
- 2026-12-08 an empty scaling_governor reads as a core naming none (unknown)
- 2026-12-08 review fixes (Fable at 412b55e, lead's calls A1, A2): unmeasured runs not judged; void off powersave; stamp.sh owns reading its parts and the unrounded share; others clamped at none; online threads; Xvfb started and waited for by window_client
- 2026-12-08 records sweep 2: criterion 2 worded as the lead's calls A1 and A2 have it; held for a judged rob1 run; Harvest lines de-duplicated against B-LCRK and B-AHDL
- 2026-12-08 overarching review 3 (R3-D4): the measured-run-fails Harvest line is B-W5FFOKWP2UZURTDG; still held for a judged rob1 run
- 2026-12-08 owner's overarching-2 calls: quiet-rob1 = wait-quiet (a measured run waits for other load under the limit, then judges as now) and suite-stamp-close = hold (open until one judged run); Next takes both with B-W5FFOKWP2UZURTDG
- 2026-12-08 wait-quiet and judged on every exit (owner quiet-rob1 = wait-quiet; B-W5FFOKWP2UZURTDG, dropped as done here): budget_quiet holds the load rule for the wait (budget_wait_quiet, stamp.sh share-over, TEST_QUIET_WAIT_SECONDS) and the judgement; test.sh judges off CI on its EXIT trap; criterion 4 added
