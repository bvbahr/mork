---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - scripts/env.sh holds no process supervision (server_start, server_end, server_log_address, log_fresh, player_join, window_client, window_close, window_fresh, display_in_use, display_mode, display_refresh_hz, gpu_power, process_stop are gone), and rg finds no start of mork-server, a client or Xvfb under scripts/ or mise-tasks/
  - client-test.sh, window-smoke.sh, window-play.sh, window-ui.sh, frames.sh, the scripts that sourced it to run (frame, frame-unsynced, frame-players, crowd, dig, doll-grounded, glow, sky, darkened, coarse-look, pitch, walkers, action, ui-screen), first-person.sh and play.sh are deleted, each in the merge that moved it; every moved run keeps its bundle-run.sh name and arguments and runs as a harness subcommand from a checkout and from a bundle, and play runs through the harness from mise run run
  - one supervisor type in tools/harness owns each process group it starts and ends and reaps it on drop, on a panic and on a caught HUP, INT or TERM, proven by an integration test that signals the harness mid-run and finds nothing of the run left and no verdict written; one wait for a log line with a deadline stops as soon as its process ends and says what the log held when it fails, proven by a unit test of each
  - 'client-test''s session scenarios run on test content or an overlay of it, base only where a scenario checks the base world with the reason beside it, and no moved run carries a literal guard: each guard is derived from content plus one named margin (PLAN.md Q4)'
  - every step merges with CI green (linux, windows, windows-run); after the last, a counted suite-measure on the measuring host is within 158 s with its step lines in Evidence, and check and analysis on CI are each within 60 s, their totals before and after in Evidence
  - measure-test.sh's frame-judgement cases are harness unit tests, mapped one by one in Evidence, and a test reads a real client log through the harness's one reader of the client's report lines
  - a judged `mise run deploy <unit> scenarios` on the reference machine runs every part of it through the bundle's release harness, ui-screen included
  - the harness's cold and warm dev build and its release build are within D-SW75FPCZYXXXX77O's ceiling, measured on the measuring host (PLAN.md Q5), against a baseline taken at the slice's first step
  - no record (decision, learning or backlog), open unit's document, PILLARS.md, AGENTS.md, ci.yml line, or code or content comment cites a deleted script or function, and dp check is clean
---

# slice/harness-process

## Purpose
Harness step 2: the process layer (starting servers, players, windowed clients and Xvfb, waiting on their logs,
ending them) moves from env.sh into tools/harness's supervisor, and every script that uses it moves with it, so
process ownership, signals and log waits have one typed home instead of a trap per shell.

## Scope
In:
- env.sh's process layer and every script that uses it (PLAN.md, What moves): client-test, window-smoke,
  window-play, window-ui, frames.sh with its frame and check runs, pitch, walkers, action, first-person, ui-screen
  and play.
- The harness's supervisor, windowed-client and frames-runner modules, and its one reader of the client's report
  lines.
- The edits each move needs in its callers: bundle-run.sh's case table, test.sh's steps, scenarios.sh's parts,
  the trial driver's rung table and its test, ci.yml's Scenarios step, mise-tasks frame, shot and run (and a new
  mise-tasks/harness), measure-test.sh's cases, and code and content comments.
- B-MAD5VM4UTP2MHXDP's rest (test content, guards), B-FAVMUAPB7MRZ6YTC and B-T3TEPUFKCBJGZE7B (met by
  construction), and per the owner's calls bundle-run.sh's lists (B-4KMG5G4TFWBF2BCX) and B-HYBVQ3IN6YLZISO6.
  The three backlog items named here were folded into PLAN.md's S8 and dropped (2026-12-15 backlog cull).

Out:
- bundle-run.sh's process tree and kill_tree (step 3, not planned: B-4O4VMLQQ3L2N3C5S was dropped under the
  game-first direction).
- The runs that stay shell: scenarios, scenario-world, world and the trials.
- The glue that stays shell: scenarios.sh, world.sh, trial.sh, test.sh's step list, deploy.sh, bundle.sh,
  unit-test.sh, ui-test.sh, budget.sh's step runner and fd 9 wrappers, env.sh's paths, wine_runner,
  variant_runner and display_needed.
- The stamp as JSON (B-MJPCCDU43GLLUEGS, dropped under the game-first direction).
- Changing what a scenario tests beyond B-MAD5VM4UTP2MHXDP's content move.
- Running scenarios in parallel to cut suite time (a backlog candidate).
- A harness on Windows.

