# Design

## Problem
Before the suite's first test runs, `scripts/test.sh` prepares: content, asset unpack, actor fixtures,
the Rust test build, the linux and asan builds and the Luau analyzer, one after another. The budget
leaves those steps out (D-SC4FSQVV67QKFLLA), but every run still pays for them: about 2-3 minutes on
rob1, and on CI about 5 minutes inside the Test step plus another compile in the Pinned assets step.
The question is where that time goes, what of it is rebuilt without need, and what can be cut without
weakening what the suite proves or CI's clean build of mork's own code.

### Evidence: where the lead time goes
All numbers are seconds, read from the `--- <step>: N s` lines that `budget.sh#run_step` prints. The
sources are as follows:
- **CI-40**: the linux job logs of 40 green ci.yml runs from 2026-12-07 and 2026-12-08, which earlier
  units kept in the session scratchpad. 37 of them predate 0c78bd7, which gave mork-assets a
  dependency on mork-core; 3 come after it. The figures are aggregated in the scratchpad file
  `U-PMRFRQNH7P3UQYJN-ci-prepare.txt`.
  - 11 of the 40 missed the fixtures cache (159-261 s). The misses cluster around the changes to its
    key scheme, so the fixtures column below shows hits.
- **CI-4**: the per-step times of runs 48184530705, 48185317826, 48186034952 and 48186670688, from
  `gh run view --json jobs`. They are saved as `U-PMRFRQNH7P3UQYJN-run-*.json`.
- **rob1**: the suite logs of the 2026-12-08 review-3 runs (`rob1-suite.log`, `rob1-suite-2.log`) and
  the judged runs 1 and 2 (`/home/agent1/scratch/mork/U-2RO7LTGYAKJ2YYUK/judged-run*.log`), all in the
  main checkout, plus one first-ever worktree run (`U-333QZIPE2XNELDGU/test-1.log`).

| part | what runs | CI before 0c78bd7, median (range), n=37 | CI after 0c78bd7, n=3 | rob1, warm checkout | rob1, new worktree | cached between runs? |
|---|---|---|---|---|---|---|
| content | `cargo run -p mork-content` (dev), then the Jsonnet evaluation | 8 (0-12) | 0 in the suite; 11-15 in ci.yml's Key step | 10-16 | n/a | cargo's own freshness. The evaluation itself is 0.15 s |
| unpack assets | `cargo run --release -p mork-assets -- unpack` | 1-2 | 7-12; the output starts 11.4 s into the 12 s | 9-36 | 8 | the unpack is cached by digest; the compile is redone every run (R1) |
| actor fixtures | `scripts/fixtures.sh` (node) | 0 on a hit | 0 on a hit | 0-3 | 186, first ever on the host | by `fixtures.sh --key`: an actions/cache on CI, `$MORK_OUT/fixtures` on rob1 |
| build rust tests | `cargo nextest run --no-run` (dev, opt-level 2 for core and server) | 30 (16-45) | 41-51 | 33-105 | 38 | rust-cache restores the dependencies; the workspace crates compile on each run |
| build linux | build.sh: cbindgen, deps.sh, `cargo build --release` of capi and server, `cargo test --release --test world --no-run`, vendor C/C++ (Luau, Dear ImGui, TLSF, sokol), the client | 99 (87-143) | 118-157 | 52-70 | 123 | cargo: the release dependency tree compiles on every CI run (R1). Vendor objects: only in `$MORK_OUT` |
| — of which cargo release | capi and server | 33 (29 dependency crates) | 50-54 (all 65 crates) | 32-40 (75 on a loaded host) | | |
| — of which world-test | `cargo test --release -p mork-server --test world --no-run` | 12 | 14-17 | 14-28 | | the suite does not run it (R2) |
| — of which C/C++ | vendor objects and the client | about 50-78 (the rest) | about 50-78 | about 5-10 | | |
| build asan | build.sh asan: Luau, ImGui and TLSF again under gcc and ASan, then the client | 42 (36-57) | 42-59 | 5-7 | 40-64 | `$MORK_OUT/asan/vendor`: never on CI, and on rob1 once per checkout |
| build ui analyzer | cmake builds Luau's analyzer, Luau a third time | 99 (77-132) | 89-126 | 0-1 | 87-124 | `$MORK_OUT/luau-analyze`: never on CI, and on rob1 once per checkout |
| nextest start-up | listing and process spawn inside "rust tests" | not seen on its own | | | | small: inside the 59-76 s of "rust tests" |
| **prepare total** (fixtures hit) | | **about 270 (232-372)** | **300, 388, 394**, plus 11-15 in the Key step | **about 120-190** | **about 525, first ever** | |
| rust tests (counted) | for scale | 65 (59-76) | 65-75 | | | |

