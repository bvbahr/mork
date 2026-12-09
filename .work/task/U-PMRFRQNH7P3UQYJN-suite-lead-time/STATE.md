---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - DESIGN.md holds the friction's evidence from this repo's history (git log, records, CI runs), its root cause, 2-4 options with their cost and what each removes, and one recommendation
  - a Fable review of DESIGN.md's findings and recommendation is answered in it
  - the owner's call is on a dert sheet and recorded; follow-up work is backlog items or units
  - 'O1 is in, as DESIGN.md has it: the tools build in the dev profile, build.sh is the only release cargo caller, and world-test is built only for a deploy''s bundle; CI''s job and step timings show its saving against main''s'
  - 'O2 is in, as DESIGN.md has it: pinned third-party outputs come from an immutable store under MORK_BUILD, keyed by stamps that name the compiler, cached on CI; CI''s timings show its saving against O1''s'
---

# task/suite-lead-time

## Purpose
Stack retrospective, friction 4: a whole suite run builds content, unpacks assets and compiles the Rust tests before the first test, about 2.5 minutes. Measure where the lead time goes, locally and on CI, and find what can be cached, skipped or overlapped without weakening what the suite proves.

## Scope
In: an investigation of the suite's preparation (scripts/test.sh, build.sh, vendor.sh, ui-analyze.sh, content.sh, fixtures.sh, mise-tasks/assets) and of ci.yml's linux job; DESIGN.md's breakdown, root causes, options and recommendation; the measurement for a quiet rob1; O1 and then O2, as separate commits on this branch (the owner's call).
Out: O3 (only if CI shows idle cores after O2); the suite's budget and what it counts (D-SC4FSQVV67QKFLLA, D-4DCUEZRCVRYPM5K4); the windows job's cache (B-WXOJH5O4LP5HKW5M).

## Context & constraints
- The investigation was read-only, from existing data. The implementation is verified on CI only (ci.yml dispatched on the branch, watched at 120 s); nothing is built locally but targeted checks under `flock -s` on rob1's lock.
- Must stay true: the suite builds and runs everything it proves; CI compiles mork's own code from clean on every run; the budget counts tests, not builds (D-SC4FSQVV67QKFLLA); third-party sources compile once and are cached (D-4DCUEZRCVRYPM5K4).

## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
O1 and O2 are in, reviewed and measured on CI (Evidence); the branch awaits the lead's review and merge. Open after the merge: the rob1 measurement in DESIGN.md, and O3's idle-core sample.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The breakdown comes from the `--- <step>: N s` lines of 40 green CI linux logs (2026-12-07/08) and from rob1's suite logs. The aggregate is in the scratchpad file U-PMRFRQNH7P3UQYJN-ci-prepare.txt. The step times of CI runs 48184530705, 48185317826, 48186034952 and 48186670688 are in U-PMRFRQNH7P3UQYJN-run-*.json. CI's preparation has a median of about 280 s against 65 s of Rust tests; rob1's is about 120-190 s warm and about 525 s in a new worktree.
- R1 (two release cargo environments): in CI run `ci2-full`, the Pinned assets step spent 38 s compiling the binary the suite's unpack had built 8 minutes earlier. The unpack step has taken 7-12 s since 0c78bd7 gave mork-assets a dependency on mork-core; before, it took 1-2 s. core/build.rs reruns on MORK_BUILD_ID, which only build.sh sets. On every run, build linux recompiles all 65 crates of the release tree, while the windows cross build recompiles 3.
- R2: only bundle.sh and world.sh read world-test, and it costs the suite 12-17 s on CI and 14-28 s on rob1.
- Before (main's green runs at 717ba89, 48195987680, and its branch twin 48196147214, `gh run view --json jobs` and the job logs, in the scratchpad's U-PMRFRQNH7P3UQYJN-base-*): linux job 571 s and 591 s; Test 418 and 434; Pinned assets 29 and 30; windows job 181 and 140. The suite's preparation, from its `---` lines: content 0, unpack 9 and 10, fixtures 0, build rust tests 42 and 43, build linux 114 and 119, build asan 40 and 43, build ui analyzer 85 and 90; 290 s and 305 s in all, against 70 and 67 s of rust tests.
- After O1 (19ed35e, run 48201301094, green; U-PMRFRQNH7P3UQYJN-o1-*): linux job 577 s, Test 448, Pinned assets 0 s (was 29-30), windows job 173. Preparation: unpack 3 s (was 9-10), build rust tests 50, build linux 114, build asan 47, build ui analyzer 100; 314 s in all. The cargo part of build linux no longer compiles world-test (13.5 s at 717ba89: the second `Finished release` is gone) and is 51 s against 49 + 13.5. The release tree is still compiled whole (61 crates), as DESIGN.md expects until rust-cache saves a new key. The steps O1 removes add up to about 50 s (unpack 6-7, Pinned assets 29-30, world-test 13.5); this run's asan, analyzer and rust-test builds came out 7-15 s slower than the base runs, which O1 does not touch, so the job's total does not show the saving. That is the runner's swing, and one run does not separate it.
- After O2, cold (48dab2b, run 48204377288, and a323745 after the review, run 48209171360; both green, U-PMRFRQNH7P3UQYJN-o2a-*, -o2b-*): the store's key missed and the store was saved (30 MB). linux job 671 s and 631 s, Test 530 and 493; preparation 386 s and 352 s. These runners were slow throughout: build rust tests took 59 and 54 s against 42-43 before. A cold store costs what main pays on every run.
- After O1 and O2, warm (a323745, run 48211721688, green; U-PMRFRQNH7P3UQYJN-o2c-*): the store came back from its key in 2 s. linux job 458 s against 571 and 591 before; Test 316 against 418 and 434; Pinned assets 1; windows job 169. Preparation: unpack 2, build rust tests 64, build linux 105, build asan 5 (was 40-43), build ui analyzer 0 (was 85-90); 176 s in all, against 290 and 305 before. Rust tests 73 s. So the suite's lead time on CI fell by about 115-130 s of preparation, and the linux job by about 115-135 s.
- What is left in build linux (105 s): cargo, 58 s, still compiles the whole release tree (61 crates). DESIGN.md expects that to drop by 20-30 s once rust-cache saves a key whose state build.sh left (the next Cargo.lock, toolchain or prefix-key change). The rest, about 47 s after cargo, is first-party C and the links. The linux vendor objects, now from the store, turn out to have been a small part of build linux on CI, so DESIGN.md's 50-78 s "C/C++" estimate for build linux was mostly something else. A likely cause is zig's per-target runtime (libc stubs, libunwind, compiler-rt), rebuilt in zig's global cache on every runner; this is not measured, and it is a backlog item below.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog: fixtures.sh#fetch races between worktrees (a fixed .partial name, rm -rf, mv onto an existing folder); use mktemp -d beside the target and mv -T
- [x] backlog: the windows job builds the same vendor objects cold on every run; it could restore the third-party store as the linux job does, with B-WXOJH5O4LP5HKW5M (its rust-cache)
- [x] backlog: about 45 s of CI's build linux is spent after cargo, on first-party C and links, with the vendor objects cached; find whether zig's global cache (its per-target libc, libunwind and compiler-rt) is rebuilt on every runner and, if so, cache it (perf; suite-lead-time's after-O2 Evidence)
- [x] backlog: nothing prunes MORK_BUILD (35 folders, 68 GB on rob1): remove store keys no pin names, `<key>.XXXXXX` folders a killed build left in the store, folders of checkouts that are gone, and in the rest the `deps`, `<variant>/vendor` and `luau-analyze` folders O2 orphaned
- [x] decision: tools build in the dev profile; shipped binaries come from build.sh, the one release caller (with O1; refines D-SD7M4DRPYS7VCG7N and D-25NNWIRHCCKJBMSL)
- [x] decision: the release world-test is built only for a deploy's bundle (`build.sh linux --bundle`), not by the suite; a release-only compile failure of `world` shows at the next deploy (owner, sheet 2026-12-09-suite-lead-time)
- [x] perf: the unit is performance work on the build, not on the game: O1 removes the duplicate release compiles and world-test from the suite's preparation, O2 the third-party compiles. Not done: O3 (the overlap), which waits for a CI sample of idle cores after O2; the windows job's store (backlog above); the rob1 measurement (DESIGN.md), which also decides whether the fixtures join the store.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 designer: DESIGN.md filled in from CI logs, rob1 suite logs and the scripts: root causes R1-R4, options O1-O3 and the rejected options, the recommendation, and the measurement for a quiet rob1
- 2026-12-09 Fable review of 9c7035d answered in DESIGN.md's Review section: O1 builds the tools in dev and world-test only on request; O2 gets a content-keyed immutable store; R1's mechanism comes from the logs; the measurement plan times the prepare commands directly
- 2026-12-09 owner (sheet 2026-12-09-suite-lead-time): when=o1-now-o2-next; world-test=deploy-only (the release world-test leaves the suite's build; a deploy builds it, and a stale copy fails loudly)
- 2026-12-09 re-scoped by the owner's call: O1 and O2 are implemented here, each its own commit; two criteria added for them
- 2026-12-09 coder: O1. test.sh's unpack and mise-tasks/assets run mork-assets in dev; build.sh builds world-test only under `--bundle`, which deploy.sh passes; the glibc floor covers world-test when it is built
- 2026-12-09 CI on O1 (48201301094): green; the unpack, Pinned assets and world-test savings show at step level (Evidence)
- 2026-12-09 coder: O2. deps.sh, vendor.sh and ui-analyze.sh keep their outputs in env.sh's third-party store under MORK_BUILD, each folder keyed by what it is made from, made whole beside its place and renamed in; deps_dir gives way to dep_dir; ci.yml caches the store
- 2026-12-09 Fable review of 19ed35e..48dab2b: no High. Accepted: M1 (each store key names the script that lays its folder out, so a changed layout is a new folder on rob1 too), M2 (INT and TERM end the builds through the EXIT trap, which dash skips on a signal), L1-L9 (the comments, cmake told the compiler its key names, the analyzer's stamp, dep_pin fails on an unknown name, world.sh names `--bundle` when it finds no world-test, deps keep no .git); L10 joined the pruning item
- 2026-12-09 CI on O2: cold runs 48204377288 and 48209171360 green (each saved a store), warm run 48211721688 green: the linux job at 458 s against main's 571-591, preparation at 176 s against 290-305 (Evidence)
- 2026-12-09 phase execute → finalize
