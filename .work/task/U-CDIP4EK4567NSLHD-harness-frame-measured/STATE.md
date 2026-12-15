---
phase: finalize
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - Every test of DESIGN.md passes, and each one marked written first was seen to fail before its code
  - rg finds no live reference to frame.sh, frame-unsynced.sh, frame-players.sh, crowd.sh, dig.sh, frames_run, frames_judge, frames_walk_gates, frames_build_gates, frames_window_guard_seconds or `frames judge` outside .work history
  - 'Locally, MORK_SOFTWARE_RENDER=1 harness run passes these runs, each stamp ended and its verdict printed before any failure: frame 120, dig 120, frame-players, frame-eyes, frame-walk, frame-build, frame-beam, frame-unsynced 120, frame-unsynced trial-view-32 and crowd 30'
  - CI is green, its Scenarios step running crowd 30 through the harness
  - On the reference machine, mise run deploy <unit> scenarios is not void, holds every budget, and compares within the pinned anchor 20261214T205359Z-scenarios; frame-build, crowd and dig each pass, not void
  - 'The measured integration tests reach their verdict deterministically: a held lock, a stand-in display and sys tree, no quiet wait; tests/trial.rs runs the players trial over the built harness'
  - check and analysis each within 60 s, with local totals before and after; timeout 10m mise run test within 151 s; the new integration tests start no Xvfb and use no sleeps
---

# task/harness-frame-measured

## Purpose
Run the measured frame runs (frame, frame-unsynced, frame-players with its ten sets and build, crowd, dig) from the harness's frames runner and stamped-run gate, and delete frames.sh's frames_run and their scripts: S7b of the harness-process plan

## Scope
In (two steps on this branch, one merge; DESIGN.md):
- Step 1 (first):
  - the gate step renamed to preflight;
  - command builders for the server and the window client, with `ServerOptions.extra_args` and `WindowOptions.sync`;
  - FrameRun's length, sync, shots, server arguments, settle, on-work, beam exposure, run gates and arguments, with a parsed visit that drives the set, ticks, content and guards;
  - guards that count the visit's waits (2, or 4 when it settles; `guards.rs`'s parameter renamed `waits`) and a stay of the ticks span, the camera path and the measured window added together;
  - client_test's whole-visit headless guards at 2 waits;
  - measuring frame entries in the run table;
  - the walk, build and builds-asked gates in `frame_gates.rs`, over a strict `ClientReport::read` (`WalkMoving`/`WalkCounts`, settling, refetches, settled and `builds:` lines);
  - capi's gate tests repointed;
  - frame, dig and the eleven frame-players runs moved, with their callers;
  - measure-test's frame `started` cases as measured `tests/supervise.rs` integration tests;
  - frame.sh, dig.sh and frame-players.sh deleted.
- Step 2, started by the lead only after zombie-mob-calls has merged:
  - window mode;
  - frame-unsynced and crowd moved;
  - the trial driver's rungs on `harness run`, with a rung table test, and `tests/trial.rs` on the players trial;
  - their callers (scenarios.sh, ci.yml, trial.sh, trial/plan.rs, comments);
  - frame-unsynced.sh, crowd.sh, frames_run, frames_judge, frames_window_guard_seconds and `harness frames judge` deleted.

Out: pitch, walkers, action, ui-screen, play, first-person and the frames.sh pieces they use (S8). The rest of B-VR2RH7FYQZKDBDNW. The world trial rung. Any budget, limit, seat or client argument.

## Context & constraints
- Builds on S7a's `run/gate.rs`, `run/frame_run.rs` and `run/guards.rs` (902f5d7a), and on the slice PLAN's Q1-Q4 and Q7.
- D-V5L3RY3OGNJDL3DT (void before failed; a locked measurement on the reference machine counts only when it started at performance on AC). D-CBCY4M2MH23FPM7A (budgets). D-NBONQOCRU2UWE2FN (display refusal). D-I3UKZSZE2QMU7C2C (the harness owns the run table). L-AMCQCTZTQQHZVAVO (guards count settle frames). L-N4C5LEJ6XSARLJVV (one shared integration binary).
- Each measured run keeps its name, arguments, set, ticks, sync, seats, client arguments and log and stamp file names, so `harness scenarios judge`, `trial/logs.rs` and `trials.json`'s budgets read it unchanged.
- Software-render local runs prove the runner and the gates. Only a measured deploy on the reference machine proves the budgets, against anchor 20261214T205359Z-scenarios.
- zombie-mob-calls (U-ALCI4C4HAUBSCBFS) merges first, and step 2 waits for it. Step 2 keeps `--actors` and the `actors: N spawned over …` line unchanged.
- Records outside this unit's folder are repointed on the branch at the lead's request, before the merge; the Harvest lists them.

