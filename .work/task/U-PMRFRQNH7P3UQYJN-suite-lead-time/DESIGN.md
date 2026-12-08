# Design

## Problem
Before the suite's first test runs, `scripts/test.sh` prepares: content, asset unpack, actor fixtures,
the Rust test build, the linux and asan builds and the Luau analyzer, one after another. The budget
leaves those steps out (D-SC4FSQVV67QKFLLA), but every run still pays for them. On rob1 that is about
2-3 minutes. On CI it is about 5 minutes inside the Test step, and CI pays the same compile again in
its Pinned assets step. The question is where that time goes, what of it is rebuilt without need, and
what can be cut without weakening what the suite proves or CI's clean build of mork's own code.

### Evidence: where the lead time goes
All numbers are seconds, read from the `--- <step>: N s` lines that `budget.sh#run_step` prints. The
sources are as follows:
- **CI-40**: the linux job logs of 40 green ci.yml runs from 2026-12-07 and 2026-12-08, which earlier
  units kept in the session scratchpad. The figures are aggregated in the scratchpad file
  `U-PMRFRQNH7P3UQYJN-ci-prepare.txt`.
- **CI-4**: the per-step times of runs 48184530705, 48185317826, 48186034952 and 48186670688, from
  `gh run view --json jobs`. They are saved as `U-PMRFRQNH7P3UQYJN-run-*.json`.
- **rob1**: the suite logs of the 2026-12-08 review-3 runs (`rob1-suite.log`, `rob1-suite-2.log`) and
  the judged runs 1 and 2 (`/home/agent1/scratch/mork/U-2RO7LTGYAKJ2YYUK/judged-run*.log`), all in the
  main checkout, plus one cold agent worktree run (`U-333QZIPE2XNELDGU/test-1.log`).

