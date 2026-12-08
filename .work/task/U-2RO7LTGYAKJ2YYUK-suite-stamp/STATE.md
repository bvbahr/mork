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
In: scripts/stamp.sh (a `governor` part for every stamp, the others' share in the `others` line, a `suite` profile), scripts/budget.sh (`budget_judge`, `budget_lock`, `budget_void`), scripts/test.sh (the whole-suite stamp and its judgement off CI), scripts/stamp-test.sh (their enforcement), mise.toml (`TEST_OTHERS_PERCENT`), scripts/env.sh (`xvfb_render_path`), PILLARS.md's lean-cycle paragraph.
Out: judging other measurements (deploy's runs, benches) by load: B-AHDLGENGYCIIONZC; the host's own config (`MORK_MEASURE_LOCK`), which no repo file names.

## Context & constraints
- On CI nothing changes but what the stamps record: the suite stamp and the judgement run off CI only; the Rust step's stamp now carries the governor there too. GitHub's runners are virtual machines whose kernel may scale no core's clock, so such a machine's stamp reads `governor none, ...` (a fact, accepted by verify and flagged as not powersave), while `unknown` (some online cores name no governor) is refused like an unknown GPU. The suite's judgement also voids `none`: such a stamp names no governor.
- The lock: the suite checks that it runs under the lock, through /proc/locks (an exclusive FLOCK on the file's device and inode under the pid of the run's shell or an ancestor's), and does not take it itself. The lead's `flock -x` already wraps every measured run on rob1 (deploy's too), so checking keeps one way of holding it, and a lock taken from inside would wait forever on the caller's. The file comes from `MORK_MEASURE_LOCK` in the host's own config, as deploy's target does (mise.toml: no repo file names a host path); unset, the run is void.
- A void run says `the suite is void, neither pass nor fail: <why>; run it again` on a line of its own and exits 3 (`budget_void`), whatever its time; a stamp that ends refused (unknown or changed governor, no gpu line) voids the run rather than failing the suite.

### Origin
Promoted from backlog: B-XZMOP5WJUTK5QBYO The measurement stamp records the CPU governor

### Why
D-RD4M4XKIL3AKTVZI has the stamp record whatever moves a number, and the CPU governor roughly doubles rob1's CPU timings (L-B4FDU6J4UGHQGRBS), with budgets judged on powersave (D-CBCY4M2MH23FPM7A). scripts/stamp.sh records no governor or frequency, so units write it into their Evidence by hand and a run on the wrong governor passes as evidence.

### Notes
From the overarching review of 2026-12-08 (part 1, B1). Read scaling_governor under /sys/devices/system/cpu into the stamp, say when cores differ, and judge it like the gpu line: refuse a run whose governor is unknown, flag one off powersave.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
CI on the branch, then review; then the lead's rob1 run: `MORK_MEASURE_LOCK` set in rob1's own mise config (or given on the command line), and `flock -x /home/agent1/scratch/mork/rob1.lock mise run test`, its last lines into Evidence.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Governor (criterion 1): stamp.sh's `governor` read over fake cpu trees (ad hoc, scratch): all powersave `governor powersave`; all performance and mixed (`governor mixed (2 performance, 1 powersave cores)`) flagged `, not powersave: its CPU timings do not compare with the budgets (L-B4FDU6J4UGHQGRBS)`; no cpufreq on any core `governor none, ...`, flagged; a core without a governor, or no core at all, `governor unknown: ...`; an offline core skipped. On rob1: `governor powersave`. stamp-test.sh: a stamp without `governor`, or with an unknown one, is refused; `none` passes; a run whose governor changed is refused at `end`; a stamp that is not plain powersave prints `stamp: flagged: ...` at `end`.
- Judgement (criteria 2, 3): stamp-test.sh runs `budget_judge` under a real flock(1) on a lock of its own: a run that counts exits 0 within its time and 1 over it; busy others (7.1 %), over time too, no governor named, a refused stamp, the lock shared, not held, or none named each exit 3 with exactly one void line. Locally `mise exec -- scripts/stamp-test.sh` passes; shellcheck as check runs it passes. Ad hoc, test.sh's tail through `flock -x <lock> mise exec -- ...` (flock → mise → sh): `the suite took 1 s of its 120 s budget` / `other processes used 5.6 % of the machine's CPU during the run; a run counts with at most 7 %` / `governor powersave` / `the run held <lock> exclusively`, exit 0; under `flock -s`: `the suite is void, neither pass nor fail: it held <lock> only shared; run it again`, exit 3. The 7 % is mise.toml's `TEST_OTHERS_PERCENT`, read only by test.sh, cited to D-4DCUEZRCVRYPM5K4 there, in test.sh and in budget_judge.
- CI 47959679045 at 65cf4c6: green (linux, windows). The runner's stamps read `governor none, the kernel scales no core's clock, not powersave: ...` and were flagged (`stamp: flagged: ...`), not refused; stamp enforcement with the judgement cases passed; `the suite took 108 s of the 120 s it is held to on rob1`, `the suite but its drawn steps took 87 s of its 105 s budget`; nothing else changed on CI.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: B-AHDLGENGYCIIONZC can judge every measurement by the share the `others` line now carries, as budget_judge does the suite's
- [ ] backlog: helpers that outlive the step that started them (xvfb-run's Xvfb, killed and unwaited servers) count as other processes in the suite's stamp; if a rob1 run is voided by them, reap them in the scripts
- [ ] learning: mawk reads `>` in a printf's argument list as an output redirection; a comparison there needs parentheses
- [ ] decision: D-4DCUEZRCVRYPM5K4's refs gain scripts/stamp.sh, which computes the share and the governor it judges by
- [ ] perf: no runtime surface; the stamp adds a few sysfs reads and one more begin/end (two top samples, about a second) outside the counted steps' commands but inside the suite's wall time. Gap: the share counts the run's own unwaited helpers as others (backlog above)

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 governor in the stamp, the share in `others`, the suite stamped and judged off CI (exit 3 void)
- 2026-12-08 an empty scaling_governor reads as a core naming none (unknown)
