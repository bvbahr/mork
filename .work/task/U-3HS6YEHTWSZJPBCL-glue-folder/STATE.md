---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - 'two worktrees'' mise run test at once no longer share the measurement glue''s run folder: each run of scripts/measure-test.sh works in a folder of its own under the build, removed after'
  - a test or a scripted check runs two glue runs at once and both pass; the glue's time on the suite is no worse
  - mise run check and the full mise run test pass; CI green on both jobs
---

# task/glue-folder

## Purpose
Stop parallel suites on one build host failing each other's measurement glue (B-3IAUGL2CP436LRAN).

## Scope
In: scripts/measure-test.sh: a work folder of each run's own (mktemp -d under the run folder, removed by a trap
however the run ends), and its stand-in harness held to the checkout's cargo tree.
Out: a suite lock (a folder of its own is enough); the fixtures' fetch race (B-Y3PR7WZVAVYG7LW5); the other
steps of the suite; removing the stray target/ folders the old glue left in other checkouts (the lead's, below).

## Context & constraints
- MORK_OUT is keyed by the checkout's path (mise.toml), so two different checkouts never shared one glue folder:
  the folder is shared by two runs of the glue on one build, which is two suites of one checkout at once (the
  lead's and a coder's, or a measured and a plain run), and the race below proves on one build.
- task/ci-margin (unmerged) edits measure-test.sh, env.sh and test.sh too: the change stays to the top of
  measure-test.sh and one stand-in line, so the merge is easy.
- A check inside the suite must cost about nothing (CI's non-drawn steps are near their 105 s budget): no second
  glue run is added to the suite; the race is a scripted check kept in the evidence.

### Origin
Promoted from backlog: B-3IAUGL2CP436LRAN Two worktrees' suites share the measurement glue's run folder

### Why
Two worktrees' `mise run test` at once share $MORK_BUILD/<hash>/run/measure-test, and each fake deploy tramples the other's, so the measurement glue fails for both (budget_run_measures: 'client-test' is not one of bundle-run.sh's runs). Give scripts/measure-test.sh a work folder of its own run (mktemp under the build), or hold a suite lock over it.

### Notes
From task/content-fetch. A sibling of B-Y3PR7WZVAVYG7LW5 (the fixtures' fetch racing between worktrees). Matters more on deb15, where three coders' suites overlap.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Ready for review and CI on both jobs (the lead's, after push); then merge, and the stray target/ folders go.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Two shared places, found and fixed (scripts/measure-test.sh):
  1. the work folder, `$run_dir/measure-test`, which each run cleared (`rm -rf`) and filled: now
     `mktemp -d "$run_dir/measure-test.XXXXXX"`, removed by an EXIT trap (INT and TERM exit through it, as
     bundle.sh's do). Everything else the glue writes is under it: the stand-ins' MORK_OUT (bundle-out,
     play-out, trial-bundle/out, deploy/out with its bundles and fetched logs), MORK_RUN_DIR, the stamps and
     machine folders, the lock, the stand-in ssh's target home with its runs/ and lock.
  2. the stand-in deploy's harness, `cargo run` under bundle-run.sh, which unsets CARGO_TARGET_DIR: it built a
     second harness in the checkout's own `target/` (102 MB in the main checkout and in each of six worktrees on
     deb15), outside the build, and cargo cached rustc's answer there: a run whose cwd the other run's `rm -rf`
     removed cached "Current directory is invalid" in target/.rustc_info.json, which then failed every later
     glue run of that checkout, alone too, until the folder went. Now the stand-in names the checkout's cargo
     tree (CARGO_TARGET_DIR=$cargo_dir), where the suite's harness is built already and cargo locks it.
  Safe as they are: cargo's tree (its own lock; the harness binary's mtime unchanged by a glue run, so no
  rebuild ping-pong), the checkout's scripts and harness (read only), the host's load (sampled, not written).
- Before (main's glue, 8a8d4221), two copies at once on one build, 3 tries: both failed (26 and 32 failure lines;
  "a frame run whose power changed ... exited 1, not 3"), one failed (`cp: cannot create regular file
  .../run/measure-test/bundle-out/linux/world-test.identity: File exists`), both failed again (24 and 32).
- After, the same two copies at once, 5 tries: both exit 0 each time, no failure line; the run folder empty
  after, no target/ made. TERM mid-run: exit 143, its folder gone.
- Time, main's glue and this one alternated, 5 rounds after a warm-up, on a host at load 12 to 19: main
  4.78 4.41 4.37 4.76 4.67 s (median 4.67), this 4.70 4.01 5.07 4.75 4.61 s (median 4.70): no worse.
- `mise run check` passes (the commit hook of ce0039c3, 22 s of 60 on a quiet host; two earlier tries ran over
  its budget at load 19, every analysis clean).
- `mise run test` at ce0039c3 (unmeasured; other coders' suites on the host): the first two runs, at load 21,
  failed only world timing tests in rust tests (1: a_tick_full_of_edits_to_fresh_chunks_holds_the_budget,
  eight_walking_players_hold_the_tick_budget_and_the_steady_rate, a_join_among_seven_idle_players_misses_no_tick;
  2: those two SIGABRTs and eight_players_opening_their_view_distances_at_once_keep_the_tick_rate), each three
  passing rerun alone; the glue passed in both (7 s, 9 s). The third, at load 6 to 14, passed every step: rust
  tests 702 passed, glue 4 s, the suite 141 s, time not judged (not a measured run).
- CI on both jobs: the lead's, after push.
- Merged to main as 92b90761; the conflict with ci-margin's MORK_HARNESS choice resolved by giving its cargo fallback the build's target folder; the glue passed and check took 30 s on the merge. CI 48521555695 green on the branch (96 of 105 s).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning (L-OWVC7D42TOTTMAQK): cargo caches a failed rustc probe in the target folder's .rustc_info.json: a cargo started in a
  folder another process removed leaves "Current directory is invalid" there, and every later cargo of that
  target folder fails silently under --quiet until the folder goes
- [x] backlog (B-HLJIO4XNRWQVLJJX, needs owner): the old glue left a stray `target/` (about 102 MB) in every checkout that ran it, outside
  MORK_BUILD, which prune-builds cannot see; remove them once this merges (`rm -rf <checkout>/target` in the main
  checkout and each worktree), and old build folders keep an orphan `run/measure-test/` (small, harmless)
- [x] process (in L-OWVC7D42TOTTMAQK and measure-test.sh's comment): a script that runs a stand-in under bundle-run.sh inherits its `unset CARGO_TARGET_DIR`; any
  `cargo run` stand-in names its target folder
- [x] perf (no game surface): the glue's time on the suite unchanged (median 4.70 s against 4.67 s alternated); a checkout's first
  glue run no longer builds a second harness (about 5 s and 102 MB once per checkout); no gap left

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 the glue works in a folder of its own run; its stand-in harness builds in the checkout's cargo tree
- 2026-12-10 phase execute → finalize