| part | what runs | CI-40 median (range) | rob1, warm checkout | rob1, new worktree | cached between runs? |
|---|---|---|---|---|---|
| content | `cargo run -p mork-content` (dev), then the Jsonnet evaluation | 8 (0-12); since ci.yml's Key step compiles it first, 11-15 s in that step | 10-16 | n/a | cargo's own freshness. The evaluation itself is 0.15 s (CI's Pinned assets step, warm) |
| unpack assets | `cargo run --release -p mork-assets -- unpack` | 2 (1-2) before 0c78bd7, 7-12 after; the output starts 11.4 s into its 12 s (run of `ci2-full`) | 9-36 | 8 | the unpack is cached by digest; **the compile is redone every run** (below) |
| actor fixtures | `scripts/fixtures.sh` (node) | 0 on a hit; 159-261 on a miss | 0-3 | 186 | by `fixtures.sh --key`: an actions/cache on CI, `$MORK_OUT/fixtures` on rob1 |
| build rust tests | `cargo nextest run --no-run` (dev, opt-level 2 for core and server) | 31 (16-51) | 33-105 | 38 | rust-cache restores the dependencies; the workspace crates compile again on each run, as they should when the code changed |
| build linux | build.sh: cbindgen, deps.sh, `cargo build --release` of capi and server, `cargo test --release --test world --no-run`, vendor C/C++ (Luau, Dear ImGui, TLSF, sokol), the client | 99 (87-157) | 52-70 | 123 | cargo: **the release dependency tree compiles again on every CI run** (below). Vendor objects: only in `$MORK_OUT`, so never on CI, and on rob1 once per checkout |
| — of which cargo release | capi and server | 33-54 | 32-40 (75 on a loaded host) | | |
| — of which world-test | `cargo test --release -p mork-server --test world --no-run` | 12-17 | 14-28 | | the suite does not run it (below) |
| — of which C/C++ | vendor objects and the client | about 50-78 (the rest) | about 5-10 | | |
| build asan | build.sh asan: Luau, ImGui and TLSF again under gcc and ASan, then the client | 42 (36-59) | 5-7 | 40-64 | `$MORK_OUT/asan/vendor`: never on CI, and on rob1 once per checkout |
| build ui analyzer | cmake builds Luau's analyzer, Luau a third time | 100 (77-132) | 0-1 | 87-124 | `$MORK_OUT/luau-analyze`: never on CI, and on rob1 once per checkout |
| nextest start-up | listing and process spawn inside "rust tests" | not seen on its own | | | small: it is inside the 59-76 s of "rust tests" |
| **prepare total** | | **about 280 (median), up to about 390** | **about 120-190** | **about 525** | |
| rust tests (counted) | for scale | 65 (59-76) | | | |

CI-4 shows the same at the job level. The linux job took 576-1015 s. Of that, Test took 419-833 s;
setup (checkout, apt, mise, caches) about 50-60 s; Key 11-15 s; Check 16-22 s; Pinned assets 29-40 s;
Scenarios 40-64 s. The windows job took 150-236 s.

## Root cause

**R1. Two release cargo environments share one target folder, so each run recompiles the release
tree.** `build.sh` runs cargo with `MORK_BUILD_ID`, the zig linker
(`CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER`) and zig as `CC_x86_64_unknown_linux_gnu`. The suite's
unpack (`test.sh`) and `mise-tasks/assets`, which CI's Pinned assets step runs, call
`cargo run --release -p mork-assets` with none of the three. `core/build.rs` declares
`rerun-if-env-changed=MORK_BUILD_ID`. Since 0c78bd7 (2026-12-08 05:21), mork-assets depends on
mork-core. So the two environments invalidate each other's mork-core release build, and everything
above it, every time they alternate. The evidence:
- CI's Pinned assets step runs 8 minutes after the suite's unpack built the same binary, yet spends
  38 s compiling before its first line (`ci2-full`: 20:55:33.79 → 20:56:11.57).
- The unpack's 12 s is 11.4 s of compile. The unpack step was 1-2 s on every CI run before 0c78bd7
  and 7-12 s after it.
- On a full-match rust-cache, build linux recompiles all 65 crates of the release tree (libc,
  proc-macro2, serde, ring, tokio, quinn…) on every run. The windows job's cross build, which only
  `build.sh` builds, on the same kind of cache, recompiles only core, server and capi. The linker and
  CC variables probably cause the dependency tree's share, as `MORK_BUILD_ID` does mork-core's. The
  fingerprint log in the measurement below names the exact variable for each crate.

This is the one way per thing that went missing. The release build of mork's Rust has one
environment in `build.sh`, and the other callers do not use it.

**R2. The suite builds an artefact it does not run.** `build.sh linux` builds the optimised world
scenarios (`world-test`, the third release compile of mork-core, with test-support's features) "for
the runs on other machines". Only `bundle.sh` and `world.sh` read it. The suite pays 12-17 s for it on
CI and 14-28 s on rob1.

**R3. Pinned third-party C/C++ is compiled from scratch on every CI run, and once per checkout on
rob1.** Luau is compiled three times: in the linux vendor objects, in the asan vendor objects and in
the analyzer's cmake build. Dear ImGui and TLSF are compiled twice. All of it lives in the checkout's
`$MORK_OUT`, which no CI cache covers and which on rob1 is keyed by the checkout's path. Every new
agent worktree therefore starts cold (33 per-checkout folders sit under rob1's MORK_BUILD), even
though the inputs are pinned (`client/deps.pin`) and `vendor.sh` already keys its objects on pin and
command. This is about 190-220 s of CI's 280 s. D-4DCUEZRCVRYPM5K4's Consequences already say
"third-party sources compile once and are cached". The caching exists within one checkout only.

**R4. Everything runs serially.** The analyzer's cmake build depends on nothing of mork's, yet it
waits for both cargo builds and both C builds. Whether running it alongside them would help depends
on idle cores, which no log shows. Each build is already parallel: cargo uses -j, `vendor.sh` uses
-P nproc, cmake uses -j nproc. The idle cores would come from the serial tail of mork-core's codegen.

What is **not** a cause:
- Content: the evaluation takes 0.15 s, and the rest is mork-content's compile, which cargo already
  keeps fresh.
- The fixtures: already cached by key.
- nextest start-up: too small to see.
- The C client: seconds.

## Approach
Recommendation, in order of saving per cost:

1. **O1, one release environment, and world-test out of the suite's build. Do it first.** It is a small
   script change that removes a real inconsistency.
   - `scripts/env.sh` gets one function that sets the release build's environment: `MORK_BUILD_ID`,
     the zig linker, and the CC and AR variables now exported inside `build.sh`. `build.sh`,
     `test.sh`'s unpack and `mise-tasks/assets` all build through it. Rust's release build for Linux
     then has one environment, as D-25NNWIRHCCKJBMSL means it to ("one zig cc for Linux").
   - `world-test` moves from `build.sh linux` to the scripts that ship or run it (`bundle.sh`,
     `world.sh`), with its identity and glibc-floor check.
   - Saves per CI run: unpack about 10 s, Pinned assets about 35 s, world-test 12-17 s, and the
     release tree's rebuild in build linux (up to about 30 s; the measurement settles it). That is
     **about 60-90 s**, and about 25-60 s per rob1 run.
   - Weakens nothing. The suite builds and runs every binary it tests. CI still compiles all of
     mork's code from clean, and the world scenarios still compile in the dev profile under nextest.
     The only check lost from the suite is a release-only compile failure of `world`, which the next
     bundle or deploy still catches.
2. **O2, third-party outputs cached by their pinned inputs. Do it next.**
   - On CI, one actions/cache holds `$MORK_OUT/deps`, the linux and asan vendor object folders and
     `luau-analyze`. Its key comes from a `--key` mode like `fixtures.sh --key`: the deps pin, the
     zig, gcc and cmake versions, and the vendor commands.
   - On rob1, those outputs move from the per-checkout `$MORK_OUT` to a folder under `MORK_BUILD`
     keyed by the same key, as the fixtures' reference checkouts already are. A new folder is made
     beside its final place and renamed into it, as `fixtures.sh#fetch` does.
   - `vendor.sh`'s mtime test then goes: a pinned dependency's sources do not change under one pin,
     and a restored cache would otherwise look older than a fresh fetch.
   - Saves **about 150-190 s per CI run** and 3-4 minutes the first time a new rob1 worktree runs the
     suite.
   - Costs one cache step, one key, and moving three folders in `env.sh`.
   - Must not weaken: mork's own C (`client/src`) and Rust are still built from clean on every CI
     run. Only pinned third-party code comes from the cache, which is the rust-cache and fixtures
     precedent and D-4DCUEZRCVRYPM5K4's stated consequence.
3. **O3, overlapping the independent builds. Only if the measurement shows idle cores after O1 and
   O2.** Once O2 caches the analyzer, there is little left to overlap.

## Alternatives considered
- **O3 now (concurrent prepare steps).** It lost because it costs the most complexity:
  - POSIX sh background jobs, with each one's status and time collected in `budget.sh#run_step`.
  - Interleaved logs, which hurt the failure output people read.
  
  It also has an unknown saving on a 4-vCPU runner where cargo, cmake and `vendor.sh` already use
  every core. O2 removes most of what it would overlap.
- **sccache, or a wider cargo cache.** rust-cache already restores the dependencies. Once R1 is gone,
  what CI recompiles is mork's own crates, which change on nearly every run. sccache would add a tool,
  a wrapper and a cache backend, and it does not cache proc-macros, build scripts or links. On rob1 it
  would share dependencies across worktrees, but agents test on CI rather than build locally
  (CLAUDE.local.md), so the saving lands where little is spent.
- **Content and asset caching keyed by an input hash in the scripts.** The content evaluation takes
  0.15 s and the unpack is already cached by digest. Their cost is cargo compiling the tools. Hashing
  their sources in a script would reimplement cargo's freshness check in shell, which is an inner
  platform. Fixing R1 removes the redundant compiles at their cause.
- **Splitting the cold build out of the suite (a separate CI job), or nextest archive reuse.** The
  budget already leaves builds out (D-SC4FSQVV67QKFLLA). A second job adds a runner's setup (about
  50-60 s) and an artefact transfer for the same compile. An archive pays off when one machine builds
  and another runs, and here the same machine does both.
- **A separate target folder for the tools.** It would stop the alternation by building twice and
  keeping both. It treats the symptom, doubles the cold build and leaves two environments, which goes
  against one way per thing.

Harvest candidates: one release environment as a decision, or as an amendment to
D-25NNWIRHCCKJBMSL's Consequences; and O2's third-party cache keyed by pin, shared across checkouts,
as a refinement of D-4DCUEZRCVRYPM5K4's "compile once and are cached".

## Risks & open questions
- **R1's mechanism for the dependency tree.** `MORK_BUILD_ID` provably flips mork-core. The linker or
  CC variable flipping libc, proc-macro2 and the rest is inferred from the windows job's contrast. The
  fingerprint log below confirms it. If it turns out to be rust-cache's pruning instead, O1 still saves
  the unpack, Pinned assets and world-test (about 60 s), and the rest would be a rust-cache question,
  B-WXOJH5O4LP5HKW5M's neighbour.
- **Setting `MORK_BUILD_ID` for the unpack and assets tools** gives their binaries a stamped identity.
  D-SD7M4DRPYS7VCG7N says a build id is told, never judged, so nothing reads it there. It does mean a
  content-only edit recompiles the tools' release mork-core. That is the same cost `build.sh` already
  pays, so it is not new.
- **O2's shared rob1 folder** is written by concurrent worktrees. The rename-into-place rule covers it
  only if each key's folder is complete once renamed. The fixtures' `fetch` shows the pattern.
- **Interaction with B-UZSGESRG7BYYRW2B** (build.sh compiles content): it also touches build.sh's
  preparation, so the two should land in an agreed order. Neither blocks the other.

## Measurement to run on a quiet rob1
Do not run this now: rob1 is loaded. Run it from a dedicated detached worktree of main, which nobody
commits into (a moving checkout fails build.sh), under the exclusive lock, on powersave, starting only
when `scripts/stamp.sh share-over 10` reads 7 % or less.

```sh
git -C ~/devel/mork worktree add --detach /home/agent1/scratch/mork/wt-leadtime origin/main
cd /home/agent1/scratch/mork/wt-leadtime
L=/home/agent1/scratch/mork/U-PMRFRQNH7P3UQYJN; mkdir -p $L
flock -x /home/agent1/scratch/mork/rob1.lock sh -c '
  mise exec -- scripts/stamp.sh governor; mise exec -- scripts/stamp.sh share-over 10
  # M1 cold: a fresh MORK_OUT (new worktree), cpu use sampled alongside for R4
  vmstat 1 > '$L'/m1-vmstat.log & v=$!
  mise run test > '$L'/m1-cold.log 2>&1; kill $v
  # M2 warm, nothing changed: every prepare step should be about 0 s; what is not is R1 or R2
  mise run test > '$L'/m2-warm.log 2>&1
  # M3 which variable flips which crate (R1)
  CARGO_LOG=cargo::core::compiler::fingerprint=info mise exec -- sh -c \
    "cargo run --quiet --release -p mork-assets -- unpack \$MORK_OUT/content/base \$MORK_OUT/assets" 2> '$L'/m3-unpack-fp.log
  CARGO_LOG=cargo::core::compiler::fingerprint=info mise exec -- scripts/build.sh linux 2> '$L'/m3-build-fp.log
  # M4 the parts of build linux, warm and with the vendor objects and analyzer cold
  PS4="+ \$(date +%s.%N) " mise exec -- sh -x scripts/build.sh linux 2> '$L'/m4-linux-trace.log
  mise exec -- sh -c "rm -rf \$MORK_OUT/linux/vendor \$MORK_OUT/asan/vendor \$MORK_OUT/luau-analyze"
  PS4="+ \$(date +%s.%N) " mise exec -- sh -x scripts/build.sh linux 2> '$L'/m4-linux-vendor-cold.log
  /usr/bin/time -v mise exec -- scripts/build.sh asan 2> '$L'/m4-asan-vendor-cold.log
  /usr/bin/time -v mise exec -- scripts/ui-analyze.sh build 2> '$L'/m4-analyzer-cold.log
  mise exec -- scripts/stamp.sh share-over 10'
rg -n "dirty|stale|changed" $L/m3-*-fp.log | head -40
```

Read off:
- From M2: the `--- unpack assets` and `--- build linux` seconds. They should be near 0, and anything
  above that is R1 or R2.
- From M3: the named fingerprint cause per crate, whether `MORK_BUILD_ID`, the linker or CC.
- From M4: the seconds per part.
- From the vmstat in M1: idle CPU during the builds, which decides O3.

After O1 lands, M2 run again should show unpack and build linux near 0. On CI, the next two runs'
Pinned assets step should drop to about 1 s and build linux should compile only the workspace crates.