## Context & constraints
- The suite is held to 158 s on the measuring host, on performance (D-4DCUEZRCVRYPM5K4), and measured 136 s at 423e2718.
  CI holds no time budget for it. Check and analysis are held to 60 s each.
- Every step merges on its own with the suite green, and deletes the shell it replaces in the same merge.
- The harness depends on nothing in the workspace, takes external crates only from Cargo.lock with the workspace's
  features, and keeps its build ceiling (D-SW75FPCZYXXXX77O).
- The scenarios are harness subcommands, not nextest tests (task/harness-language, Review M1).
- The gate holds (D-V5L3RY3OGNJDL3DT): nothing ends a stamped run between its stamp's begin and end, and a server,
  player or window that does not start returns its failure to the verdict.
- A run a signal ends stays unjudged (D-4DCUEZRCVRYPM5K4, PLAN.md Q7).
- The harness's own tests use stand-in processes. The real binaries are proved by the suite's and CI's scenario
  steps, so server/tests/servers.txt does not grow.
- Never name a host; build output goes under MORK_BUILD (the build host's scratch).

### Origin
Promoted from backlog: B-TFJJWMMNKLCORSTS Harness step 2: the process layer and every script that uses it move into tools/harness

### Why
task/harness-language's step 1 moved the measurement law into tools/harness. Its design's step 2 is the process layer: env.sh's server_start, server_log_address, server_log_fresh, window_client and display_refresh_hz become the harness's supervisor (one type that owns a process group and kills it on drop, on a panic and on a caught signal, and one wait for a log line with a deadline), and every script that uses them moves with them: client-test, window-ui, window-smoke, ui-screen, play, frames with its frame runs, window-play, pitch, doll-close and doll-grounded. The shell's one EXIT trap per shell, four ways to start a server and six wait-for-a-line loops go with it.

### Notes
- Its own unit, after step 1 (merged). Read task/harness-language's DESIGN.md first (`dev-proc dig U-TVC5SXMRLGBEEUFG`): Approach, Migration, and the records to repoint under "Records the lead edits", Step 2.
- Absorbs B-MAD5VM4UTP2MHXDP: one helper starts a server (met by construction), plus two non-supervision requirements to carry over when moving `client-test`: (1) session-lifecycle scenarios run on `test` (or a `test` overlay, keeping `base` only where a scenario checks the base world and saying why, D-AMIDXHPWYNKEHYTE), and (2) scenario process deadlines come from content or suite limits rather than hardcoded `60` s.
- The starts return their failure to the gate since task/gate-startup (D-V5L3RY3OGNJDL3DT's Consequences); step 2 keeps that contract.
- The scenarios are harness subcommands, not nextest tests.
- Owner (check-speed design sheet, 2026-12-14): run next once check-speed stage 1 merges.
- From check-speed (U-ZKIHKPRSIUMY22VY): splitting env.sh so frames.sh no longer pulls the whole library would also cut about 17.6 CPU-s of shell-library re-analysis in lint-shell.sh's analysis mode.
- Since the design (read at 3298c05b): bench.sh and doll-close.sh are gone. frame-players.sh, walkers.sh, action.sh, first-person.sh, glow.sh, sky.sh, darkened.sh and coarse-look.sh have joined the frames family. The trial driver (trial/rung.rs) ran crowd.sh and frame-unsynced.sh as rung runs; S7b makes them the harness's own `run crowd` and `run frame-unsynced`. sys.rs already holds signals, a subreaper and reaping for the trial's supervisor.
- D-I3UKZSZE2QMU7C2C (superseding D-C7EIVDWGT2AQC2Z7, with structural D-EO3FNQ5PABCIKKM3 amended) puts the single run table in `tools/harness/src/runs.rs#TABLE`; both the harness's gate in-process and the remaining shell wrappers ask `Run::measures_in` whether a run measures.
- The windows variant of unit-test.sh and ui-test.sh runs through env.sh's wine_runner, so it stays, held to the harness's copy by a checkout test; CI runs no wine client-test, so the steps that touch it prove MORK_WINE=1 locally.

## Next

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- S6 (harness-run-table) merged c494772f (CI 49315048024): run table moved to `tools/harness/src/runs.rs#TABLE`; measured suite 118 s of 151 s.
- Harness build baseline (S1, measuring host, base commit ac11adec, stamped and judged): dev cold 5.363 s / 10 s, dev warm 0.407 s / 2 s, release cold 10.177 s / 15 s, other CPU 1.5 % during. S1 merged 693596ec (CI 49325282156): measured suite 122 s of 151 s.
- S2 (harness-client-test-content) merged 5cf96686 (CI 49337423754): client-test on test content with content-derived guards; measured suite 125 s of 151 s; `MORK_WINE=1` Windows `client-test` 9.4 s.
- S3 (harness-window) merged 3d2d8195 (CI 49343051962): window-smoke and window-play in the harness; measured suite 120 s of 151 s.
- S4 (harness-window-ui) merged 556e4160, closed 198fa75f (CI 49354464080): `harness run window-ui` with guards derived from content and its scripted clicks; all 18 checked shots present; measured suite 117 s of 151 s (d6cb2cd6, others 3.9 %).
- S5 (harness-frames-judge) merged a45f0812, closed 7065d1bc (CI 49356689594): `harness frames judge` and one client report reader (`tools/harness/src/report.rs`) that capi's builds-line test uses; measured suite 113 s of 151 s (c04d3d12, others 2.5 %). measure-test.sh's 21 `frames_judged` and 5 `paced` cases became `tools/harness/src/frames.rs` unit tests:
  - `frames_judged` 188–213 (8 void-precedence cases) → `frames::tests::frame_judge_voids_measurements_before_client_or_gate_failures`;
  - `frames_judged` 214–220 and 256–259 (5 evidence and llvmpipe cases) → `frame_judge_leaves_evidence_unjudged_and_enforces_software_renderer_rules`;
  - `frames_judged` 230–253 (8 memory-at-exit and held-shot cases) → `frame_judge_enforces_memory_at_exit_and_held_shots`;
  - `paced` 275–280 (5 cases) → `unsynced_gates_allow_presenting_cost_and_catch_limiters_and_vsync`.
- S7a (harness-frame-checks) merged bddb7f11, closed 65cc588d (CI 49378250809, branch CI 49374905565): the stamped-run gate, the frames runner and the nineteen check and evidence runs in tools/harness; merged-result suite 96 s of 151 (unmeasured), check 10 s, analysis 15 s; local software-rendered runs doll-grounded, sky-day, glow and coarse-look-48 passed, darkened-actors passed by failing; 1,258 Rust tests. Criterion 2's bundle half: on 2026-12-15 `mise run deploy U-H5C44NOYC7ZSJ7F6 doll-grounded` ran doll-grounded from a deployed bundle (main b69db61d) on the reference machine through `harness run`, exit 0, 66 s.
- integrate-test cost (task/integrate-test-cost, review 60 findings 1, 2, 5): on the loaded build host the step took 17 s wall and 12.6 CPU s before (24 s and 20 CPU s on a busier minute), and takes 3.3 s wall, 2.5 CPU s and 3136 exec calls after (43058 before); the gate's step line reads `integrate: 4 s`, the suite 109 s of 151 s, unmeasured. The log, patch, tree, checkpoint, tips, cadence, CI and worktree judgements are `tools/harness/src/integrate` (`harness integrate ...`) with Rust tests; integrate-log.sh and its test are deleted; a branch at the squash's parent is a kept case; a non-text path under `.work/` is a records merge. The counted step on the measuring host (`mise run suite-measure HEAD`, which takes a commit): before, `integrate: 21 s` (suite 149 of 151 s, others 2.5 %, main at c1754826); after, at a2d72c51, `integrate: 10 s` (suite 135 of 151 s, others 2.3 %). The branch's CI run could not be dispatched from here: `gh workflow run ci.yml --ref task/integrate-test-cost` is refused (HTTP 403, the PAT cannot dispatch) and ci.yml runs on pushes to main only, so the integrate step's time and "the suite but its drawn steps" against the 105 s budget are for the merge's CI run (the gate at a5f826b6 read `integrate: 3 s`, suite 112 s of 151 s, unmeasured). The step is not under 2 s there: the stand-ins and fixtures are cheap, the rest is real git and the harness's debug build on that host's slower CPU.
- S7b (harness-frame-measured, U-CDIP4EK4567NSLHD) merged 071ffa20 (branch CI 49601066993, main CI 49608790349 success): frame, frame-unsynced, frame-players' eleven runs, crowd and dig run in the harness, and the trial's harness rungs run `harness run`; merged-result suite 89 s of 151 (unmeasured). Criterion 15's judged deploy: whole `scenarios` on the reference machine through the bundle's release harness, tip and main sandwiched, every budget held and no regression; frame-build, crowd and dig passed, not void. CI's Scenarios step runs `harness run crowd 30`.
- Review 60 findings 1, 2 and 5 are resolved by merge c4294c19, after astra's two rounds. Main CI 49887642322 passed: its integrate step took 3 s, and the suite without its drawn steps took 93 s of its 105 s budget. The counted measurement on the measuring host gave integrate 10 s and the suite 135 s of 151 s.
- review 66 counted run of 5b60413d on the measuring host (other load 2.4 %, governor powersave): the suite took 151 s of its 151 s budget; steps: glue 11, prune 1, wall 1, integrate 18 (was about 10), ledger 0, rust tests 81, doc 1, client linux 7, unit 1, ui analyze 0, ui 1, window without assets 6, window ui 6, window play 5, client asan 6, unit asan 4, ui asan 2; builds outside the budget: fixtures 15, rust tests 66, linux 30, asan 11; log review-overarching-2026-12-17e-suite.log on the shelf

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: window-ui (31 s) and client-test (7 s a variant) run their visits one after another. Visits that share no server could run side by side to cut the suite's time; this would be a separate change to what those steps do, measured against the suite.
- [ ] decision: where a run's definition lives (Rust run table, PLAN.md Q1) and how a checkout reaches it (`mise-tasks/harness`, PLAN.md Q2).
- [ ] decision: scenario process guards are derived from content plus one named margin (PLAN.md Q4).
- [ ] decision: amend D-NBONQOCRU2UWE2FN so the four drawing evidence runs (pitch, walkers, action, first-person) take the stamped-run gate (PLAN.md Q6).
- [ ] perf: the suite's step lines before and after each step, the counted suite-measure at S9, check's and analysis's totals, and the harness's build against its ceiling (PLAN.md S9).
- [ ] learning: a shell test's cost is its process count: a bash stand-in wrapping git, a long PATH that every exec searches, and `git maintenance` after each commit cost far more than any wait. Count with `strace -f -c -e trace=execve` rather than timing on a loaded host.
- [ ] learning: judgement that shell test cases had to build fixtures for (log counts, patch shape, worktree listings, CI state) is a pure function in tools/harness, tested without git; the shell test keeps only what real git shows (push, prune, worktree protection, interrupted completion).

## Log
- 2026-12-14 initialized
- 2026-12-14 planned at 3298c05b: PLAN.md's nine steps (S1 to S9), the records each touches, and eight questions for the owner
- 2026-12-14 plan reviewed (approve with changes: 4 Must, 5 Should, 3 Nit); revised at d07ff4d7: wine_runner stays, every caller and test of what a step deletes is named in it, guards per Q4 in every step, path handoff and the bundle's layout held by a test, a shared stamped-run gate, records widened to backlog, open units and comments
- 2026-12-14 plan re-reviewed (approve with changes: 1 Should, 3 Nit); revised at 140dc934: Q4's client span covers view.json's and ui-screen's spans, S1 keeps client-test's guards and S2 replaces them, every supervised run adopts orphans, the build baseline is taken on S1's base commit, and pitch, walkers and action get a short idle timeout
- 2026-12-14 phase initialize → execute
- 2026-12-14 owner took the recommended option on Q1–Q8 (drive-calls/2026-12-14-harness-process.ask.json); S1 (U-B7PGINYE6JNXPNCL) and S6 (U-UD6LTXMH5TRXCMSO) started
- 2026-12-14 S6 (harness-run-table) merged as c494772f and closed: the run table lives in tools/harness/src/runs.rs; measured 118 s of 151.
- 2026-12-14 S1 harness-supervisor merged (693596ec) and closed
- 2026-12-14 S2 (U-V5IB2CVWOKTWZPID) and S3 (U-J7RBYGGXMEUBOO7L) started (b0d32542)
- 2026-12-14 S2 harness-client-test-content merged (5cf96686) and closed: client-test on test content, guards from content plus one margin (run/guards.rs)
- 2026-12-14 S3 harness-window (U-J7RBYGGXMEUBOO7L) merged (3d2d8195) and closed (69e2a060): window-smoke and window-play run in the harness on S2's guards; records naming the deleted scripts repointed
- 2026-12-14 S4 window-ui merged (556e4160): harness run window-ui; measured d6cb2cd6 117 s of 151, others 3.9 %; CI 49354464080 suite 99 s
- 2026-12-14 S5 frames judge merged (a45f0812): harness frames judge, shared report reader; measured c04d3d12 113 s of 151, others 2.5 %; merged suite 92 s
- 2026-12-14 S7 split at the measured runs (PLAN's provision): S7a moves the stamped-run gate, the frames runner and the check runs (doll-grounded, glow, sky, darkened, coarse-look) while task/frame-build-settled changes frame-players.sh; S7b follows it. Opus planning S7a.
- 2026-12-14 S5's CI 49356689594 on c04d3d12 passed: check 20 s, analysis 17 s, suite 104 s
- 2026-12-14 S7a harness-frame-checks (U-C7YDXUMXCB4BWPKD) started: spec by Opus, carbon reviewed twice (5 Must applied, then approve; its Should and nits applied by the lead)
- 2026-12-14 S7a harness-frame-checks (U-C7YDXUMXCB4BWPKD) merged as bddb7f11 (CI 49378250809) and closed: the stamped-run gate, the frames runner and the nineteen check runs live in tools/harness; S7b (the measured frame runs) is next
- 2026-12-15 S7b started as task/harness-frame-measured (U-CDIP4EK4567NSLHD): design by an Opus planner first
- 2026-12-15 S7b (U-CDIP4EK4567NSLHD) done in two steps on one merge: frame, frame-unsynced, frame-players, crowd and dig run in the harness; frames.sh keeps its pieces for pitch, walkers, action and ui-screen until S8
- 2026-12-15 S7b merged as 071ffa20 (merge 1 since review 57) and closed; S7 done, S8 is next
- 2026-12-15 owner ruled finish-s9 (sheet drive-calls/2026-12-15-horde-and-backlog.ask.json): S9 runs after S8, its checks of suite and build times against the agreed limits and of the records, and then the slice closes; it is not suspended with verification outstanding
- 2026-12-16 integrate-command closed: mise run integrate takes the lead's steps after a merge on main (D-2WDMCXIM4XU4YTE6; B-O3COAKVNM4HHQ4AX for the agent branch it leaves)
- 2026-12-16 owner (sheet 2026-12-16-lead-trial, ci-budget = keep): CI's 105 s budget stays, with no automatic retry; timing-only failures are judged by hand. Owner: "the point is to catch outliers and not 'just add a test' mentality"
- 2026-12-16 integrate-test cost (task/integrate-test-cost): the step's cost is its process count, not waits (the stand-ins never sleep). Counted with strace on a loaded build host: the old script made 43058 exec calls (8385 found, the rest PATH misses behind a bash `git` stand-in), 20 CPU s, 24 s wall; the first cut makes 2818 (2777 found), 8 CPU s, 11 s wall. Sources: a bash wrapper on every git call, `git maintenance` after each commit and push, one fixture build per case, a long PATH searched by every process, three first runs that fail the same way.
- 2026-12-16 integrate-test.sh made cheaper in a first step (shared fixture templates copied per case, the git stand-in only for the one case that needs it, no auto maintenance, a short PATH, stopped runs shared, the five worktree blockers and the last/newline/rename cases merged into single runs); review 60 findings 1, 2 and 5 then widen it
- 2026-12-16 integrate judgement moved to the harness (review 60 findings 1, 2, 5): log records and counts, patch shape, tree state, CI verdict, the squash proof and the worktree listing are `harness integrate` subcommands with module tests; integrate.sh and integrate-prune.sh keep the orchestration; the ancestry shortcut is gone from the squash proof (D-2WDMCXIM4XU4YTE6's refs and text follow); integrate-test.sh keeps real-git cases only, sharing prepared state, and gained the branch-at-the-squash's-parent case.
- 2026-12-17 window-ui's trusted visit reads its log (review 64 finding 6): the visit's log passes through `ClientReport::read` and must carry `memory session actors:` with the slots its crowd and server's actors give (`guards::session_slots`); the no-assets `window-smoke` stays the negative case; PILLARS.md's Agreements row names both visits. No scenario was added to `mise run test`; the counted `suite-measure` on the measuring host took 144 s of 151 (fix branch 53251a34 with 7fc10197). Its step lines were not kept, so the total does not say how much of it is the UI step and how much the night test; the next counted run already required takes them (review 65, finding 6).
- 2026-12-17 review 64 finding 2 (integrate counts what it pushed) stopped on verification: a crash or a sizes failure after the push still leaves a counted revision unlogged, and an exemption's finding is not checked. Re-scoped to its own task; the branch's integrate commits are kept for it.
- 2026-12-17 integrate-counts-main delivered (d3d2f70f): integrate takes the count from main's history since the reviewed commit and refuses an unlogged code commit or an unknown finding
- 2026-12-17 owner (drive-calls/2026-12-17-suite-cost): targeted iteration adopted, merge-run reuse when the branch's green CI tested the squash's tree, incremental builds trialled now: tasks U-LUGTAVR5DL5RAT3J and U-S7QYFRRQC3QERO5A
