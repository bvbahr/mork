---
phase: execute
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-17
success_criteria:
  - 'Rejection criteria written before measuring: whole-suite turnaround, runtime-sensitive scenarios, disk use'
  - An isolated local iteration mode in build.sh, never used for review candidates, CI, bundles, deploys or measured runs
  - Representative edits, cold and warm builds, whole-suite turnaround, runtime-sensitive scenarios and disk use compared against the canonical build; adopt or reject by the criteria written first
---

# task/incremental-trial

## Purpose
The owner chose to trial incremental release builds for local iteration now (drive-calls/2026-12-17-suite-cost): one warm Rust rebuild after a one-line edit took 15.7 s, 1.7 s incremental, unmeasured for the C build, the suite's features and runtime speed.

## Scope
In:
- A local iteration mode, chosen by name on the command line of build.sh and of the suite (`mise run test`), never
  inherited from the environment: release flags with cargo's incremental compilation on, through a named cargo
  profile that inherits `release`, so the switch lives in one place and is visible in Cargo.toml.
- Its isolation (below), and the refusals that keep it out of every run whose binaries are evidence.
- The trial: the measurements in the plan below, judged against the rejection criteria below, written before any
  measuring; then adopt (keep the mode, a decision record, an AGENTS.md line on when to use it) or reject (remove the
  mode, a decision record saying why).

Out:
- Review candidates, CI, bundles, deploys, measured runs (the suite's on the measuring host, the scenarios on the
  reference machine): all keep the canonical release build. A unit's full suite on its review candidate (test
  cadence, AGENTS.md) is a canonical run.
- The Windows variant (`MORK_WINE=1`) and `--bundle`: the mode builds linux and asan only.
- The dev profile and nextest: already incremental, unchanged.
- Making the C build incremental. build.sh recompiles every first-party C source on every build; if the trial shows
  that share decides the turnaround, it becomes a backlog item, not this task.
- Faster linkers, compiler caches, codegen backends (L-FBDGKHULZJHTMU7T).

## Context & constraints
What is true today:
- build.sh is the one release cargo caller and sets the release environment in one place (D-RUITRHNFD63Y27BG); it
  builds `mork-capi` with `heap-counts` and `mork-server` into `$cargo_dir/release`, shared by the linux and asan
  variants, then compiles and links the C clients and tests into `$(variant_dir <variant>)` (`$MORK_OUT/<variant>`),
  clearing that folder's files first and writing the identities last (D-APOFYGVUKEGASUON, D-PWALBU6IOERJVPIA).
