---
phase: execute
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - Every test DESIGN.md lists passes, and each one marked written first was seen to fail before its code
  - rg finds no live reference outside .work history to frames.sh, pitch.sh, walkers.sh, action.sh, first-person.sh, ui-screen.sh, play.sh, `frames held`, frames::dispatch, or env.sh's server_start, server_end, server_log_address, log_fresh, server_data, player_folder, player_join_seconds, player_join, window_fresh, window_client, display_in_use, display_mode, display_refresh_hz, gpu_power, xvfb_render_path, process_stop and assets_needed; and none of scripts/ or mise-tasks/ starts a server, a client or Xvfb
  - Locally, with MORK_SOFTWARE_RENDER=1 and no MORK_DISPLAY, `harness run` passes pitch, walkers, action, first-person, ui-screen, ui-screen 10 and shot, each stamp ended and its verdict printed before any failure, each shot and viewpoint PNG written; pitch, walkers and action each end within 5 s of their client leaving (the short idle timeout)
  - '`mise run run` opens a window on the person''s display; quitting ends the server, and a second run keeps the world and the trusted identity (the owner looks)'
  - CI is green, its Scenarios step running pitch, walkers, action and first-person through `mise run harness -- run`; the branch's CI run's `untimed gpu frames:` lines of pitch, walkers and action are kept in Evidence, and action's kept shots show both builders mid-strike
  - A visit run whose body failed tells its failure after the verdict and prints no check line; a void one tells nothing
  - 'On the reference machine: a judged `mise run deploy <unit> scenarios` is not void, holds every budget and runs every part, ui-screen included, through the bundle''s release harness; `mise run deploy <unit> shot` is not void and passes; pitch, walkers, action and first-person each pass through deploy on its display'
  - 'The measured integration tests reach their verdict deterministically: a held lock, a stand-in display and sys tree, no quiet wait, no Xvfb, no sleeps, and no server of server/tests/servers.txt'
  - check and analysis each within 60 s, with local totals before and after; timeout 10m mise run test within 151 s
  - B-FAVMUAPB7MRZ6YTC, B-HYBVQ3IN6YLZISO6 and B-4KMG5G4TFWBF2BCX are met, and the records PLAN.md's S8 row lists are handed to the lead to repoint, with dp check clean on the branch
---

# task/harness-evidence-runs

## Purpose
Run the last runs that start processes from the shell (the evidence runs pitch, walkers, action and
first-person, the measured ui-screen and shot, and `mise run run`'s play) from the harness, so that every
server, client and window opens one way, and delete frames.sh and env.sh's process layer: S8 of the
harness-process plan.

## Scope
In (two steps on this branch, one merge; DESIGN.md):
- Step 1, the stamped visits:
  - the visit runner: a stamped run of one or more visits, each a server and one windowed client, with
    no frames gates, judged by the run's own checks after the gate's verdict;
  - what both runners do alike (the kept failure, the exit mapping, the client's finish, preflight's display
    and assets part) shared by both;
  - first-person, ui-screen and shot moved onto it;
  - play as a harness command, with a kept world, a kept player folder and the person's display;
  - their callers: bundle-run.sh, scenarios.sh, ci.yml's first-person line, mise-tasks/shot and run;
  - measure-test's shot and ui-screen cases as `tests/supervise.rs` integration tests;
  - first-person.sh, ui-screen.sh and play.sh deleted.
- Step 2, the seated evidence and the shell's process layer:
  - pitch, walkers and action as frames runner entries, seated one way, with the short idle timeout on their sets;
  - their callers: bundle-run.sh, ci.yml, the sets' headers;
  - pitch.sh, walkers.sh, action.sh, frames.sh and `harness frames held` deleted;
  - env.sh's process layer and assets_needed deleted;
  - test.sh's Xvfb render path asked of the harness;
  - the unpacked-assets agreement turned round: core's test holds the harness's layout.rs to `STAMP_FILE`;
  - the drawn-list test (B-4KMG5G4TFWBF2BCX).

Out:
- Any budget, limit, gate, seat argument, viewpoint or client argument, beyond the three idle timeouts.
- bundle-run.sh's process tree (kill_tree) and display_needed: step 3 of the language plan.
- world.sh, scenarios.sh's loop, trial.sh, budget.sh's gate functions: glue that stays shell.
- S9: the suite's measured run and the harness build ceiling.

## Context & constraints
- S7a and S7b moved every other window run into the harness; this is the last S of the slice's moves
  (PLAN.md S8). The owner's answers hold: Q4 (guards from content plus one margin), Q6 (the evidence runs
  take the stamp and the gate, pitch, walkers and action the frames runner too), Q7 (a signal ends a run
  128+n, unjudged), Q8 (steps accepted).
