---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - Each ci.yml job's timeout-minutes is a stated margin over a measured warm run, with the run ids in Evidence
  - CI green on the branch
---

# task/ci-timeouts

## Purpose
A hung CI job fails in minutes, not after 15

## Scope
In: `timeout-minutes` of both ci.yml jobs from measured runs; quieting zig's deprecated `-O1` linker warning in `scripts/zig-cc.sh`.
Out: making the linux job faster (its time is builds and fixtures, not the suite); the windows link's auto-image-base warning.

## Context & constraints
Both jobs kept the 15-minute timeout set before any run existed. Measured on the 11 green runs of 2026-12-08 (`gh run view --json jobs` for times, each job's log for its cache hits). A run is warm when rust-cache restored a full match and, on linux, the actor-fixtures cache hit. The fixtures cache misses on most branch dispatches (its key covers `content/**`, and a branch sees only its own and main's caches), so the linux timeout must hold a miss too.

### Origin
Promoted from backlog: B-4HIJHV7WGT2HHLLC Tighten the CI job timeouts from a measured run

### Why
CI is the suite now (D-SC4FSQVV67QKFLLA), and both jobs keep the 15-minute timeout set before any run existed, so a hung job holds a runner for 15 minutes before it fails. A timeout a margin over the real run fails a hang in minutes.

### Notes
perf. The first green GitHub run (47376804089) took 2.5 min for linux and 1.8 min for windows cold. Measure a warm run (rust-cache restored), then set each timeout to a margin over it. The same pass can quiet zig's deprecated linker-optimization warning. (actionlint is already jactionlint.)


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Measure a cold run of each job on a scratch commit (rust-cache and mise caches bypassed), revert it, then set the timeouts against it.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
Job wall times (s), green ci.yml runs of 2026-12-08; rust = rust-cache full match, fx = fixtures cache hit:

| run | linux | rust | fx | windows | rust |
|---|---|---|---|---|---|
| 47962707153 | 476 | partial | hit | 153 | full |
| 47963649094 | 551 | full | hit | 166 | full |
| 47964875994 | 690 | partial | miss | 145 | full |
| 47966767260 | 480 | full | hit | 150 | full |
| 47967596132 | 490 | full | hit | 228 | full |
| 47972395296 | 636 | partial | miss | 142 | full |
| 47972958805 | 670 | partial | miss | 160 | full |
| 47976275533 | 851 | full | miss | 248 | full |
| 47979097767 | 647 | full | miss | 162 | full |
| 47980433500 | 645 | full | miss | 151 | full |
| 47982597854 | 576 | full | hit | 191 | full |

- linux: warm runs (47963649094, 47966767260, 47967596132, 47982597854) took 480-576 s; slowest warm 576 s (9.6 min, 47982597854). A fixtures miss adds about 4 min (fetching and preparing skelly, about 240 s in 47976275533's log), and 7 of 11 runs missed one cache or the other; slowest green 851 s (14.2 min, 47976275533), 49 s under the old 15-minute timeout. Timeout 20 min: 2× the slowest warm run, rounded up, which is 1.4× the slowest miss.
- windows: every run warm (rust full match); 142-248 s, slowest 248 s (4.1 min, 47976275533). Warm runs alone swing 1.75×, so 1.5× would sit too close; timeout 9 min: 2× rounded up.
- The margin is 2× for both because runner speed alone swung the warm runs 1.2× (linux) and 1.75× (windows), and a timeout that kills a slow green run teaches re-running reds (D-4DCUEZRCVRYPM5K4's reason for CI budgets).
- zig's warning: rustc passes `-Wl,-O1` to every gnu link; `scripts/zig-cc.sh` now drops it with the other flags zig does not take. zig ignored it already, so the link is unchanged.
- jactionlint and shellcheck clean locally.
- CI on 615154f: run 47984464710 green; linux 647 s (rust full match, fixtures miss, suite 117 s), windows 146 s, both inside the new timeouts. Neither job's log has the deprecated-linker warning any more (it was in every earlier run); windows keeps the auto-image-base one.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: done: both CI timeouts set from measured runs, a hang now fails windows in 9 min; not done: linux's time, about 2 min of suite inside 8-14 min of job, all of the rest builds and fixtures; gaps: the two backlog items below.
- [ ] backlog (perf): the actor-fixtures cache misses on most branch dispatches (key covers all of `content/**`; a branch cannot read a sibling's cache), costing about 4 min a run; key it on what the fixtures read, or save it from main whenever its key changes.
- [ ] backlog (perf): the gcc `-fanalyzer` UI build takes 94-132 s on every linux run, uncached; the largest fixed cost in the job after the Rust build.
- [ ] backlog: the windows link warns "auto-image-base options are unimplemented and ignored" (rustc's `-Wl,--enable-auto-image-base`); the same drop in `scripts/zig-cc.sh` would quiet it.
- [ ] learning: the 15-minute linux timeout was within 49 s of a green run (47976275533); a timeout set before runs exist goes stale as the job grows, and the linux job grew past its "loose" guess.

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 timeouts set (linux 20, windows 9) and -Wl,-O1 dropped; CI 47984464710 green