CI-4 shows the same at the job level. The linux job took 576-1015 s. Of that, Test took 419-833 s;
setup (checkout, apt, mise, caches) about 50-60 s; Key 11-15 s; Check 16-22 s; Pinned assets 29-40 s;
Scenarios 40-64 s. The windows job took 150-236 s.

The new-worktree figure is a first-ever figure. Its 186 s of fixtures includes fetching and preparing
the two reference repos, which happens once per pin per host into `MORK_BUILD/reference`. Later new
worktrees pay only the generation, which no log isolates; the measurement below times it.

## Root cause

**R1. Two release cargo environments share one target folder, so each run recompiles the release
tree.** `build.sh` runs cargo with three settings: `MORK_BUILD_ID`, the zig linker
(`CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER`) and zig as `CC_x86_64_unknown_linux_gnu`. Two
other callers run `cargo run --release -p mork-assets` with none of them: the suite's unpack
(`test.sh`) and `mise-tasks/assets`, which CI's Pinned assets step runs. Each environment invalidates
what the other built. The cited logs settle which setting invalidates what:
- **The target linker invalidates the whole dependency tree.** It is part of every crate's
  fingerprint, and with no `--target`, host and target share it. Before 0c78bd7, build linux
  recompiled 29 dependency crates on every CI run, including cfg-if and unicode-ident, which have no
  build script, so only the linker can have changed them (`runs/job-147215812722.log`). The windows
  job's cross build, which only `build.sh` builds, recompiles only core, server and capi on the same
  kind of cache.
- **CC_\* adds ring**, through the cc crate's `rerun-if-env-changed`.
- **`MORK_BUILD_ID` adds mork-core and everything above it.** `core/build.rs` declares
  `rerun-if-env-changed=MORK_BUILD_ID`. Since 0c78bd7 (2026-12-08 05:21), mork-assets depends on
  mork-core, so the alternation now also reaches the tools and the whole tree of 65 crates:
  - The unpack went from 1-2 s to 7-12 s.
  - CI's Pinned assets step runs 8 minutes after the suite's unpack built the same binary, yet spends
    38 s compiling before its first line (`ci2-full`: 20:55:33.79 → 20:56:11.57).

On CI the alternation also fixes what rust-cache holds. A full-match key is never saved again, and
the run that first saved it ended with Pinned assets, so the cache holds the dependency tree as the
tools built it. Every `build.sh` after that rebuilds the tree. rust-cache also drops workspace
crates, so mork-core is compiled on every CI run whatever the environment. Only the dependency tree
and the duplicate compiles are R1's.

This is the one way per thing that went missing: mork's release Rust has two callers with different
environments.

**R2. The suite builds an artefact it does not run.** `build.sh linux` builds the optimised world
scenarios (`world-test`) "for the runs on other machines". That is the third release compile of
mork-core, with test-support's features. Only `bundle.sh` and `world.sh` read it. The suite pays
12-17 s for it on CI and 14-28 s on rob1.

**R3. Pinned third-party C/C++ is compiled from scratch on every CI run, and once per checkout on
rob1.**
- Luau is compiled three times: in the linux vendor objects, in the asan vendor objects and in the
  analyzer's cmake build. Dear ImGui and TLSF are compiled twice.
- All of it lives in the checkout's `$MORK_OUT`. No CI cache covers it, and on rob1 that folder is
  keyed by the checkout's path, so every new worktree starts cold (35 folders and 68 GB sit under
  rob1's MORK_BUILD).
- This is about 190-220 s of CI's preparation.
- D-4DCUEZRCVRYPM5K4's Consequences say "third-party sources compile once and are cached", but the
  caching works within one checkout only. Its key is also incomplete: `vendor.sh`'s stamp holds the
  pin and the command, not the compiler's version, so a zig bump does not invalidate the objects.

**R4. Everything runs serially.** The analyzer depends on nothing of mork's, yet it waits for both
cargo builds and both C builds. Whether running it alongside them would help depends on idle cores on
the CI runner (4 vCPU), which no log shows. Each build is already parallel: cargo uses -j,
`vendor.sh` uses -P nproc, cmake uses -j nproc.