- The harness finds the server at `cargo/release/mork-server` (tools/harness/src/layout.rs#server_binary) and the
  clients in the variant folders, so the suite's release-binary steps read whatever the last canonical build left.
- The suite's Rust tests (nextest, `cargo test --doc`) build in the dev profile and run in-process: the mode does not
  touch them, nor the pinned targets of `.config/test-targets.txt`. The steps that run release binaries are client
  linux, ui linux, window without assets, window ui, window play, client asan and ui asan; unit linux and unit asan
  link no Rust.
- Every build's output sits under the checkout's own `MORK_OUT` in `MORK_BUILD`, which prune-builds removes whole
  once the checkout is gone (D-KMHXC6H3SEWTS7QP). The third-party store is shared and keyed, untouched by the mode.
- The sheet's 15.7 s against 1.7 s was one warm cargo rebuild, without `heap-counts`, the build environment, the C
  compile or the link (review.md, item 3).

Must stay true:
- Isolation: the mode writes only to folders of its own: the profile's own cargo folder (`$cargo_dir/<profile>`) and
  variant folders of its own beside `linux` and `asan`, never `$cargo_dir/release` or the canonical variant folders;
  its identity files sit in its folders and its build id names the mode (D-SD7M4DRPYS7VCG7N), so a log, stamp or
  profile from it cannot be read as a canonical build's. A canonical build after it rebuilds nothing on its account.
- Refusals: build.sh with `--bundle`, a measured suite (`--measured`), CI (`MORK_CI=1`), deploy, bundle and
  suite-measure all refuse the mode, each saying why; the suite under the mode says on its last line that its run is
  no candidate evidence.
- build.sh stays the one release-flags cargo caller; the mode is a second profile through it, not a second caller.
- All output under the checkout's `MORK_OUT`, so prune-builds reclaims it with no change to its rules.

Resources: the build host, unmeasured, for everything (its load is the drive's; runs alternate the two modes so drift
falls on both). The measuring host and the reference machine are not used: the mode is never measured, and its
runtime question is whether its binaries break a test on the host where it is used, whose load is the harsher case
(L-QVANECC5AZS4TZCJ). Scratch files are named after U-S7QYFRRQC3QERO5A.

## Rejection criteria
Written 2026-12-17, before any measuring. Bounds come from the project's budgets and the mode's purpose, not from
any measurement. The materiality bar is 15 %: D-4DCUEZRCVRYPM5K4 sets the suite's budget at 1.15 × its slowest
counted run so that growth past 15 % shows, the smallest change in suite time the project's rules treat as material;
a saving below it does not pay for a second build mode, and a cost above it is a regression. Times are medians over
the repeats in the plan, edit to exit, wall clock.

The mode is rejected if any of these holds:
1. Turnaround: for none of the Rust edits (E1 to E4) is either the whole-suite turnaround or the targeted loop's at
   least 15 % shorter in the mode than canonical. (With test cadence adopted the same day, the full suite runs once
   per candidate, canonically, so the targeted loop is where most of the mode's use falls; either one may carry it.)
2. Regression: for any edit (E1 to E6), the mode's whole-suite or targeted-loop turnaround is more than 15 % longer
   than canonical's.
3. Cold build: the mode's cold build (its own folders empty) takes more than 1.15 × the canonical cold build. A fresh
   worktree that uses the mode pays both, as its candidate still needs the canonical one.
4. Runtime, correctness: any release-binary step (client linux, ui linux, window without assets, window ui, window
   play, client asan, ui asan) fails in the mode more often than canonical over the same repeats, unless the failure
   is traced to a cause the mode does not touch. One unexplained mode-only failure rejects.
5. Runtime, speed: any release-binary step's median time in the mode is more than 1.15 × canonical's: a slower binary
   narrows the hang guards' margins and spends the build's saving in the run.
6. Disk, size: the mode's folders (its cargo profile folder and its variant folders) take more than the canonical
   release share of the same checkout (`$cargo_dir/release` plus the linux and asan variant folders): the mode may at
   most double the release footprint it shadows.
7. Disk, growth: across ten successive warm edit builds the mode's folders grow by more than 15 % over their size
   after the first: incremental caches that only grow need pruning the project does not have.
8. Disk, headroom: the mode's size per checkout, times the checkouts that build at once (the drive's parallel slots,
   the lead's main checkout and the demo worktree), exceeds 10 % of the filesystem MORK_BUILD is on. No budget for
   that filesystem is recorded; this bound is the plan's proposal and the owner's to confirm.
9. Disk, reclaim: prune-builds does not remove the mode's folders with their checkout's, or lists any of them as
   unknown.

Not rejection criteria but defects to fix before the numbers count: a broken refusal or isolation rule (Context,
Must stay true), checked first, each by a command that must fail or a listing of the canonical folders before and
after a mode build and suite that must be equal.

## Measurement plan
All on the build host, unmeasured, in one worktree of the trial's branch, the two modes alternating (canonical, mode,
canonical, mode) so the host's load drift falls on both; each run's load average at start and end is logged beside
its time. Logs under a scratch folder named after U-S7QYFRRQC3QERO5A.

Representative edits, each one line, applied the same in both modes, and named by file and line in Evidence before
the first measured build so none is chosen after seeing numbers:
- E1 Rust core, leaf: a function body in core/src/world/light.rs (no signature, no generic).
- E2 Rust core, wide: a `pub const` or `#[inline]` function that most of mork-core reads, so many codegen units go
  stale.
- E3 C API: a function body in capi/src/walking.rs (no header change).
- E4 server: a function body in server/src on the tick path.
- E5 C client: a function body in client/src/walk.c.
- E6 content: one value in content/sets/test.content.ts.

Runs:
- Isolation and refusals first (Must stay true); nothing below counts until they hold.
- Cold builds: in a fresh worktree, `build.sh linux` then `build.sh asan`, canonical and mode, twice each (a second
  fresh worktree for the repeat), with `cargo --timings` kept for the cargo share.
- Warm no-op: each mode's build with no edit, three times: the floor every turnaround pays.
- Targeted loop: edit, then the mode's `build.sh linux` and one release-binary run (`harness run client-test linux`),
  five pairs for each of E1 to E6; build and run timed apart, cargo's share from its own timing.
- Whole-suite turnaround: edit, then `timeout 10m mise run test` (canonical) or its mode, to exit: three pairs each
  for E1, E2 and E4, two each for E3, E5 and E6; test.sh's prepare and step lines kept, so the build share and each
  step's time read apart.
- Runtime-sensitive steps: on a warm build of the branch head, no edit, each of client linux, ui linux, window
  without assets, window ui, window play, client asan and ui asan run alone ten times per mode, alternating; pass or
  fail and time per run.
- Disk: `du` of the mode's folders and of the canonical release share after each cold build, after the first warm
  build and after the tenth (the targeted loop's builds); `df` of MORK_BUILD's filesystem at start and end; then
  remove a scratch worktree that used the mode and check `mise run prune-builds` lists its folder as dead, not
  unknown, and `--remove` takes it whole.

Judged against the criteria above as written; a criterion that turns out unmeasurable as planned is reported as
such, not rewritten after the fact.

## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
An independent review of the rejection criteria and the measurement plan (the review model, read-only), then the
mode's design in build.sh, test.sh, the harness's layout and the refusals, coded by the coder model; then the
isolation checks, then the measurements.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: adopt or reject the local iteration mode, by the rejection criteria as written
- [ ] perf: the unit is itself a build-time measurement; done, not done and gaps stated at finalize

## Log
- 2026-12-17 initialized
- 2026-12-17 phase initialize → execute
- 2026-12-17 scope, constraints, rejection criteria and measurement plan written before any measuring