- S7b's reviews found a void run telling failures before its verdict, and a strict reader breaking on a
  line another process wrote; both are designed for here from the start (DESIGN.md).
- No new server tests and no new servers in server/tests/servers.txt; harness tests use stand-ins.
- The scenarios judge reads `ui-screen.stamp` and `ui-screen-client.log` by name, so they keep their names.
- Never run `mise env`, never read mise.local.toml or .env.
- Bulky output under /scratch.
- Step 1 stays mergeable alone, so a frames-gate failure in step 2 does not hold it.

Owner items, non-blocking: decided defaults the design review agreed with, which the owner may overturn
(DESIGN.md, Decided defaults): play as `harness run play` outside the run table; the shot's files named
`shot.*`; seat logs numbered; first-person's stamp from its first visit's log; `harness xvfb-render-path` for
test.sh; ui-screen's slowest refresh 30 Hz; one merge for both steps with step 1 mergeable alone.

## Next
Both steps are coded on the branch. Left to the lead: the review of step 2, the merge once CI is green, the
records PLAN.md's S8 row lists repointed on main (DESIGN.md, Records to repoint), and the reference machine's
deploys (a judged `scenarios`, a `shot`, and the four evidence runs on its display). `mise run run` is the
owner's to look at on a desktop.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
Step 1 (local gpc21, unmeasured; the suite's measured run is S9's):
- Tests first, seen failing on the unchanged code: the new unit tests (guards, server, window, visit_run, play)
  did not compile, 52 errors, every item they name missing (`cargo test -p mork-harness --bin mork-harness`);
  of tests/supervise.rs's 19, the 7 new ones failed (exit 2 where 1 or 3 was wanted, the runs not being in
  the table). After the code: 192 unit and 19 supervise tests pass.