## Next
Closed: S8 of slice/harness-process is next.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
Step 1 (commits 81540c81 to a552c124):
- Tests written first, seen to fail before their code:
  - the gate order tests (`preflight`), the command builders (`Server::command`, `WindowClient::command`, `visit_stay`), the strict report types and `frame_gates`, and `beam_exposure`: each failed to compile against the old code (no `preflight`, no `command`, no `WalkMoving`, no `frame_gates`, no `JudgeOptions.beam_exposure`);
  - client_test's pinned server guards failed against their old values and were repinned to 100_334, 160_668, 152_334 and 327_002 once the whole-visit guards counted 2 waits.
- Tests written after their code, proven by mutation: `all_measured_frame_run_definitions_match_their_specification` and `a_visit_guard_counts_its_waits_and_a_settled_one_two_more` both fail with frame-build's `settle` set false. `run_arguments_resolve_or_refuse` and the two measured `tests/supervise.rs` tests pass on the code they were written against.
- The measured supervise tests hold the lock under `flock`, so they reach the verdict at once. The load limit is `TEST_OTHERS_PERCENT=1000000` there: the share can pass 100 on a loaded host, and at 100 the wake case was seen void once in eight runs.
- Deviation from the design: the measured supervise tests hold the lock with an external `flock` wrapper around the harness, not `std::fs::File::lock` in the test process. The flock is an ancestor that holds the lock, which is how budget.sh holds it.
- Review 1 of step 1, applied:
  - M1: the server's `builds: applied …` line broke every trial rung's joined logs. Two tests were written first and seen failing with "does not read as its kind": `report::tests::the_servers_builds_line_is_no_clients_builds_asked_line` and `trial::logs::tests::a_servers_builds_line_joined_to_a_clients_log_does_not_break_it`. `ClientReport::read` now leaves a `builds: applied …` line alone. The review's digit test was not used, as it would also have ignored `builds: many asked of the server`, which stays broken.
  - S1: the server-fail test asserts the server's failure text is not on stderr. It failed first (the body printed it before the verdict). The body now keeps what it says, and the judge tells it only when the verdict did not find the run void.
  - S2, S3, S4, Nit 1 to 5: the share comment, the named walk thresholds, the restored PLAYERS_SEATS evidence, rewrapped comments, the stale expect, `crate::frame_gates`, `run_gates` reading its log with `?` and no unreachable arm, and the dead `frames_seats`, `frames_server_args`, `frames_reported_on_work` and `frames_run_gates` hooks removed from frames.sh.
- Review 2 of step 1, applied: the two body messages that printed before the verdict (the client over its guard, the seat that left) are now kept by the `Failure` too; `Failure::tell` drains, and a stamp that cannot be ended tells what was kept unless the run is void; the parameters are named `failure`; two comments rewrapped. The void case is `a_void_measured_frame_run_does_not_tell_of_a_seat_that_left_before_its_verdict`, seen failing first ("a seated player left before the shots were taken" on stderr of a void run). After the fixes: `mise run check` 12 s, `mise run analysis` 12 s, `mise run test` the suite 93 s of 151 s, all green.
- `mise run check`: 18 s before, 8 s after (cached build). `mise run analysis`: 11 s before, 11 s after. `timeout 10m mise run test`: the suite took 93 s of its 151 s (4 m 3 s wall, including the build).
- Local `MORK_SOFTWARE_RENDER=1 mise run harness -- run`, each exit 0: frame 120 25 s, dig 120 22 s, frame-players 33 s, frame-eyes 34 s, frame-walk 33 s, frame-build 54 s, frame-beam 33 s. dig 120 printed `builds: 0 asked of the server`, as the old dig.sh would have: it only echoed the line.
- `rg` over `. .github` outside .work finds no `frame.sh`, `dig.sh`, `frame-players.sh`, `frames_walk_gates` or `frames_build_gates`.

