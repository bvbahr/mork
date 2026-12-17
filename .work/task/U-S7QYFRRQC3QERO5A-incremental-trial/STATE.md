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
- The mode cannot shorten the suite's judged time, which stands at 150 to 152 s of its 151 s on the measuring host:
  that budget counts the suite's steps, not its builds (D-SC4FSQVV67QKFLLA), and every measured run stays canonical.
  Its only payoff is the build share of an agent's edit-to-result time on the build host. Nor does it touch the merge
  gate: integrate's local gate and integrate-test build and run canonically.
- The suite's evidence is not kept per binary folder: test.sh writes its stamps, JUnit and logs to the run folder
  (`$run_dir`, default `$MORK_OUT/run`), and a stamp's identity is the checkout's or the identity files it is given
  (tools/harness/src/stamp.rs#begin), naming no build mode.

Must stay true:
- Isolation of binaries: the mode writes only to folders of its own: the profile's own cargo folder
  (`$cargo_dir/<profile>`) and variant folders of its own beside `linux` and `asan`, never `$cargo_dir/release` or
  the canonical variant folders; its identity files sit in its folders and its build id names the mode
  (D-SD7M4DRPYS7VCG7N). A canonical build after it finds every canonical crate fresh.
- Isolation of evidence: a suite or run in the mode writes to a run folder of its own, never `$MORK_OUT/run`, and its
  stamp names the mode, so a log, stamp, JUnit or profile from it cannot be read as a canonical run's. A run in the
  mode resolves the mode's binaries alone: with the canonical binaries absent it still runs, and fails when its own
  are absent.
- Refusals: build.sh with `--bundle`, a measured suite (`--measured`), deploy, bundle and suite-measure refuse the
  mode, and so does every step on CI, judged by the variables GitHub Actions sets in every step (`CI`,
  `GITHUB_ACTIONS`), not by `MORK_CI`, which only the suite's step sets; each says why. The suite under the mode says
  on its last line that its run is no candidate evidence.
- Suite time: the mode's own guards and tests add nothing to the suite's measured steps or to integrate-test; a
  permanent test it needs comes with an equal cut elsewhere (D-4DCUEZRCVRYPM5K4: a change that would break the
  budget makes tests cheaper or moves them).
- build.sh stays the one release-flags cargo caller; the mode is a second profile through it, not a second caller.
- All output under the checkout's `MORK_OUT`, so prune-builds reclaims it with no change to its rules.

Resources: the build host, unmeasured, for everything (its load is the drive's; the two arms run in lockstep, order
counterbalanced, so drift falls on both). The measuring host and the reference machine are not used: the mode is never measured, and its
runtime question is whether its binaries break a test on the host where it is used, whose load is the harsher case
(L-QVANECC5AZS4TZCJ). Scratch files are named after U-S7QYFRRQC3QERO5A.

## Rejection criteria
Written 2026-12-17, before any measuring; revised the same day after astra's review of c11e932c, still before any
measuring. The project has no budget for build time, a single step's slowdown or build disk: the suite's 1.15 ×
(D-4DCUEZRCVRYPM5K4) is the suite's aggregate headroom and excludes builds. So the tolerances below are proposed
for this trial alone and go to the owner for approval before anything is measured: P (the payoff threshold, the
least the mode's cycle must save, proposed 15 %), G (the regression limit, the most any edit kind's targeted loop may
lose, proposed 15 %), S (a release-binary step's slowdown, proposed 1.15 ×), W (retained disk growth, proposed
5 %) and R (the free-space reserve, proposed 25 % of MORK_BUILD's filesystem). Times are wall clock, medians over
the cycle's repeats.

The payoff is judged over the cycle (Measurement plan): a fresh worktree, its cold build, a fixed sequence of eight
successive edits each followed by the targeted loop, and the canonical candidate's full suite. The mode's arm pays its
own cold build and then the canonical cold build its candidate needs; the canonical arm pays one cold build. One
edit that wins cannot carry it: only the whole cycle's net counts.

The mode is rejected if any of these holds:
1. Payoff: the mode's cycle is not at least P shorter than the canonical cycle, or the break-even edit count (the
   edits after which the mode arm's running total, its extra canonical cold build included, falls below the
   canonical arm's) is more than eight, the cycle's length.
2. Regression: for any edit kind (E1 to E6), the mode's targeted loop is more than G longer than canonical's.
3. Runtime, correctness: any release-binary step (client linux, ui linux, window without assets, window ui, window
   play, client asan, ui asan) fails in the mode more often than canonical over the same repeats, unless the failure
   is traced to a cause the mode does not touch. One unexplained mode-only failure rejects.
4. Runtime, speed: any release-binary step's median time in the mode is more than S × canonical's: a slower binary
   narrows the hang guards' margins and spends the build's saving in the run.
5. Disk, retained growth: in the disk series (Measurement plan), after the warm-up of its first ten builds, the mode's
   cargo folder, its linux variant folder or its asan variant folder is, after any of builds 11 to 30, more than W
   above its own size after build 10: growth that warm-up does not explain needs a pruning the project does not
   have.
6. Disk, headroom: before the series, record a baseline: the space `df` reports free on MORK_BUILD's filesystem with
   the trial's own folders absent, and, for each checkout that builds at once (the drive's parallel slots, the lead's
   main checkout and the demo worktree), whether its canonical outputs exist and their size. The projected
   occupancy is the canonical outputs those checkouts lack (sized from the trial's canonical arm) plus the mode's own
   folders (its cargo folder and its two variant folders, at the largest size each reaches in the series) for each of
   them. The criterion fails when that projection would leave less than R free against the baseline.
7. Disk, reclaim: prune-builds does not remove the mode's folders with their checkout's, or lists any of them as
   unknown.
8. Suite cost: adopting it adds time to the suite's measured steps or to integrate-test with no equal cut, as the
   suite has no headroom left.

Inconclusive: no criterion holds but the arms' cycle times overlap across the repeats (the slowest mode cycle is
slower than the fastest canonical one). The mode is then not adopted, and the result is reported as inconclusive
with its numbers, for the owner to extend or close the trial.

Not rejection criteria but defects to fix before the numbers count: a broken refusal or isolation rule (Context,
Must stay true), proved first as stage 0 below.

## Measurement plan
All on the build host, unmeasured. Logs under a scratch folder named after U-S7QYFRRQC3QERO5A.

Controls:
- Two arms, each in its own fresh worktree of the trial's branch head, so each has its own `MORK_OUT` and with it its
  own dev-profile outputs, content and run folder: neither arm reuses the other's Rust test build. Each repeat starts
  from new worktrees.
- Lockstep: both arms take each step of the cycle in turn, and which arm goes first alternates step by step and is
  swapped between repeats, so load drift falls on both.
- Successive real edits: every edit writes text neither worktree held before (never a revert), the same text in both
  arms. Each build's cargo output is kept and checked against the edit's expected rebuild set, and a build that
  compiled less (the edit not taken up) or more (a dependency, the harness, a crate outside the set) is void and is
  taken again. The expected set has two parts. Identity-driven: every edit, E5 and E6 included, changes the
  checkout's identity, whose name build.sh exports as MORK_BUILD_ID (tools/harness/src/identity.rs#identity), which
  core/build.rs reruns on; so every release or mode build after an edit compiles mork-core's build script output,
  mork-core, and the crates above it that build.sh builds, mork-capi and mork-server. Edit-driven: the edited crate
  and its dependents within that build (E1 to E4 fall inside the identity-driven set). The dev-profile builds (the
  harness, the Rust tests) are not stamped, so there only the edit-driven set is expected.
- Load: each timed run carries a stamp of its own (`harness stamp begin` and `stamp-end`), which records other
  processes' share of the CPU over the run itself (D-4DCUEZRCVRYPM5K4), not a load average.

Representative edits, each one line, applied the same in both arms, and named by file and line in Evidence before
the first measured build so none is chosen after seeing numbers:
- E1 Rust core, leaf: a function body in core/src/world/light.rs (no signature, no generic).
- E2 Rust core, wide: a `pub const` or `#[inline]` function that most of mork-core reads, so many codegen units go
  stale.
- E3 C API: a function body in capi/src/walking.rs (no header change).
- E4 server: a function body in server/src on the tick path.
- E5 C client: a function body in client/src/walk.c.
- E6 content: one value in content/sets/test.content.ts.

The cycle, per arm, timed step by step:
1. Cold start: `scripts/content.sh`, assets_unpack, then the arm's `build.sh linux` (cargo's `--timings` kept).
2. Eight successive edits in this order: E1, E4, E2, E1, E3, E5, E1, E6, each followed by the targeted loop: for E6
   `scripts/content.sh` first, as the run reads compiled content; then the arm's `build.sh linux` and one
   `harness run client-test linux`. The order weights core and server edits, where the mode can act; it is the
   plan's assumption of a unit's mix, stated before measuring.
