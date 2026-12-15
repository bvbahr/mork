# Design

## Problem
Six scripts still start servers, clients and windows from the shell (pitch.sh, walkers.sh, action.sh,
first-person.sh, ui-screen.sh, play.sh), through frames.sh and env.sh's process layer. They are the second way
a process opens that the slice set out to end (Q8): every fix to how a run starts, waits, is guarded or ends
must be made twice while they live. Three backlog items follow from them: action.sh seats its players its own
way (B-FAVMUAPB7MRZ6YTC); the drawn evidence keeps no stamp, so the software-renderer check never sees it
(B-HYBVQ3IN6YLZISO6); and the drawn flag of a script run has no check (B-4KMG5G4TFWBF2BCX).

## Is the split sound?
Two steps, cut so that each leaves every run reachable and deletes all it moved:
- **Step 1, the stamped visits** (first-person, ui-screen, shot, play). After it, the shell's process layer
  still has users (frames.sh's seating and shooting, pitch.sh's server), so env.sh is untouched, and frames.sh
  only loses ui-screen.sh as a reader.
- **Step 2, the seated evidence and the deletions** (pitch, walkers, action). It moves the last users of
  frames.sh and env.sh's process layer, so both go in the same step.

The other order (seated evidence first) would leave frames.sh with only the two constants ui-screen.sh reads
for a step. One merge for both steps, as S7b did; step 1 can merge alone if the lead wants an earlier merge,
since it is consistent by itself (Q8).

## Approach

### pitch, walkers and action: the frames runner (step 2)
Each becomes a `Run::frames` entry with a `FrameRun` like doll-grounded's: its own set, `Ticks(300)`,
viewpoints, synced, no arguments, and its seats as the scripts give them, in their join order:
- pitch: `--pitch 0.2`, `--pitch 0`, `--pitch -0.2`;
- walkers: none (idle); `--hold right,turn-left --pace 0.3`; `--hold forward,turn-left --pace 0.3`;
  `--hold back,turn-right --pace 0.3`; `--hold jump`; `--hold forward,turn-left`;
- action: `--break-every 7 --place-every 11`; `--pitch 0`; `--place-every 7 --break-every 10`.

Why the frames runner and not a runner of their own: they are one long visit each, with seats, viewpoints and
a held-session check, which is exactly what it does; Q6 chose it. Consequences:
- **One seating mechanism.** Every seat joins through `Player::join` with `SEATED_TICKS` and is checked
  still playing after the shot, so action's 4500 ticks and its own liveness check go (B-FAVMUAPB7MRZ6YTC).
  A seat that runs until stopped is the frames runner's rule; a builder building longer than before
  changes nothing the shots see, as the visit is the same 300 ticks.
- **The frames judge and gate apply** (Q6, B-HYBVQ3IN6YLZISO6): a stamp, the verdict (never void, as they
  measure nothing), the refusal of a software renderer on a named display, and the frames gates.
  `check_held` replaces `harness frames held`. The scripts' echoed `shot: viewpoint` lines and their
  "shots in" line go, as doll-grounded prints neither: the stamp and the viewpoints folder say where the
  shots are.
- **Short idle timeout.** The pitch, walkers and action sets take doll-grounded's `idle_timeout_ms: 2000`
  with its comment: the runner stops its seats once the shot is taken, and the server otherwise waits the
  shipped while (about 10 s) to count them lost before the run can end.
- **Names.** Seat logs become the runner's `<run>-seat-<n>.log` (pitch-up.log is pitch-seat-1.log); the shot,
  `<run>.png` and `<run>-viewpoints/` keep the names they had. The sets' headers name `harness run <run>`
  and the seats' table in run/frame_run.rs instead of the scripts (walkers' seats are D-CASPI7AZT5UZOQAZ's).

