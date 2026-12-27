---
status: accepted
importance: structural
date: 2026-12-08
read_if:
  - you add a test or a suite step, or a step gets slower
  - a CI run goes red on a budget
  - you add a dependency, a header or a crate
refs:
  - scripts/budget.sh#budget_run_wait
  - scripts/budget.sh
  - scripts/test.sh
  - tools/harness/src/stamp.rs
  - scripts/budget.sh#budget_wait_quiet
  - tools/harness/src/wait.rs
  - scripts/bundle-run.sh
  - tools/harness/src/verdict.rs#stamp_end
  - scripts/budget.sh#budget_run_measures
  - tools/harness/src/frames.rs#judge
  - mise.toml
  - .github/workflows/ci.yml
supersedes:
  - D-LLHSP6UXEYNJMLBR
---

# D-4DCUEZRCVRYPM5K4 The development cycle stays lean: the whole suite within 158 s on the measuring host, CI holding no time budget

## Context
mork is built by a person and several coding agents in parallel, iterating on the build host, with GitHub's runners as CI. Every build and test run sits inside that loop many times an hour, so its cost compounds. A single 120 s budget held on CI failed green runs on runner speed alone: over 19 runs of 2026-12-07 the whole suite went 102-138 s, the software-drawn window steps 18-47 s of it, while every other counted step stayed at 79-94 s (the Rust step 59-76 s).

## Decision
- The whole suite stays within 158 s (owner, 2026-12-23, suite-limit, slowest-plus-15: 1.15 × the slowest of three counted runs on the performance governor), judged on the measuring host, a quiet machine apart from the build host (D-P3OJF4OCK3VFPXCE), when the lead runs it there at each overarching review and each milestone measure, and before a unit that lengthens a suite step other than the Rust tests merges (owner, 2026-12-12, review-40 sheet: the merge's comparison against main sees the Rust tests only, and review 40 found the suite 30 s longer, 26 s of it in window-ui, on main unseen). Such a run counts only when it holds the measuring host's measurement lock exclusively, other processes used at most 7 % of the machine's CPU during it (their CPU time over threads × wall time), and its stamp names the governor as performance, as every measured run's does, the game's budgets included (D-CBCY4M2MH23FPM7A); a run that misses one is void, neither pass nor fail, and is run again (owner, 2026-12-08). The suite asserts no host's speed past a few named margins (D-XZPKTZAKR3B25SHE), so a loaded run tests robustness, not this budget. `.config/wall-windows.txt` lists no wall window left; `players_limit`'s readings are slice/limits' measure, marked as such, and fail on nothing a host's speed decides. A change that would break it makes tests cheaper or moves them, rather than raising it.
- A measured run (`mise run test --measured`, bare; the suite takes the lock itself) waits for a quiet host before it takes the lock (owner, 2026-12-08, quiet-rob1 = wait-quiet): its builds hold the lock shared; then it waits without it until other processes used at most the 7 % over a 10 s sample, takes it exclusively and samples again under it; load back by then lets go of the lock and waits again. The whole wait is bounded by TEST_QUIET_WAIT_SECONDS (mise.toml), an hour: past it the run begins no new look, and a look begun within it (a sample, the lock when it is free by then, the sample under it) is finished, so a run may start up to two samples past it; a host not quiet, or a lock not free, by then leaves the run void. A machine whose governor is not performance leaves it void at once, without the wait. Until 2026-12-23 that governor was powersave; the owner had every measured run move to performance (hunt-gates, tick-clock: "let's measure only on `performance` setting"), on this host and on the reference machine, and figures read on the two are not compared.
- A measured run is judged on its exit when its tests fail too: a failure under conditions that make the run void is void, and its failure not judged; one under conditions that count stands as a failure. A run killed by a signal is not judged at all: test.sh's signal traps drop the judgement before they exit. A measured world or frame run on the trial's rungs is judged the same way: its stamp ends through `harness stamp-end` and void is judged before any gate on its figures or its client's failure, so a void rung reads void and is run again, never failed (task/void-rung).
- CI holds no time budget (owner, 2026-12-18, suite-budget, ci-guard = drop; it had held every counted step but the software-drawn ones to 125 s): runner noise failed it at 128 s and 132 s on runs that passed when rerun, and the measured run catches growth. CI prints the whole suite's time. Builds count toward neither.
- C sources and Rust crates are engineered for lean build times: build time is a design constraint, weighed like frame time, and build and test times are measured and visible.

## Why
A time means something only beside the load it ran under, and the load average lags a run, while the other processes' share of the CPU during it is measured over the run itself. Fast feedback keeps quality high: a suite that runs quickly is run on every change. A budget that trips on a shared runner's speed blocks merges and teaches everyone to re-run reds, so the measuring host judges the suite's time and CI holds none (owner, 2026-12-08, 2026-12-18; the host per D-P3OJF4OCK3VFPXCE). Build cost grows with every header and dependency, and agents in parallel worktrees multiply it. Other projects on the build host do not take mork's lock, and their load ruined the first measured runs; waiting for quiet before a run starts is the owner's answer, and load that returns mid-run voids it. A failure under such load says nothing about the code, so it is void rather than read as evidence against it.

## Consequences
Headers stay small; third-party sources compile once into an immutable store keyed by the compiler that built them, which CI caches, and only build.sh compiles in release (D-RUITRHNFD63Y27BG). A test that cannot fit becomes a named suite run on purpose. The drawn scenarios are one: they run in CI's Scenarios step (.github/workflows/ci.yml), outside the suite's 158 s, and a failed draw fails the job: before the merge on a branch that was dispatched, otherwise on main after it, where it gets a merge of its own (D-DOPSLJLRFM5PMA55). A slowdown in the drawn steps shows only in a measured run on the measuring host, so the scheduled ones must happen. The 158 s is 1.15 × the slowest of three counted runs of one commit (137, 135 and 134 s), rounded up, so growth past 15 % shows at the next measured run; the 151 s before it was set the same way on powersave, and the 120 s before that on other hosts, whose times are not compared (D-RU5OXNOXJ2EKDEIZ). While a measured run waits, whatever else runs on the measuring host counts as other processes' load, which mork's builds do not add to, as the build host builds them; once it holds the lock, anything that takes the lock queues for one sample and the suite's run. A deploy's run on the target goes through budget.sh's gate (budget_run_wait, given the target's lock): a measurement waits for a quiet target without the lock and then takes it, and a run there that measures nothing takes the lock exclusively without the wait and is never void. The suite's growth shows at every merge against main, with the ledger of server tests (D-XZPKTZAKR3B25SHE); the shared tests' pinned targets (`.config/test-targets.txt`) gate those tests alone. The night and crowd tests ignored under ope_0401 are a named suite of this kind (`mise run suite-named`, run at the triggers EXEMPTIONS.md names), so the cheaper ordinary suite keeps their checks (owner, 2026-12-18, suite-coverage). The walk and doll tests also ignored there are not in it: their checks are accepted losses until B-GMWKGKJRQX5U3OZM gives them active homes (owner, 2026-12-18, agent2-merge).