3. The candidate: the canonical `timeout 10m mise run test`. In the mode's arm its canonical folders are cold, so it
   pays the canonical cold build too.
Break-even is read from the step times: the mode arm's extra cold build against its per-edit savings, in the
cycle's order.

Stages, each with its stopping rule:
- Stage 0, isolation and refusals, before any timing. In one worktree: seed every canonical output: `build.sh asan`
  and a canonical suite first, then the bundle build last (`build.sh linux --bundle`), as every build clears the
  world-test identity when it starts (build.sh's `rm -f` of the identities), so the asan build and the suite's would
  delete it; check the world-test identity exists, then hash every file under
  `$cargo_dir/release`'s top level, the canonical variant folders, their identities, the world-test identity
  included, and `$MORK_OUT/run`; then a mode build of both variants and a mode suite; the hashes must be equal and the
  world-test identity still there. Only then a canonical `build.sh linux`, which must compile no crate (it clears the
  world-test identity as every build does, so it comes after the hashes). Then, with the canonical binaries moved aside, a mode suite must
  pass, and with the mode's moved aside, a mode run must fail naming its missing binary. Each refusal (Must stay
  true) is a command that must fail: `--bundle`, `--measured`, deploy, bundle and suite-measure under the mode, and
  the mode with `CI=true` and with `GITHUB_ACTIONS=true` set. Any failure here is a defect, fixed before stage 1.