### first-person, ui-screen and shot: the visit runner (step 1)
A new runner beside the frames runner, for a stamped run of one or more visits, each a server of its own and
one windowed client, judged by the run's own checks and not the frames gates. Why not the frames runner:
first-person's visits are 50 to 60 ticks, where start-up frames alone break the untimed-frame share (Q6); ui-screen
never joins a world, so there are no marks or viewpoints to gate; the shot is a plain visit. Why not three
bodies: the order (server, client, finish within its guard, end the server, keep the failure for after the
verdict) is the same for all three and is what S7b's reviews found easy to get wrong.

Shape (names are the coder's):
- The run table gains `How::Visits(&VisitRun)` beside `How::Frames`, and `run/mod.rs` dispatches it as it does
  frames entries. A `VisitRun` holds its set for the server and the client, its visits (name, ticks, client
  arguments), the words it takes, and its check.
- What both runners do alike moves out of run/frame_run.rs into one module they share, unchanged in
  behaviour, so the order S7b's reviews corrected lives once:
  - `Failure`: the body's messages are kept, told only after the verdict, and never for a void run,
    including one whose stamp cannot be ended;
  - `report_err` and `exit_status_code`;
  - the client's finish: a guard that runs out is exit 124 with its message, as today;
  - preflight's common part: the display refusal (exit 2, before `run_dir` exists) and the unpacked-assets
    check, by `layout::UNPACKED_STAMP` (M1 below). Each runner adds its own part: content timings and guards.
- The body runs under `gate::run_stamped`, preflight first.
- The judge prints the stamp and says the verdict (`verdict::run_verdict_for`, void before fail). A body that
  failed then has its kept failure told and the run ends with the body's status: the check runs only when
  the body succeeded, since after a failed start the client log is empty or an earlier run's, and a check on
  it would add a second, false failure (the frames judge returns the client status before any gate for the
  same reason). A check reads the client log with the strict `ClientReport::read`; every log it reads is the
  client's alone (each server logs to its own file), so no other process's line can break it.
- Every guard comes from compiled content plus `GUARD_MARGIN` (Q4), through `guards.rs`.

Per run:
- **first-person**: eight visits on the first-person set, in first-person.sh's order and arguments (ahead,
  down, steepest, airborne, walking, running, digging, placing), each with `--eyes
  <run_dir>/first-person/<visit>.png` and `--shot first-person-<visit>-window.png`, logging to
  `first-person-<visit>.log`, its server to `first-person-<visit>-server.log`. The visits run one at a time, and
  the run stops at the first that fails, as first-person.sh does. The stamp's one client log (the gate takes
  one) is the first visit's: all eight draw on the same display with the same binary, so its `gpu` line names
  what drew the run, and its render path is the run's. The check: each visit's report has an eyes shot taken
  while its session held (`frames::check_held` with eyes), naming the visit that did not; then each eyes line
  and where the shots are. Guards: each visit's is the frames runner's own guard of an eyes visit of its ticks
  (`compute_guards` and the visit span, moved into guards.rs if the visit runner cannot reach them where they
  are), not a new formula. The eight servers each start as they do today, which is no new server.