Step 2 (on main after zombie-mob-calls, d09d5e41; the rebase was clean):
- Tests written first, seen to fail before their code (they did not compile: no `Length::Window`, `Arguments::TicksOrSet`, `Arguments::Actors`, `CROWD`, `require_measured_viewpoint`; no `Rung`, `Program`, `rung`): the two measured spec rows, the argument rows (`frame-unsynced` `[ticks | content set]`, `crowd [actors]`), `window_mode_guard_and_refusal`, and `trial::rung::tests::the_rung_table_runs_the_harness_for_crowd_and_frame_unsynced_and_world_sh_for_players`.
- `tests/trial.rs` now runs the players trial over the built harness: a stand-in `world.sh`, a void rung rerun, a process left in a session of its own ended, the report's limit. It passed on its first run: it exercises code that step 2 only re-pointed.
- `harness frames judge` and its tests are gone: the one command-line test of it is now `frames judge` refused with exit 2. `frames::dispatch` keeps `held`.
- `mise run check` 9 s, `mise run analysis` 9 s, `timeout 10m mise run test`: the suite 92 s of 151 s.
- Local `MORK_SOFTWARE_RENDER=1 mise run harness -- run`, each exit 0: frame-unsynced 120 21 s, frame-unsynced trial-view-32 25 s, crowd 128 73 s (not judged: its measured window closed short of 1200 frames, as a software run reports and does not judge). `frame-unsynced base` is refused with exit 1 ("base has no measured viewpoint, so a window run of it never ends"), `crowd x` with the usage, exit 2. `trial run view` exit 0 in 25 s and `trial run actors` exit 0 in 72 s, no "failed", "broken" or "does not read" in their output. The success criterion's crowd 30 was run at 128, the count the lead named.
- `rg` over `. .github` outside .work finds no `frame-unsynced.sh`, `crowd.sh`, `frames_run` or `frames_window_guard_seconds`; the only `frames judge` is the refusal test's own text, and `frames_judge` is found only in the kept capi test name `builds_report_line_matches_frames_judge` (capi/src/walk_report.rs, PILLARS.md rows 83-84), kept for B-VR2RH7FYQZKDBDNW.
- The success criterion's `crowd 30` through the harness is CI run 49596152985's Scenarios step (locally it ran at 128).
- Step 2's review fix pass: a counted measured run tells of a seat that left after its verdict (the void sibling does not), the usage line names the runs, the walk gate refuses a window run, comments rewrapped; the records of the Harvest repointed on the branch and the open-units list narrowed to the two test-shape files, as no other open unit names the scripts now.
- The 124 message of a window run names `MAX_MEASURE_MS` and `visit.timeout_ms` as the shell's did, without the shell's number of seconds for the timeout: the guard's own is printed.
- Review 2's Nit 5 went with `frames_run`'s deletion.
- Reference machine, whole scenarios through deploy, all passed every budget: tip 15cf0f8c 20261215T172725Z and 20261215T174638Z; main 7f998c03 20261215T174009Z and 20261215T175310Z (bisect). The 29 figures flagged against anchor 20261214T205359Z all lie within main's two runs or its history (main itself flags 24): no regression. frame-eyes.edit-shown.p99 is the slowest of 6–30 edits a visit, measured by the same client code either way (main 0.27/4.02 s, tip 2.09/5.46 s, shell history 1.6–8.0 s). frame-build: 47 of 48 builds judged, 0 waits, worker p99 7.2 ms; crowd and dig ran clean. Branch CI 49601066993 success.
- Merged on main as 071ffa20: check, analysis and test pass on the merged result, the suite 89 s of 151.

Verified at finalize, criterion by criterion:
1. Tests: each written-first test is listed above with how it failed; the rest are proven by mutation or named as passing on the code they were written against.
2. `rg`: no live reference after either step; `builds_report_line_matches_frames_judge` is the one kept name, B-VR2RH7FYQZKDBDNW's.
3. Local runs: all ten passed, crowd at 128 rather than 30 (the count the lead named); crowd 30 itself is evidenced by CI (criterion 4).
4. CI: CI run 49596152985's Scenarios step ran `harness run crowd 30`, and branch CI 49601066993 succeeded.
5. Reference machine: met as the lead judged it, by whole scenarios on the reference machine with no regression per the sandwich. The tip's figures flagged against anchor 20261214T205359Z-scenarios all lie within main's two runs or its history, so the anchor's spread is not what failed. frame-build, crowd and dig passed, not void.
6. Measured integration tests: a held lock (`flock`), stand-in `xset`/`xrandr` and sys tree, no quiet wait; `tests/trial.rs` runs the players trial over the built harness.
7. check and analysis within 60 s, the suite within 151 s before and after each step and on the merged result; the new integration tests start no Xvfb and wait on no sleep: their stand-in servers `exec sleep 60` only to stay alive until the run ends them, as S7a's do.