What is **not** a cause:
- Content: the evaluation takes 0.15 s, and the rest is mork-content's compile, which cargo already
  keeps fresh.
- The fixtures on a cache hit.
- nextest start-up: too small to see.
- The C client: seconds.

## Approach
Recommendation, in order of saving per cost:

### O1: the tools build in dev, and world-test only when a deploy asks. Do it first.
- **The tools build in dev.** Drop `--release` from the two mork-assets calls (`test.sh`'s unpack and
  `mise-tasks/assets`), so they build in the dev profile as `content.sh` builds mork-content.
  - `build.sh` becomes the only release caller, so there is one release environment by construction:
    tools use the dev profile, and shipped binaries come from `build.sh`.
  - D-SD7M4DRPYS7VCG7N stays as written: plain cargo does not stamp, and the tools are plain cargo.
  - The tools then share the dev mork-core that `content.sh` compiles anyway, at opt-level 2
    (`Cargo.toml`): both tools take mork-core with its default features. nextest's `--workspace` build
    unifies the server's `test-peers` feature into it, so it compiles a mork-core of its own, as it
    already does beside content's.
- **world-test is built only when the caller asks.** `build.sh` stays the one build site. It builds
  world-test only when its caller asks for the bundle, `build.sh linux --bundle`: `deploy.sh` asks,
  and `test.sh` does not. A later release binary only the bundle ships (task/harness-language's
  release harness) joins the same flag.
  - The removal of the world identity at the start of every build stays (`build.sh`, the `rm -f` of
    `world_identity`). So a build that did not make world-test leaves none, and a stale world-test
    fails loudly at `stamp.sh built` in `bundle.sh` and `world.sh` (D-APOFYGVUKEGASUON).
  - The glibc floor check covers world-test whenever it is built.
- **Saves per CI run:**
  - The unpack: about 10 s, now real, since mork-core dev is already compiled for content.
  - Pinned assets: about 35 s.
  - world-test: 12-17 s.
  - The release dependency tree in build linux, about 20-30 s of its cargo time. This one comes once
    rust-cache saves a key whose state `build.sh` left, which happens at the next Cargo.lock or
    toolchain change, or at a bump of rust-cache's prefix key.

  That is about 60-90 s per CI run, and 25-60 s per rob1 run.
- **Weakens nothing.** The suite builds and runs every binary it tests, and CI still compiles all of
  mork's code from clean. The world scenarios still compile in dev under nextest. A release-only
  compile failure of `world` shows at the next deploy rather than in the suite. The owner decides
  whether that is acceptable (Review, call 2).
- **What to check in the first CI log after O1:**
  - The unpack's own run time in dev: sha2 hashes about 7 MB unoptimised. Read from the step's line
    and its first output.
  - That the unpack compiles no mork-core of its own, beside content's: the `--- unpack assets` time
    tells.
  - That Pinned assets runs in about 1-2 s.
  - That build linux compiles only core, server and capi once the rust-cache key renews.

### O2: pinned third-party outputs in a content-keyed, immutable store. Do it right after O1.
- **Each output's stamp is the correctness authority.** It holds:
  - the dependency's pinned commit and, for Luau, `client/vendor/luau_config.h`;
  - the compiler's identity: `zig version` for the zig variants, `gcc --version`/`g++ --version` for
    asan, and cmake's own `c++ --version` for the analyzer;
  - the command, written relative to the repo and deps roots. The absolute `$here` and `$deps_dir`
    paths differ per worktree, and with them in the key nothing would ever be shared.
- **The store is per output, immutable and variant-generic.** It lives under
  `MORK_BUILD/third-party/`:
  - `deps/<name>-<commit>` for the sources;
  - `vendor/<variant>/<name>-<key>` for the objects of linux, asan and windows alike (the windows job
    compiles the same vendor C++);
  - `luau-analyze/<key>`, holding the analyzer binary only, not cmake's build tree.

  Each folder's name is the key of its stamp: `store_key` in `env.sh`, with the stamp kept inside it.
  The analyzer's stamp holds the Luau pin, cmake's version, the compiler's (cmake is told that
  compiler) and the configuration. The vendor stamp also lists the sources, so a changed list is a new
  folder rather than a missing object. Each stamp also holds the checksum of the script that lays its
  folder out, so a changed layout is a new folder in rob1's store, which no CI key rotates.
  A folder of the store is never changed once it exists. `vendor.sh`'s `find -delete` never runs in
  a shared folder: a new key is a new folder.