- **ui-screen** `[frames]`, 600 by default; a word that is not a count, or 0, is refused with exit 2, as
  `ticks_of` refuses: a hold of no frames measures nothing. A server on skewed with one session, the client on
  base with the default assets and `--ui-clicks trust,quit --ui-hold <frames>`, logging to
  `ui-screen-client.log` and `ui-screen-server.log` under `ui-screen.stamp`, the names the scenarios judge reads.
  - In the body, as window_ui's declined phase does: the server is ended with
    `Sessions { started: 1, clean: 0, declined: 1, lost: 0 }`, counts the coder confirms against a real run
    before writing them down.
  - The check: a `declined: ` and a `ui: the player quit` line; the strict report has the `ui` block's frozen
    memory and the frame, ui and ui-script timings; it prints those lines and any display line, as the script
    did. The display line stays optional, as ui-screen.sh keeps it: the scenarios judge, not this check, is
    what reads it.
  - Guard: one join attempt plus the frames held on each screen its clicks hold on, at the slowest refresh the
    run expects; that rate becomes a named constant in guards.rs, 30 Hz as ui-screen.sh assumed, replacing the
    literal 120 s base (a 1 s frame, `SLOWEST_DRAWN_FRAME`, would put the default run's guard near 20 minutes).
  - The 600 default is the standing visit's (`STANDING`), as frames.sh's `frames_standing_ticks` was.
- **shot** `[png]`, `$MORK_OUT/shots/visit.png` by default: one visit on base, `--ui-clicks trust --shot <png>`,
  with the content's own visit length. Preflight makes the PNG's folder, before the stamp begins, as
  play.sh does. Its files become `shot-client.log`, `shot-server.log` and `shot.stamp`: a harness run's files
  carry its run's name, nothing reads `play.*`, and `trial::hold` checks every stamp in the folder by any
  name. The check: it prints the client log and says where the shot is (the client's exit and the server's
  end are the body's).

### play (step 1)
`mise run run` runs `harness run play`. It is dispatched as window-play is, outside the run table, since it
is a person's session: never offered by bundle-run, never stamped, measuring nothing. Mechanism:
- with `DISPLAY` unset it is refused with exit 2 before the server starts: there is no screen to play on;
- the server on base, one session, logging to `play-server.log`, its data in `<run_dir>/play-server-data`,
  kept (`DataDir::Provided`);
- the window client on the display of the person's shell, not `MORK_DISPLAY` (which names the measuring
  display), with no wake and no Xvfb, logging to `play-client.log` as every window client logs to a file;
  its player folder `<run_dir>/play-player` is kept, not emptied, so the world and the identity the player
  trusted carry from one play to the next;
- the client unguarded while the person plays; once it quits, the server ends within its idle timeout plus
  the margin, counted from then; a server still running at that guard fails the command with its log
  printed, where play.sh waited for it forever;
- HUP, INT and TERM end and reap both (Q7).

This needs three small additions to the shared starters, so that a window still opens one way:
- `DisplayTarget::Inherited`, the display of the harness's own environment;
- `WindowOptions.player: PlayerFolder::{Fresh, Kept(PathBuf)}`: `Fresh` is today's folder beside the log,
  emptied at start (window.rs's `player_folder(log)`), `Kept` a folder the caller names and the start leaves
  alone;
- a server end whose guard runs from the moment it is asked.

### What env.sh keeps, and why (step 2)
Deleted: server_start, server_end, server_log_address, log_fresh, server_data, player_folder,
player_join_seconds, player_join, window_fresh, window_client, display_in_use, display_mode,
display_refresh_hz, gpu_power, xvfb_render_path, process_stop, and assets_needed (its callers, frames.sh and
ui-screen.sh, both go). Kept, each for the users rg finds:
- paths, checkout_key, the store and dependency helpers, variant_dir, build_lock: the build's;
- `harness`: every script's way into the harness;
- client_binary, other_digest_client_binary, server_binary, client_identity, server_identity, wine_runner,
  variant_runner: build.sh, bundle.sh, windows-stage.sh, unit-test.sh, ui-test.sh and the layout agreement test;
- world_identity: build.sh, bundle.sh, world.sh and measure-test.sh;
- content_dir, assets_unpack: the build's and the content tools';
- display_needed: bundle-run.sh's, scenarios.sh's and trial.sh's refusal before their first part waits;
- kill_tree: bundle-run.sh's process tree, until step 3 of the language plan;
- on_exit, stop_on_exit, remove_on_exit: measure-test, prune-builds-test, sizes, lint-c and lint-shell;
- libtest_lines: world.sh and measure-test.sh;
- quote: deploy.sh, suite-measure, wall-check, wall-check-test and prune-builds-test;
- remote: deploy.sh; remote_run and strip_cr: deploy.sh and suite-measure.

Follow-ons of the deletions:
- test.sh's suite stamp asks the harness for Xvfb's render path (`harness xvfb-render-path`, printing
  `window::XVFB_RENDER_PATH`), so the one spelling stays in the harness.
- checkout.rs's layout agreement drops its `player_folder` line: `Layout::player_folder` is the one home.
- The unpacked-assets name: the harness may not depend on core (tools/harness/Cargo.toml), so the check stays
  in core and turns round. layout.rs gains `pub const UNPACKED_STAMP`, which both runners' preflight use in
  place of frame_run.rs's inline `".unpacked"`, which nothing checks today; core's
  `the_scripts_look_for_the_stamp_by_its_name` becomes `the_harness_looks_for_the_stamp_by_its_name`,
  reading tools/harness/src/layout.rs with `include_str!` and asserting `STAMP_FILE`'s spelling there. The
  PILLARS.md Agreements row for the asset stamp names the harness instead of env.sh.
- `frames::dispatch`, `harness frames held`, its usage line (main.rs:162) and `check_frames_dispatch` go.
- Comments that name what goes name what is: window.rs's (display_in_use, display_mode, display_refresh_hz,
  gpu_power), process.rs:206 (`log_fresh`), server.rs:14 (`server_log_address`), layout.rs:109
  (`player_folder`), frames.rs:6's header, scenarios.sh:12 (gpu_power), budget.sh:9 and :118-126,
  measure-test.sh:8 and its header, and the content headers of skewed, pitch, walkers, action and
  first-person.

### The drawn list (step 2, B-4KMG5G4TFWBF2BCX)
After S8 every window opens through a table entry: frames and visits entries draw by construction, and the
script entries left are glue over parts (scenarios, scenario-world, world, the trials, and client-test, which
draws nothing). A runs.rs unit test holds three things:
- the `How::Script` entries are exactly scenarios, scenario-world, world, client-test and the trials, so a new
  drawing script added as a plain script entry fails it until it is classified;
- each of those has its drawn flag derived from its parts, the scenarios' `Part::drawn` and the trial rungs'
  runs, so a part that starts drawing cannot leave its parent off the list;
- every frames and visits entry is drawn.

### Callers
- bundle-run.sh: pitch, walkers, action, first-person and ui-screen take the harness arm
  (`script=""; set -- run "$run" "$@"`), the evidence with `no_arguments`; shot keeps `no_arguments` and runs
  `run shot`, whose default path is the one bundle-run passed.
- scenarios.sh: ui-screen joins the parts it runs through `harness run`.
- ci.yml: the Scenarios step runs the four evidence runs through `mise run harness -- run`; its comment
  changes only where it names scripts.
- mise-tasks/shot and run call the harness.
- budget.sh's, scenarios.sh's, measure-test.sh's header and trial/plan.rs's comments that name the deleted
  scripts name the runs.

## Tests (written first and seen to fail, unless marked)
Unit:
1. `the_evidence_run_definitions_match_their_specification` (frame_run.rs, step 2): pitch, walkers and action's
   set, length, shots, sync and seats, beside the existing spelled tables.
2. `the_visit_run_definitions_match_their_specification` (step 1): first-person's eight visits and their
   arguments, ui-screen's and shot's sets, clicks and words.
3. `visit_run_words_resolve_or_refuse` (step 1): `ui-screen`, `ui-screen 10`, `ui-screen ten` and `ui-screen 0`
   (exit 2 with its usage), `shot`, `shot <png>`, `first-person x` (exit 2).
4. `a_ui_screen_guard_grows_with_its_held_frames_at_the_slowest_refresh` and
   `a_first_person_visit_is_guarded_as_the_frames_runner_guards_an_eyes_visit` (step 1): the same figures as
   `compute_guards` for an eyes visit of those ticks.
5. `the_ui_screen_check_wants_its_declined_join_its_quit_and_its_reported_lines` (step 1): a log missing each in
   turn fails naming it; a known line that does not read fails (the strict reader); a log without a display line
   passes; a whole log passes.
6. `the_first_person_check_names_the_visit_that_shot_no_held_eyes` (step 1).
7. `a_failed_visit_body_is_told_after_the_verdict_and_never_checked` (step 1): the judge, given a failed body and
   a stale client log, says the verdict, tells the kept failure, returns the body's status and prints no check
   line; given a void verdict, tells nothing.
8. `play_keeps_its_world_its_player_and_the_persons_display` (step 1): the server's provided data folder, the
   client's command with the kept player folder (`PlayerFolder::Kept`, not emptied), and the inherited display;
   with `DISPLAY` unset, refused with exit 2 before anything starts.
9. `a_server_end_asked_late_is_guarded_from_then` (server.rs, step 1).
10. `the_script_runs_are_a_closed_list_that_draws_exactly_when_a_part_draws` (runs.rs, step 2): the three
    assertions of the drawn list above.
11. `the_harness_looks_for_the_stamp_by_its_name` (core/src/actors/stamp.rs, step 2): replaces
    `the_scripts_look_for_the_stamp_by_its_name`, over layout.rs's `UNPACKED_STAMP`.
12. `xvfb_render_path_prints_the_harness_spelling` (main.rs, step 2).

Integration, in `tests/supervise.rs`, on stand-ins (no Xvfb, no sleeps, no server of servers.txt); the
measured ones under an external `flock`, a stand-in xset, xrandr and sys tree, and `TEST_OTHERS_PERCENT`
lifted, as S7b's are; a void comes from the firmware power profile, deterministically:
13. `a_drawn_run_without_a_display_is_refused_before_its_run_dir` (step 1 for shot, ui-screen, first-person;
    step 2 adds pitch, walkers, action): replaces measure-test's play.sh refusal and `unbundled_refused` of the
    four evidence scripts.
14. `a_shot_whose_display_does_not_wake_fails_after_its_verdict` (counted; stamp ended, no GPU named).
15. `a_void_shot_whose_server_does_not_start_tells_nothing_of_it`.
16. `a_ui_screen_whose_server_does_not_start_fails_with_its_stamp_ended_headless`, despite a stale client log
    naming a GPU, and prints no check line.
17. `a_void_ui_screen_whose_display_does_not_wake_tells_nothing_of_it`.
    14 to 17 replace measure-test's four `started` cases one for one.
18. `a_first_person_visit_whose_server_does_not_start_fails_with_its_stamp_ended` (software, unmeasured): no
    later visit starts and no check line is printed.
19. `play_with_a_server_that_does_not_start_says_why_with_its_log`.

Existing tests that change: measure-test.sh loses the render-path grep over ui-screen.sh and play.sh, the
play.sh refusal, `unbundled_refused` of the four evidence scripts (scenarios and trial-view stay), and the
`started` block with its stand-in harness; the bundled refusal loop over frame, shot and pitch stays and now
reaches the harness through bundle-run. checkout.rs's layout test drops `player_folder`. main.rs's
`check_frames_dispatch` goes. runs.rs's measure test keeps its pitch and shot rows.

## Local runs and the reference machine
On the build host, with `MORK_SOFTWARE_RENDER=1` and no `MORK_DISPLAY` (unmeasured): each moved run once by
`harness run`, ui-screen at its default and at 10, and a `mise run shot`. ui-screen's first real run confirms
its session counts.

Step 2's first act is the three seated evidence runs on the frames runner, before any deletion: locally, then
in the branch's CI run, whose Scenarios step draws them on slower runners than the build host, so a local pass
proves little of the untimed-frame share. Their three `untimed gpu frames:` lines are read there and kept in
Evidence. A frames gate they fail is an owner question, not a gate to loosen. action's shots in CI's kept shots
are looked at for both builders mid-strike, as B-FAVMUAPB7MRZ6YTC asks.

On the reference machine: a judged `mise run deploy <unit> scenarios` (ui-screen is a part), a deployed shot,
and the four evidence runs through deploy on its display, where the interval gates and the software-renderer
refusal apply. `mise run run` is the owner's to look at on a desktop.

## Suite cost
None added: the new integration tests are stand-in processes that end in milliseconds, and no server test is
added. measure-test.sh loses its stand-in runs of ui-screen.sh and play.sh. CI's Scenarios step should
shorten by the seats' idle wait (three runs, about 8 s each).

## Alternatives considered
- **first-person on the frames runner with eight visits**: one runner, but the frames gates would fail its
  short visits on start-up frames, and a flag to skip them is a second judge inside the first (Q6 rejected it).
- **One body per run for first-person, ui-screen and the shot**: no new type, but three copies of the order
  S7b's reviews corrected twice.
- **play as a table entry**: bundle-run.sh would offer an interactive session on a measuring host.
- **Step 1 the seated evidence**: leaves frames.sh as two constants for a step.
- **A run-level client log for first-person** (the eight appended): one more file and a copy step to name a
  GPU the first visit's log already names.

## Risks
- **The frames gates on pitch, walkers and action.** They never ran under them. doll-grounded is the same shape
  and passes in CI and on the reference machine, but action's strikes and walkers' movement put more work in
  the frames, and CI already records the doll close up at 2.4 % untimed against the 5 % gate. Shown first in
  step 2's local runs and the branch's CI run; step 1 stays mergeable alone so a failure here does not hold it.
- **ui-screen's guard** rests on an assumed slowest refresh; under a software renderer the UI screen is cheap,
  and the guard only bounds a hang.
- **play's inherited display** is the one window the harness does not wake or check; it is never measured.
- **Seat log names change** for anyone reading pitch-up.log by hand; nothing in the tree does.
- **first-person's stamp names its GPU from the first visit only**: a run whose first visit fails before its
  client starts is stamped as drawing nothing, which is true of what it did and fails it anyway.

## Decided defaults (reviewed; the owner may overturn any, none blocks)
Design review 1 agreed with each default; they are decided, and listed in STATE.md as owner items.
1. play's command: `harness run play`, dispatched outside the run table as window-play is. (Else `harness play`.)
2. The shot's files renamed from `play.*` to `shot.*`. (Else kept.)
3. Seat logs numbered by the frames runner; the seats' arguments are already in the table. (Else seats gain
   names in `FrameRun`.)
