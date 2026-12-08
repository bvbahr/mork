---
phase: finalize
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
Each CI job's timeout is a stated margin over measured runs, cold and warm, so a hang fails soon and a slow green run is never killed. windows went down, from 15 to 9 min; linux went up, from 15 to 23 min, because a green run came within 49 s of the old limit (47976275533, 851 s) and a run with every cache cold took 14.9 min.

## Scope
In: `timeout-minutes` of both ci.yml jobs from measured runs, cold and warm; keying the actor-fixtures cache on exactly what `scripts/fixtures.sh` keeps a set on; dropping the two linker settings zig warns about in `scripts/zig-cc.sh`.
Out: making the linux job faster otherwise (its time is builds and the reference fetch, not the suite).

## Context & constraints
Both jobs kept the 15-minute timeout set before any run existed. Measured on the 11 green runs of 2026-12-08 (`gh run view --json jobs` for times, each job's log for its cache hits). A run is warm when rust-cache restored a full match and, on linux, the actor-fixtures cache hit. The fixtures cache missed on most of those runs: its key hashed all of `content/**`, a superset of what decides whether `fixtures.sh` keeps a set, so any content edit missed it. A killed job saves no cache, so a timeout under the cold run would stay red, and the linux timeout is set against the cold run.

### Origin
Promoted from backlog: B-4HIJHV7WGT2HHLLC Tighten the CI job timeouts from a measured run

### Why
CI is the suite now (D-SC4FSQVV67QKFLLA), and both jobs keep the 15-minute timeout set before any run existed, so a hung job holds a runner for 15 minutes before it fails. A timeout a margin over the real run fails a hang in minutes.

### Notes
perf. The first green GitHub run (47376804089) took 2.5 min for linux and 1.8 min for windows cold. Measure a warm run (rust-cache restored), then set each timeout to a margin over it. The same pass can quiet zig's deprecated linker-optimization warning. (actionlint is already jactionlint.)


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Review the branch at its tip: df5be16 carries the code, CI-green as run 47988831246; the commit after it records that run in this file only.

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

Cold run: 47986580723 on scratch commit 9f4f4e7 (reverted by f199b86), with rust-cache under a throwaway prefix and not saved, mise-action's cache off, and the fixtures cache under a throwaway key (its entry deleted after). linux 893 s (14.9 min): actor fixtures 261 s (the reference fetch), build linux 157 s, ui analyzer 126 s, rust tests built in 45 s, suite 136 s. windows 185 s (3.1 min), cross-build 164 s.

- The rule for both: at least 1.5× the slowest run of any kind and 2× the slowest warm run, rounded up. Runner speed alone swung warm runs 1.2× (linux) and 1.75× (windows), and a timeout that kills a slow green run teaches re-running reds (D-4DCUEZRCVRYPM5K4's reason for CI budgets); a killed job saves no cache, so a timeout under the cold run would stay red.
- linux: the slowest run is the cold one, 893 s (14.9 min, 47986580723); 1.5× is 22.3 min, so 23 min. Warm runs (47963649094, 47966767260, 47967596132, 47982597854) took 480-576 s; 23 min is 2.4× the slowest, 576 s (9.6 min, 47982597854). The slowest warm-rust run with a fixtures miss was 851 s (14.2 min, 47976275533), 49 s under the old 15 minutes.
- windows: the slowest run is a warm one, 248 s (4.1 min, 47976275533); 2× is 8.3 min, so 9 min. The cold run took 185 s, inside the warm runs' 142-248 s: the cache saves windows little (Harvest).
- Fixtures cache: `scripts/fixtures.sh --key` prints the key it keeps a set on (pinned commits, generator modules, compiled `actors.json`, node), and ci.yml caches the set under it after compiling the content (the "Key the actor fixtures" step, 33 s cold). A content edit that leaves the actors alone now keeps the set. The cached set is 0.8 MB; the 4 minutes a miss costs is the reference fetch, which a hit skips.
- zig's warnings: rustc passes `-Wl,-O1` to every gnu link and `-Wl,--disable-auto-image-base` to windows-gnu ones (read from rustc 1.99.1's target spec strings; the job log names only "auto-image-base options"). `scripts/zig-cc.sh` drops both with the other flags zig does not take; zig ignored both already, so the link is unchanged. The cold run's logs have no `linker stderr` line in either job. B-Z5FCBVQGAJHCDH3T is done by this.
- jactionlint and shellcheck clean locally.
- CI on 615154f: run 47984464710 green; linux 647 s (rust full match, fixtures miss, suite 117 s), windows 146 s, both inside the timeouts then set (20 and 9). Neither job's log had the deprecated-linker warning any more (it was in every earlier run); windows kept the auto-image-base one, since dropped.
- CI on df5be16: run 47988831246 green; linux 644 s (rust full match, fixtures miss: the first run under the new key, saved by it; suite 121 s), windows 153 s. No `linker stderr` line in either job.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [x] learning .work/learnings/L-KOS7KNWLXVIYVDF3-a-ci-timeout-set-before-runs-exist-goes-stale-as-t.md: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf: done: both CI timeouts set from measured cold and warm runs; windows went down, 15 to 9 min, and linux went up, 15 to 23 min, because a green run came within 49 s of the old limit and a cold run took 14.9 min; the fixtures cache now keyed exactly, so a content edit that leaves the actors alone no longer costs a 4-minute fetch. Not done: linux's job is about 2 min of suite inside 8-15 min, the rest builds and the reference fetch. Gaps: the two backlog items below.
- [x] backlog (perf) B-JIGSNOXCL7GQDU6Q: the gcc `-fanalyzer` UI build takes 94-132 s on every linux run, uncached; the largest fixed cost in the job after the Rust build.
- [x] backlog (perf) B-WXOJH5O4LP5HKW5M: the windows job's rust-cache covers little: a cold cross-build (185 s, 47986580723) was no slower than warm ones (142-248 s); find what it restores and whether the cross target's build is in it.
- [x] learning L-KOS7KNWLXVIYVDF3: the 15-minute linux timeout was within 49 s of a green run (47976275533): a timeout set before runs exist goes stale as the job grows. Re-measure the timeouts when the job grows.

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 timeouts set (linux 20, windows 9) and -Wl,-O1 dropped; CI 47984464710 green
- 2026-12-08 review should-fixes: fixtures cache keyed exactly, auto-image-base dropped, cold run measured (47986580723); linux 23, windows 9; CI 47988831246 green
- 2026-12-08 phase execute → finalize