- **Folders are made in full, then renamed into place.** An output is built in `mktemp -d` beside its
  target and moved into place with `mv -T`. A worktree that loses the race discards its copy.
  `vendor.sh`'s mtime test becomes "the folder exists". `fixtures.sh#fetch`'s pattern is not copied:
  its fixed `.partial` name, `rm -rf` and `mv` onto an existing folder are unsafe when two worktrees
  race. That race is a Harvest item.
- **On CI, one actions/cache of `MORK_BUILD/third-party`, with a conservative key.** The key is a hash
  of `client/deps.pin`, `client/vendor/luau_config.h`, the scripts that build the outputs (`env.sh`,
  `deps.sh`, `vendor.sh`, `build.sh`, which holds the vendor commands, and `ui-analyze.sh`), and the
  versions the compilers print (zig, cmake, gcc, g++, c++), read in the job. The versions stand in for
  the mise toolchain pins: `mise.toml` also holds the budgets and changes most weeks, and gcc and
  c++ come from the runner's image, which no pin names. There are no restore-keys and no hand-kept
  `--key` list spread over three scripts: a key that changes too often costs one cold run, and the
  per-output stamps keep a restored store correct.
- **Pruning.** Nothing prunes `MORK_BUILD` today. The store adds a key per pin and toolchain change.
  Pruning is a backlog item (Harvest): a task that removes the store's keys no current pin names, and
  per-checkout folders whose checkout is gone.
- **The fixtures set does not join the store now.** The reference repos are already shared under
  `MORK_BUILD/reference`, once per pin per host. Generation in a new worktree is not isolated in any
  log. If the measurement shows it costs more than a few seconds, it joins the store, keyed by
  `fixtures.sh --key`, under the same immutability rules.
- **Saves** about 150-190 s per CI run, and 3-4 minutes the first time a new rob1 worktree runs the
  suite.
- **Must not weaken:** mork's own C (`client/src`) and Rust are still built from clean on every CI
  run. Only pinned third-party code comes from the store, which follows D-4DCUEZRCVRYPM5K4 and the
  rust-cache and fixtures precedent.

### O3: overlapping the independent builds. Only if CI shows idle cores after O1 and O2.
The question belongs on the 4-vCPU runner. Sample `vmstat 1` through the Test step of one CI run
after O1 and O2. Once O2 caches the analyzer, there is little left to overlap. O3 is not a call for
the owner.

## Alternatives considered
- **One stamped release environment for every release caller.** This was the first O1: one function
  in `env.sh` that sets `MORK_BUILD_ID`, the linker and CC for `build.sh`, the unpack and the assets
  task. It lost to the dev profile for three reasons:
  - It stamps tools, which D-SD7M leaves unstamped.
  - Its unpack saving on CI was misattributed: rust-cache drops workspace crates, so the unpack would
    still compile release mork-core.
  - It collides with task/harness-language, which moves `stamp name` into mork-harness, a binary
    `build.sh` builds. `test.sh` unpacks before `build.sh` runs, so the unpack would need the stamp
    before the harness that computes it exists. With the tools in dev, the unpack needs no stamp, and
    the collision goes away.
- **world-test built by `bundle.sh` or `world.sh`.** `world.sh` runs from the bundle on machines
  without cargo, and a second build site breaks one way per thing.
- **O3 now (concurrent prepare steps).** It costs the most complexity:
  - POSIX sh background jobs, with each one's status and time collected in `budget.sh#run_step`.
  - Interleaved logs, which hurt the failure output people read.
  
  Its saving is unknown on a runner where every build already uses every core.
- **sccache, or a wider cargo cache.** Once R1 is gone, what CI recompiles is mork's own crates, which
  change on nearly every run. sccache does not cache proc-macros, build scripts or links, and it would
  add a tool, a wrapper and a cache backend.
- **One cargo target folder shared across worktrees.** It fails three ways:
  - Cargo's target lock serialises the worktrees.
  - It breaks mise.toml's isolation rule that one checkout's build never replaces another's.
  - `build.sh`'s linker is an absolute path into each worktree, so R1 would come back between
    worktrees.