4. first-person's stamp from the first visit's log; a failed first visit reports its own failure, not a check
   on a stale log. (Else a run-level client log.)
5. test.sh's render path from `harness xvfb-render-path`; test.sh is its only user. (Else `stamp-end` takes a
   word for Xvfb.)
6. ui-screen's slowest refresh 30 Hz, as today, a named constant in guards.rs. (Else a slower one.)
7. One merge for both steps, with step 1 kept mergeable alone, so a frames-gate failure in step 2 does not
   hold it.

## Records to repoint (the lead, on main; PLAN.md's S8 row and what grep found beyond it)
D-V5L3RY3OGNJDL3DT (env.sh#server_start, #window_fresh), D-NBONQOCRU2UWE2FN (play.sh; its Consequences
sentence on the unstamped evidence, per Q6), D-ZPKOLVF6FK4D3ZIK (play.sh), D-CASPI7AZT5UZOQAZ (walkers.sh and its
read_if), L-7JCOVNHRXLVOQIBP (play.sh), L-PSOF5UMZYB7BAXGD (server_start, frames_seat), L-HIBYQSNT77ESV437 (env
half), L-5VA4VG3NYQBTN3RW (content_dir, which stays), B-FAVMUAPB7MRZ6YTC, B-HYBVQ3IN6YLZISO6 and B-4KMG5G4TFWBF2BCX
(met); PILLARS.md's asset-stamp Agreements row; build.sh's comments; the content headers of first-person, pitch,
walkers, action and skewed. L-VDNLPTZCRP72K4DI (no shot shows the crosshair) is cited where the shot and the
evidence runs' client arguments are defined, if it names a script.

## Critical files
tools/harness/src/runs.rs, run/mod.rs, run/frame_run.rs, run/gate.rs, run/guards.rs, the new visit runner,
server.rs, window.rs, process.rs, frames.rs, layout.rs, main.rs, tests/supervise.rs, tests/checkout.rs;
core/src/actors/stamp.rs; scripts/env.sh, bundle-run.sh, scenarios.sh, budget.sh, test.sh, measure-test.sh;
mise-tasks/shot, run; .github/workflows/ci.yml; content/sets/{pitch,walkers,action,first-person,skewed}.content.ts.