- Stage 1: one cycle per arm in lockstep, a mode suite after the mode arm's cycle (every step must pass), and the
  seven release-binary steps run alone three times per arm, alternating. If criterion 1 already fails by a wide
  margin (the mode's cycle no shorter at all) or criterion 3 holds, the trial stops here with a rejection: the
  disk series and the prune check are still taken, so every criterion is covered.
- Stage 2: two more cycles per arm, the order swapped, for three in all; the release-binary steps to ten runs per
  arm.
- Disk series, apart from the timed cycles (their fresh worktrees never grow far): one continuing worktree in the
  mode, 30 successive builds of both variants (`build.sh linux` then `build.sh asan` in the mode), each after a new
  edit taken in turn from E1 to E6 so every kind recurs five times. After each build, `du` of the mode's cargo
  folder, its linux variant folder and its asan variant folder, each apart; `df` of MORK_BUILD's filesystem at the
  start and when the series ends. Then the worktree is removed, and `mise run prune-builds` must list its folder as
  dead, not unknown, and `--remove` take it whole.
- Whole-suite turnaround, recorded, not judged: success criterion 3 names it, but it is no adoption payoff, as a
  candidate's suite is canonical by rule. In the two arms' worktrees after a cycle, three pairs for each of E1, E4
  and E5: the edit, then `timeout 10m mise run test`, canonical in one arm and in the mode in the other, which arm
  goes first alternating pair by pair; edit to exit, with test.sh's prepare and step lines kept so the build share
  reads apart. Its medians go in Evidence beside the payoff.

Judged against the criteria above as written; a criterion that turns out unmeasurable as planned is reported as
such, not rewritten after the fact.

## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Held for the owner: the tolerances P, G, S, W and R, the payoff's definition and the cold start's judgement go on a
sheet before anything is measured, as the project has no budget they come from. Then the mode's design in build.sh,
test.sh, the harness's layout and stamp, and the refusals, coded by the coder model; then stage 0.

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
- 2026-12-17 astra's review of c11e932c (4 high, 4 medium) answered: payoff over a fixed edit cycle with the
  candidate's canonical build, independent arms in lockstep, evidence isolation, tolerances proposed to the owner,
  content in E6's loop, hashed isolation and CI-wide refusal, staged stopping, a disk series and a free-space reserve
- 2026-12-17 re-scoped round after the verification (drive-calls/incremental-trial/review.md): the identity-driven
  rebuild set, the bundle seeded last in stage 0, a separate 30-build disk series with per-folder footprints and
  additional occupancy against free space, the whole-suite pairs restored as a recorded figure, T split into P and G