- **Content and asset caching keyed by an input hash in the scripts.** The evaluation takes 0.15 s and
  the unpack is cached by digest. Their cost is compiling the tools. Hashing their sources in a
  script would reimplement cargo's freshness check in shell, which is an inner platform.
- **A separate CI job for the cold build, or nextest archive reuse.** The budget already leaves builds
  out. A second job adds a runner's setup (about 50-60 s) and an artefact transfer for the same
  compile, and an archive pays off only when one machine builds and another runs.
- **A separate target folder for the tools.** It would stop the alternation by building twice. Once
  the tools are dev, this is moot.

## Risks & open questions
- **The dev unpack's speed.** If hashing in dev is slow enough to matter, `[profile.dev.package.sha2]`
  can set an opt-level, as Cargo.toml already does for core and server.
- **The order with B-UZSGESRG7BYYRW2B** (build.sh compiles content): both touch `build.sh`'s
  preparation, so they should land in an agreed order. Neither blocks the other.
- **The order with task/harness-language:** its step 1 waits on O1. The lead corrects its design's
  "one build site" to "tools: dev profile; shipped binaries: build.sh".

## Measurement to run on rob1
rob1 is the build host and the place to measure (do not retarget it). These are build timings, not a
measured suite run, so the measured-run rules (powersave, 7 %, the exclusive lock) do not apply, and
no suite run waits on the lock. Take the lock shared, as any local build does. Run it from a dedicated
detached worktree of main that nobody commits into (a moving checkout fails build.sh). Only M4's
seconds need a quiet host: start M4 when `uptime` reads under 1.

```sh
git -C ~/devel/mork worktree add --detach /home/agent1/scratch/mork/wt-leadtime origin/main
cd /home/agent1/scratch/mork/wt-leadtime
L=/home/agent1/scratch/mork/U-PMRFRQNH7P3UQYJN; mkdir -p $L
# t <name> <command...>: runs one command under the shared lock, logs it, and appends its seconds
t() { n=$1; shift; s=$(date +%s); flock -s /home/agent1/scratch/mork/rob1.lock "$@" > $L/$n.log 2>&1; r=$?; echo "$n $(( $(date +%s) - s )) s exit $r" | tee -a $L/times.txt; }
# M1: each prepare command of test.sh, timed directly, in a new worktree (the reference repos already fetched)
t m1-content       mise exec -- scripts/content.sh
t m1-unpack        mise exec -- sh -c 'cargo run --quiet --release -p mork-assets -- unpack $MORK_OUT/content/base $MORK_OUT/assets'
t m1-fixtures      mise exec -- scripts/fixtures.sh          # the generation alone: decides whether fixtures join O2's store
t m1-rust-tests    mise exec -- cargo nextest run --workspace --cargo-quiet --no-run
t m1-linux         mise exec -- scripts/build.sh linux
t m1-asan          mise exec -- scripts/build.sh asan
t m1-analyzer      mise exec -- scripts/ui-analyze.sh build
# M2: the same again, nothing changed; every line should be about 0 s, and what is not is R1 or R2
t m2-unpack        mise exec -- sh -c 'cargo run --quiet --release -p mork-assets -- unpack $MORK_OUT/content/base $MORK_OUT/assets'
t m2-linux         mise exec -- scripts/build.sh linux
# M3: the fingerprint's reason per crate, to record R1's mechanism beside the CI evidence
t m3-unpack-fp env CARGO_LOG=cargo::core::compiler::fingerprint=info mise exec -- sh -c 'cargo run --quiet --release -p mork-assets -- unpack $MORK_OUT/content/base $MORK_OUT/assets'
t m3-build-fp env CARGO_LOG=cargo::core::compiler::fingerprint=info mise exec -- scripts/build.sh linux
# M4 (quiet host): the parts of build linux, warm, then with the third-party outputs cold
t m4-linux-trace env PS4='+ $(date +%s.%N) ' mise exec -- sh -x scripts/build.sh linux
mise exec -- sh -c 'rm -rf $MORK_OUT/linux/vendor $MORK_OUT/asan/vendor $MORK_OUT/luau-analyze'
t m4-linux-vendor-cold env PS4='+ $(date +%s.%N) ' mise exec -- sh -x scripts/build.sh linux
t m4-asan-vendor-cold mise exec -- scripts/build.sh asan
t m4-analyzer-cold    mise exec -- scripts/ui-analyze.sh build
rg -n "dirty|stale|changed" $L/m3-*-fp.log | head -40
```