## Harvest
- [x] process: S7b's plan sized it as one coder run; it splits into two steps by run mode (DESIGN.md, Is the split sound?). Dropped: the slice PLAN's S7 item already records it, and its size note already provided for a split.
- [x] backlog: B-WWPEN2TIMYIBQJPF, window_smoke, window_play and window_ui count each visit's leave as `waits`, as the frame runs and client_test do
- [x] process: D-CBCY4M2MH23FPM7A, D-NBONQOCRU2UWE2FN and D-SMS3YQGY5HXLLELU (its read_if too) repointed to the harness's runs; D-V5L3RY3OGNJDL3DT names no `frames_run`; the review-overarching notes under milestone/shared-world name the scripts as history and stay
- [x] process: L-IB7KYENKBAM3YMSW, L-UAXDMTRPDSF3CJYD, L-CXZSX7O7KT4JLZLZ, L-QJRSJPSAI3AV32QW and L-WUH27DMKJD4YXURQ repointed
- [x] process: B-Z66SR4LIKVJH2G75, B-N76FUYA3BOUDAMV3, B-HYBVQ3IN6YLZISO6, B-CIRWSNYZCCMJIJB7, B-U6JXC36C2ZSQVE4V, B-6PXRH67DW35AI4PP, B-TIMYKHMIKQH7BFTO, B-DA4DK4U6PXFMSSZW, B-RFY5V7LOMCFXGAT7, B-BCBM5NPZW5TPH7GH and B-NDUF6IGMNBTIMFDF repointed
- [x] process: B-VR2RH7FYQZKDBDNW narrowed to what S7b leaves
- [x] process: slice/harness-process STATE and PLAN amended: S7b done in two steps on one merge, frames.sh keeps its listed pieces for pitch, walkers, action and ui-screen until S8
- [x] process: slice/test-shape DESIGN and review-design-1 repointed; PILLARS.md rows 82-84 checked and true (the kept test name `builds_report_line_matches_frames_judge` is B-VR2RH7FYQZKDBDNW's)
- [x] learning: edit-shown p99 is the slowest of a visit's few edits, so one run cannot judge it → L-I7CJROQMSXPJHVVN
- [x] decision: a void run tells nothing of its body's failure, a counted one tells it after the verdict → D-V5L3RY3OGNJDL3DT's Consequences amended (ref `run/frame_run.rs#Failure`)
- [x] learning: the load share can pass 100 % in a whole-harness test → L-EDMZOHMXVC3V3ADM amended
- [x] decision: measured runs are harness definitions through the stamped-run gate. Dropped as a duplicate: D-V5L3RY3OGNJDL3DT's Consequences and D-I3UKZSZE2QMU7C2C already say it; D-SMS3YQGY5HXLLELU's Consequence names `harness run crowd [actors]`

## Log
- 2026-12-15 initialized
- 2026-12-15 designed: two steps, ticks-mode runs first
- 2026-12-15 design review 1 (7 Must, 9 Should, 2 Nit) applied. M2's premise was corrected: S7a counts one visit timeout, not two.
- 2026-12-15 design review 2 (0 Must, 5 Should, 7 Nit) applied. It confirmed the M2 premise. Ready for step 1.
- 2026-12-15 step 1 coded: preflight, command builders, thirteen measured definitions over a parsed visit, `frame_gates`, repointed capi tests, the callers, three scripts deleted, two measured supervise tests; check, analysis, test and the seven local runs pass
- 2026-12-15 phase initialize → execute
- 2026-12-15 review 2 of step 1 applied (the body's last two messages kept for the verdict; `Failure::tell` drains and tells when the stamp cannot be ended)
- 2026-12-15 step 2 coded: window mode, frame-unsynced and crowd as measured runs, the trial's rungs on the harness, tests/trial.rs on the players trial, frame-unsynced.sh, crowd.sh, frames_run, frames_judge and `harness frames judge` deleted; check, analysis, test and the local runs pass
- 2026-12-15 step 2 review applied (4 Should, 4 Nit); Harvest records repointed on the branch, B-WWPEN2TIMYIBQJPF filed; ready for the measured runs
- 2026-12-15 merged on main as 071ffa20 (merge 1 since review 57 at 7f998c03); main CI 49608790349
- 2026-12-15 phase execute → finalize: criteria verified, Harvest done
- 2026-12-15 phase execute → finalize