- Test-first set: guards `a_ui_screen_guard_grows_with_its_held_frames_at_the_slowest_refresh`; server
  `a_server_end_asked_late_is_guarded_from_then`; window `a_kept_player_folder_is_the_clients_own_and_is_not_emptied`,
  `the_inherited_display_is_the_one_the_harness_was_started_on`; visit_run the definitions, words, guards,
  ui-screen check, first-person check and `a_failed_visit_body_is_told_after_the_verdict_and_never_checked`
  (counted run: told after the verdict, status the body's, no check line; void run: tells nothing);
  play `play_keeps_its_world_its_player_and_the_persons_display`; supervise: drawn runs refused before their
  run folder, a shot whose display does not wake (fails after its verdict, stamp ended headless), a void shot
  whose server does not start (exit 3, tells nothing), ui-screen and first-person whose server does not start
  (exit 1, stamp ended, no check line, no later visit), a void ui-screen, play without DISPLAY (exit 2, no run
  folder) and play whose server does not start (exit 1 with its log).
- measure-test.sh lost its `started` cases, the shot refusal, the render-path grep over the deleted scripts
  and first-person's `unbundled_refused`; first-person.sh, ui-screen.sh and play.sh are deleted.
- `MORK_SOFTWARE_RENDER=1`, no MORK_DISPLAY, `mise run harness -- run`: first-person (21 s; eight visits, each
  `shot: eyes ... session held`), ui-screen (4 s), ui-screen 10 (1.5 s) and shot (11 s) pass, each stamp ended
  and its verdict printed; `mise run shot` (27 s with the build) wrote visit.png, which shows a finished visit.
  ui-screen's server counts started 1, clean 0, declined 1, lost 0, as the definition says.
- Refusals, exit 2: `run ui-screen` with neither MORK_DISPLAY nor MORK_SOFTWARE_RENDER; `run play` with no
  DISPLAY ("a person's session opens a window on their display: DISPLAY is not set"). Play's by-eye check
  (`mise run run`: a window opens, quitting ends the server, a second run keeps the world and the trusted
  identity) is the owner's.
- check 7 s of 60, analysis 9 s of 60, `timeout 10m mise run test` passes: the suite 97 s of its 151 s budget
  (170 s wall with the build, loaded host, not judged).

Step 2 (local gpc21, unmeasured):
- Step 1's review (S1 to S3, N1 to N3) folded in `bcb53801`.
- Tests first, seen failing on the unchanged code: `the_evidence_run_definitions_match_their_specification`
  (pitch is not a frames run), `the_script_runs_are_a_closed_list_that_draws_exactly_when_a_part_draws`
  (pitch, walkers and action are still script entries), `xvfb_render_path_prints_the_harness_spelling`
  (exit 2, no such command), core's `the_harness_looks_for_the_stamp_by_its_name` (layout.rs has no
  `UNPACKED_STAMP`), and supervise's `a_drawn_run_without_a_display_is_refused_before_its_run_dir` for
  pitch, walkers and action (the harness's usage text, not the refusal).

- After the code: `harness run` passes pitch, walkers and action locally (MORK_SOFTWARE_RENDER=1, no
  MORK_DISPLAY, after `mise run build` compiled the sets' new idle timeout): 14 to 15 s each, the server ending
  2.1 s after the client's last write; `untimed gpu frames: 4 of 400`, `4 of 345` and `4 of 374`. Both outer
  builders of action are mid-strike in `quarter.png`.
- The branch's CI run 49638891526 (dispatched at 47b58710, which still had the scripts beside the runs), the
  Scenarios step running `mise run harness -- run pitch|walkers|action` and green: `untimed gpu frames:`
  pitch 4 of 121 (3.3 %), walkers 4 of 104 (3.8 %), action 4 of 91 (4.4 %), against the 5 % gate; first-person
  passes too. The run before it (49638341950) failed `mise run check` on a clippy `similar_names` in the
  drawn-list test, fixed in 47b58710; nothing else.
- action's kept shots of that run (`scripts/ci-shots.sh`): in `quarter.png` the left builder's arm is out
  ahead of him, over a placed block, and the right builder's hands are up at his face; in `profile-later.png`
  the right builder reaches forward with both arms to a placed red block while the left one holds his arm
  out; the middle player stands by in both: both builders are mid-strike, in differing phases, as the
  builds' differing beats ask (B-FAVMUAPB7MRZ6YTC).
- Then deleted: pitch.sh, walkers.sh, action.sh, frames.sh, `harness frames held` with its usage line and
  test, and env.sh's server_start, server_end, server_log_address, log_fresh, server_data, player_folder,
  player_join_seconds, player_join, window_fresh, window_client, display_in_use, display_mode,
  display_refresh_hz, gpu_power, xvfb_render_path, process_stop and assets_needed. `rg` (outside .work) finds
  no reference to them, and nothing in scripts/ or mise-tasks/ starts a server, a client or Xvfb
  (`rg` for Xvfb, mork-server, client-window, server_binary and client_binary finds only the build's, the
  bundle's and the identity helpers').

- After the deletions, locally (unmeasured, MORK_SOFTWARE_RENDER=1, no MORK_DISPLAY): `harness run` passes
  pitch (14 s), walkers (15 s), action (15 s), first-person (19 s), ui-screen (4 s), ui-screen 10 (2 s) and
  shot (6 s), and `mise run shot` passes. check 7 s of 60, analysis 7 s of 60, `timeout 10m mise run test`
  passes: the suite 95 s of its 151 s budget (measurement glue 8 s; not judged, a loaded host).
- The tip's CI run 49643314932 (headSha 4ecaa91a, the scripts and process layer deleted), green:
  `untimed gpu frames:` pitch 4 of 169 (2.4 %), walkers 4 of 149 (2.7 %), action 4 of 135 (3.0 %);
  first-person passes. Those, not the earlier run's, are the proof of the deletions.
- Step 2's review (S1 to S4, N1 to N5) and the seven dead record refs repointed in the follow-up commit.
- Owner risk: action's untimed share sits near the 5 % gate on CI runners (4 of 91 in one run; the gate fails
  below 80 frames), so a red there is an owner question about the run, not a gate to loosen.
- Merged to main: check, analysis and the suite (109 s of 151) green on the merged result; CI 49648133607 green on b493283a (its first linux attempt ran out of time installing system packages).
- Reference machine, judged deploy scenarios at e7f5c39498: passed, compared, not void, exit 0, 475 s; parts world 231 s, frame-unsynced 26 s, frame-players 34 s, frame-eyes 38 s, ui-screen 26 s all exit 0 (ui-screen through the bundle's release harness, its 1217 frames counted, others 0.6 % of CPU). Every budget held, worst taken: world.tick 68 %, burst 66 %, join 69 %, edit_drawn 75 %, gpu.p99 60 %, pump 17 %, frame.p99 28 %. Run 20261215T220120Z-scenarios recorded in the scenarios store. Logs: the deploy's logs folder, `U-KVRKVRRHHXUDVQ2B-e7f5c39498/scenarios`
- Reference machine, deploy shot at e7f5c39498: passed, not void, exit 0, 76 s; shot.stamp ended, visit-result OK, 'visit complete' in visit.png (1280x720, 14157 of 14157 chunks, 97 ticks heard, trusted key, link 0 dropped), 0.1 % other CPU. Logs: the deploy's logs folder, `U-KVRKVRRHHXUDVQ2B-e7f5c39498-0b1ec937/shot`
- Reference machine, deploy pitch, walkers, action, first-person at e7f5c39498 (bundle b99fa4fb), each exit 0 and passed on the reference display: pitch 86 s, untimed gpu frames 4 of 609; walkers 33 s, 4 of 589; action 36 s, 4 of 599 (builds applied 67, 59 breaks, edits applied 126; its quarter.png and profile-later.png show the right builder with hands at his face over the placed red block, the left one standing with his arm lowered or half raised: the owner's eye judges mid-strike); first-person 37 s, eight visits each 'shot: eyes ... session held' (digging 9 builds asked, placing 14). The untimed shares are 0.7 % against the 5 % gate, so action's CI risk does not show on the reference machine. Logs and shots: the deploy's logs folders, `U-KVRKVRRHHXUDVQ2B-e7f5c39498-b99fa4fb/{pitch,walkers,action,first-person}`

## Harvest
- [ ] decision: a stamped run of several processes names its GPU by its first visit's client log (D-V5L3RY3OGNJDL3DT's Consequences)
- [ ] decision: play is a harness command outside the run table, never offered by bundle-run (D-NBONQOCRU2UWE2FN amended)
- [ ] learning: a set's compiled content is only rebuilt by `mise run build`, so a run after a set edit needs it (the first local runs read the old idle timeout and ended 10 s after their client)
- [ ] decision: the evidence runs pitch, walkers and action take the frames runner's seating, stamp and gates (D-NBONQOCRU2UWE2FN's Consequences on the unstamped evidence goes)
- [ ] perf: no suite cost; measure-test loses its stand-in shell runs of ui-screen.sh and play.sh

## Log
- 2026-12-15 initialized
- 2026-12-15 designed: STATE criteria and DESIGN.md (two steps, one merge)
- 2026-12-15 design review 1 (revise: 2 Must, 8 Should, 3 Nit) applied; the seven defaults decided as reviewed
- 2026-12-15 phase initialize → execute
- 2026-12-15 step 1 coded: visit runner (first-person, ui-screen, shot), play, shared run/common.rs, callers moved, three scripts deleted
- 2026-12-15 step 1 reviewed (go on, no Must); its Shoulds and Nits folded into step 2's first commit
- 2026-12-15 step 2 coded: pitch, walkers and action on the frames runner, seen green on CI before frames.sh, the three scripts, `frames held` and env.sh's process layer went
