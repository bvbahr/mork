---
status: accepted
importance: structural
date: 2026-12-08
read_if:
  - you add a test or a suite step, or a step gets slower
  - a CI run goes red on a budget
  - you add a dependency, a header or a crate
refs:
  - scripts/budget.sh
  - scripts/test.sh
  - scripts/stamp.sh
  - mise.toml
  - .github/workflows/ci.yml
supersedes:
  - D-LLHSP6UXEYNJMLBR
---

# D-4DCUEZRCVRYPM5K4 The development cycle stays lean: the whole suite within 120 s on the build host, CI holding the steps a runner's speed swings least

## Context
mork is built by a person and several coding agents in parallel, iterating on rob1, the build host, with GitHub's runners as CI. Every build and test run sits inside that loop many times an hour, so its cost compounds. A single 120 s budget held on CI failed green runs on runner speed alone: over 19 runs of 2026-12-07 the whole suite went 102-138 s, the software-drawn window steps 18-47 s of it, while every other counted step stayed at 79-94 s (the Rust step 59-76 s).

## Decision
- The whole suite stays within 120 s, judged on the build host, where the cycle runs, when the lead runs it there at each overarching review and each milestone measure. Such a run counts only when it holds the build host's measurement lock exclusively, other processes used at most 7 % of the machine's CPU during it (their CPU time over threads × wall time), and its stamp names the governor as powersave, which budgets are judged on (D-CBCY4M2MH23FPM7A); a run that misses one is void, neither pass nor fail, and is run again (owner, 2026-12-08). A change that would break it makes tests cheaper or moves them, rather than raising it.
- A measured run waits for a quiet host before it starts (owner, 2026-12-08, quiet-rob1 = wait-quiet): after its builds, it starts once other processes used at most the 7 % over a 10 s sample. It holds the lock exclusively through the wait, so the wait is bounded by the longest a run may hold that lock without measuring, an hour (mise.toml's TEST_QUIET_WAIT_SECONDS); a host not quiet by then leaves the run void. A machine whose governor is not powersave leaves it void at once, without the wait.
- A measured run is judged on its exit when its tests fail too: a failure under conditions that make the run void is void, and its failure not judged; one under conditions that count stands as a failure. A run killed by a signal is not judged at all: the shell runs no exit handler for it.
- On CI every counted step but the software-drawn ones is held to 105 s, about ten seconds over the slowest of those runs; CI prints the whole suite's time beside it. Builds count toward neither.
- C sources and Rust crates are engineered for lean build times: build time is a design constraint, weighed like frame time, and build and test times are measured and visible.

## Why
A time means something only beside the load it ran under, and the load average lags a run, while the other processes' share of the CPU during it is measured over the run itself. Fast feedback keeps quality high: a suite that runs quickly is run on every change. A budget that trips on a shared runner's speed blocks merges and teaches everyone to re-run reds, so CI holds what a runner swings least and the build host judges the rest (owner, 2026-12-08). Build cost grows with every header and dependency, and agents in parallel worktrees multiply it. Other projects on rob1 do not take mork's lock, and their load ruined the first measured runs; waiting for quiet before a run starts is the owner's answer, and load that returns mid-run voids it. A failure under such load says nothing about the code, so it is void rather than read as evidence against it.

## Consequences
Headers stay small; third-party sources compile once into an immutable store keyed by the compiler that built them, which CI caches, and only build.sh compiles in release (D-RUITRHNFD63Y27BG). A test that cannot fit becomes a named suite run on purpose. The drawn scenarios are one: they run in CI's Scenarios step (.github/workflows/ci.yml), outside the suite's 120 s, and a failed draw fails the job before a merge. A slowdown in the drawn steps shows only in a build-host run, so the scheduled ones must happen; the first may show whether 120 s still fits (CI's whole-suite times reach 116 s). While a measured run waits, mork's deploys' builds and the builds that take the lock shared queue behind it, for up to an hour.