`t` takes the lock shared for each command. Read off:
- `times.txt`: the seconds per prepare part, cold and warm.
- M3: the reasons the fingerprint log gives.
- The M4 traces: the seconds of cbindgen, deps, cargo, world-test, the vendor objects and the client.

## Review
The Fable review of 9c7035d, as relayed by the lead on 2026-12-09. Each finding says whether it was
accepted, amended or rejected, and why. The body above has been changed to match.

**High**
- **H1 (accept).** The tools build in dev, as content.sh's does, and the stamped release environment
  moves to Alternatives. One release caller by construction is simpler than one shared function, and
  it keeps D-SD7M as written. The checks for the first CI log are named in O1.
- **H2 (accept).** O1 as first written would have needed the stamp before mork-harness existed in the
  suite's order. H1 removes that need, and O1 and Alternatives say so.
- **H3 (accept).** `build.sh` stays the one build site and builds world-test only when a deploy asks.
  The world identity is still removed at the start of every build, so a stale world-test fails at
  `stamp.sh built` (D-APOF). `world.sh` runs from a bundle without cargo, so it cannot build world-test.
- **H4 (accept).** O2 now covers each of the review's points:
  - the compiler's identity and `luau_config.h` in each output's stamp;
  - commands relative to the repo and deps roots, so outputs can be shared across worktrees;
  - the stamp as the correctness authority, and a conservative CI key with no restore-keys;
  - an immutable store per output, where `find -delete` never runs;
  - `mktemp -d` and `mv -T` for concurrent writers, and "the folder exists" replacing the mtime test.

  The fixtures race is a Harvest item.

**Medium**
- **M1 (accept).** I checked it against `runs/job-147215812722.log`: build linux compiles 29
  dependency crates there, including cfg-if and unicode-ident, which have no build script. R1 now
  names the linker, CC and `MORK_BUILD_ID` with what each invalidates, without "probably".
- **M2 (amend).** I added before and after columns. The after data is three runs, at 300, 388 and 394
  s, each without the fixtures, plus 11-15 s in the Key step. So "about
  300-310" holds for the fastest run only, and the table gives all three rather than one figure.
- **M3 (accept).** rust-cache drops workspace crates, so the old O1 would still have compiled release
  mork-core in the unpack. Under H1 the unpack reuses the dev mork-core that content and nextest
  compile, so the saving is real. O1 also notes that the dependency tree's saving on CI waits for a
  renewed rust-cache key.
- **M4 (accept).** The plan times each prepare command directly and makes no measured suite run, so
  nothing waits on the exclusive lock.
- **M5 (accept).** rob1 stays the measurement host, the measured-run rules are dropped from the plan,
  and O3's idle-cores question moves to a CI run after O1 and O2.
- **M6 (amend).** The new-worktree figure is now called first-ever, with the reason. The fixtures set
  stays out of O2 for now: its expensive part, the reference repos, is already shared per host, and
  M1 times the generation alone. If that costs more than a few seconds, the fixtures join the store
  under H4's rules.

**Low**
- **11 fixtures misses out of 40 (accept).** Noted in Evidence.
- **One shared cargo target folder (accept).** Added to Alternatives, with the three ways it fails.
- **The windows job compiles the same vendor C++ (accept).** The store is keyed per variant, windows
  included.
- **Only the analyzer binary (accept).** The store keeps the binary, not cmake's tree.
- **Who prunes (accept).** Nothing does today; pruning is a Harvest backlog item, named in O2.

**For the owner, recommended first:**
1. **When O1 and O2 run.**
   - Recommended: O1 now, and O2 right after it. task/harness-language's step 1 waits on O1.
   - Alternatives: O1 now with O2 to the backlog; or both to the backlog.
2. **May the release world-test leave the suite?**
   - Recommended: build it only when a deploy asks.
   - Alternatives: build it in a CI step after the suite (11-17 s); or leave it as it is.

**Answers, not calls:** each of these follows from a decision that already exists.
- The tools build in the dev profile (D-SD7M4DRPYS7VCG7N).
- CI takes third-party code from a cache (D-4DCUEZRCVRYPM5K4).
- The store is a shared folder under MORK_BUILD (D-25NNWIRHCCKJBMSL), under H4's conditions.
- O1 does not break the stamp.
- rob1 is the measurement host.
- O3 is not a call.
