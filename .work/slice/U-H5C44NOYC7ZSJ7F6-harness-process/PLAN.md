# Plan

Harness step 2 (task/harness-language's DESIGN.md, Migration 2; `dp dig U-TVC5SXMRLGBEEUFG`): env.sh's process
layer becomes the harness's supervisor, and every script that uses it moves with it. Read at 3298c05b, revised
after the plan review at d07ff4d7. Owner rulings (`## The owner's calls`, Q1–Q8): Rust run table (Q1),
`mise-tasks/harness` (Q2), run lists moved at S6 (Q3), guards from content plus one margin (Q4), harness build
ceiling judged on the measuring host (Q5), drawing evidence runs stamped and gated (Q6), signal-ended runs
unjudged (Q7), step-by-step merges S1–S9 (Q8).

## What moves, as the tree is today

The design's list predates several scripts; this is the list at d07ff4d7, each a step below or named as staying.

| Moves | Users of env.sh's process layer (server_start, server_end, player_join, log_fresh, server_log_address, window_client, window_close, window_fresh, display_*, gpu_power, process_stop) |
|---|---|
| S1 | client-test.sh (its own start_server, stop_server, `pkill -P`, its EXIT trap; wine_path) |
| S3 | window-smoke.sh, window-play.sh (its `sed` read of client.json and server.json, its `harness profile` call) |
| S4 | window-ui.sh (its own serve, ended, fail, EXIT trap) |
| S5, S7 | frames.sh and every frames_run user: frame.sh, frame-unsynced.sh, frame-players.sh (ten runs), crowd.sh, dig.sh, doll-grounded.sh, glow.sh (ten runs), sky.sh (four), darkened.sh (two), coarse-look.sh (two) |
| S8 | pitch.sh, walkers.sh, action.sh (frames_shoot, frames_seat), first-person.sh, ui-screen.sh, play.sh (the shot and `mise run run`) |

Stays shell (glue that runs things in a line, D-SW75FPCZYXXXX77O): scenarios.sh, world.sh, trial.sh, test.sh,
deploy.sh, bundle.sh, unit-test.sh, ui-test.sh, budget.sh's step runner and fd 9 wrappers, env.sh's paths, its
wine_runner and variant_runner (unit-test.sh and ui-test.sh run the windows variant through them), and
display_needed (bundle-run.sh, scenarios.sh and trial.sh refuse through it before their first part, until step 3).
bundle-run.sh stays until step 3 (B-4O4VMLQQ3L2N3C5S); each step here edits its case table so every run keeps its
name and its arguments. kill_tree stays with it. scenarios, scenario-world, world and the trials stay shell runs.

## Rules every step keeps

- One coder run and one review; the merge stands alone with CI green (linux, windows, windows-run) and deletes
  the shell it replaces.
- Evidence: the suite's step lines from a local unmeasured run before and after for the steps it touches, and
  check's and analysis's totals before and after.
- Every caller of what it deletes is edited in the same merge: bundle-run.sh's cases, test.sh, scenarios.sh,
  ci.yml, mise-tasks, measure-test.sh's cases, the harness's own tests, and code and content comments. Before
  review the coder runs `rg` for each deleted script and function over the whole tree, .work included, and lists
  what remains: records go to the lead to repoint (Records, below), open units' documents to their owners;
  dated review files are history and stay.
- A moved run's arguments stay as bundle-run.sh takes them today: `frame [ticks [set]]`,
  `frame-unsynced [ticks|set]`, `crowd [actors]`, `dig [ticks]` (and its `builds:` line), `ui-screen [frames]`,
  `shot [path]`; every other bundle-run.sh run refuses arguments. The harness's `run client-test` takes its
  variant (`linux`, `asan`, `windows`) for test.sh; bundle-run.sh's `client-test` takes none and runs `linux`.
- Guards (hang deadlines) are derived from content plus one named margin (Q4), in every step from S2 on that moves
  a process with a guard; a moved run then carries no literal guard. S1 alone keeps client-test.sh's guards as they
  are, so its port stays a one-to-one diff, and S2 replaces them.
- The supervisor's waits poll their child (`try_wait`, or `waitpid` with WNOHANG) with the deadline and the
  signal flag, as std's blocking `wait` retries an interrupted call and would not see a signal. Children are
  spawned from the main thread, as the parent-death signal fires when the spawning thread ends. Every
  supervised run adopts orphans (`sys::adopt_orphans`) and reaps every child, grandchildren that wine or Xvfb
  leave included, before it ends (and a stamped run before its stamp ends), so their CPU counts as the run's
  own, in the suite's stamp as in a run's, not as other processes'.
- Check stays within 60 s with the crate growing: the harness's new integration tests share one test binary
  (L-N4C5LEJ6XSARLJVV), every wall read in a test carries its `// wall: guard` or `// wall: pace` mark, and the
  signal and start-failure tests synchronize over FIFOs with short grace overrides, as tests/supervise.rs does,
  never on second-scale sleeps.

## Steps

Order and parallelism: S1 and S6 first, in parallel; they share main.rs's USAGE, bundle-run.sh and
measure-test.sh (different cases), so the second to merge rebases. Then S2 and S3 in parallel, then S4 and S5 in
parallel, then S7, then S8, then S9.

- [x] **S1. The supervisor, and client-test on it.** Merged as `693596ec`.
  - Moves: scripts/client-test.sh, whole, behaviour unchanged (same sets, same scenarios), so the port is diffable.
  - Adds to the harness:
    - `sys`: kill of a process group, a `sigaction` for HUP, INT and TERM that sets a flag the waits check, and
      `PR_SET_PDEATHSIG` in the child before exec (each with its SAFETY reason, as sys.rs already holds).
    - `process`: one type that starts a child in a group of its own and owns it, ending and reaping the group on
      drop, on a panic and on a caught signal, with a deadline in place of `timeout`.
    - One wait for a log line with a deadline that stops at once when its process ends first, and on failure
      says what the log held (CR-stripped, for wine).
    - A log emptied before its process starts (log_fresh's rule), and a server's data folder removed with it.
    - `server`: one start (variant, content set, sessions, address, data, guard) that returns the address from
      the `listening` line, one end that checks the `sessions:` line, and one headless player join.
    - The wine runner for the windows variant, the same command line as env.sh's wine_runner, held to it by the
      layout test below.
    - `harness run client-test <linux|asan|windows>` (Q1, Q2).
  - Adds mise-tasks/harness (Q2), mode 100755, which sources env.sh and calls its `harness`, with no
    `depends = ["build"]` so CI's Scenarios step reuses the Test step's build.
  - Paths: env.sh's `harness` hands the harness the folders it has already resolved (MORK_OUT, CARGO_TARGET_DIR,
    MORK_RUN_DIR) along with MORK_ROOT, so the layout's derivation keeps one home (env.sh) and a bundle, which
    sets MORK_OUT and unsets CARGO_TARGET_DIR, reaches its own binaries. A checkout test (checkout.rs) holds what
    the harness reads under them (the variants' binaries, the compiled content, the wine runner, and the `-data`
    and `-player` suffixes deploy.sh and trial.sh leave out of fetched logs) to env.sh's, with an Agreements row
    in PILLARS.md.
  - Proved by:
    - unit tests of the line wait (a line already there, one that comes late, never, a process that ended first);
    - an integration test in the manner of tests/supervise.rs: the harness over a stand-in that leaves a
      grandchild, signalled mid-run with each of HUP, INT and TERM, leaves nothing running, exits 128+n, and
      writes no verdict;
    - a start that fails says why, with the log;
    - the suite's "client linux" and "client asan" steps, and `MORK_WINE=1` locally for the windows variant and
      unit-test.sh's and ui-test.sh's windows runs, in Evidence (CI runs no wine client-test);
    - measure-test.sh's deploy cases (`deployed_with`), which deploy client-test to a stand-in bundle: its
      stand-in harness answers `run client-test` itself (writes the run's log, exits TEST_DEPLOY_STATUS) and
      forwards every other call to this checkout's harness, as its client-test.sh stand-in did.
    - The harness's own tests start no real server (stand-ins only), so server/tests/servers.txt is untouched and
      the real binaries are proved by the suite's scenario steps.
  - Guards: client-test.sh's as they are (60 s, and 180 s for the `full` server), as named constants beside the
    port; S2 replaces them per Q4.
  - Measures, per Q5: the harness's cold and warm dev build and its release build on the measuring host, as the
    baseline the slice is judged against at S9. It is taken on S1's base commit, before S1's additions, so the
    crate's growth before the slice is told apart from the slice's; under the measuring checkout's
    suite-measure lock, so it races no measured run; into a target folder outside the checkout that is removed
    afterwards, so the checkout stays clean for suite-measure.
  - Deletes: scripts/client-test.sh and env.sh's wine_path, its only user's.
  - Edits: test.sh's client steps, bundle-run.sh's `client-test` case, PILLARS.md's Agreements rows that name
    client-test.sh, server/tests/support/mod.rs's comment.
  - Suite time: low. Two undrawn steps of about 7 s each, whose time is the server's and the clients'. The line
    wait polls finer than the shell's 0.1 s, so they should not grow. CI's 105 s hold covers them.

- [x] **S2. client-test's sessions on test content, its guards from content (the rest of B-MAD5VM4UTP2MHXDP).**
  Merged as `5cf96686` (closed `c02637d1`).
  - Moves: nothing more; it changes what S1 ported.
  - Scenarios: each scenario names its set at the start. Those about how a session starts and ends run on `test`
    or an overlay of it (D-AMIDXHPWYNKEHYTE). Those that check the base world stay on base, with the reason beside
    them. The overlays it needs are written as overlays of test (short view distance, one seat, a short idle
    timeout); test-skewed is there already. short-view-distance's header names each of its users that stays
    (windows-stage.sh and CI's windows-run among them), so no later cleanup deletes it from under them.
  - Guards: per Q4, every client and server process in client-test, the background `full` server that spans the
    scenarios after it included.
  - Proved by: the client steps green on linux and asan, and `MORK_WINE=1` locally (the windows-only APPDATA
    visit changes content here); content.sh compiles the overlays; base-only overlays that no longer have a user
    are deleted, or kept with the user named.
  - Deletes: the base overlays only client-test used, if any (one-seat, scenario: checked at the step).
  - Suite time: low, likely down: test content is smaller than base, so joins and visits fill sooner.

- [x] **S3. The windowed client, and window-smoke and window-play on it.** Merged as `3d2d8195` (closed `69e2a060`).
  - Moves: scripts/window-smoke.sh and scripts/window-play.sh.
  - Adds `window` to the harness:
    - Xvfb started with `-displayfd` on a pipe the harness reads, waited for and reaped by the supervisor (9da745b's
      lesson, now by ownership);
    - MORK_DISPLAY woken with `xset`, and refused while asleep;
    - the render path; the display mode and refresh from `xrandr` (display_in_use, display_mode,
      display_refresh_hz) and the client's `display:` line;
    - the `gpus at launch:` line (gpu_power);
    - the close by `window-close`; the no-assets working folder.
  - Reads: window-play's ticks and tick rate are read from the compiled set's JSON with serde_json, not `sed`, and
    its profile through profile.rs in-process.
  - Guards: per Q4; window-play's client stays for its hold, which its guard counts.
  - Proved by:
    - unit tests of the xrandr and display-line readers and of the render path's text;
    - the suite's "window without assets" and "window play" drawn steps green;
    - window-smoke's client log read through trial/logs.rs's reader, which S5 widens to the one report reader.
  - Deletes: window-smoke.sh, window-play.sh, and env.sh's window_close (their two were its only users).
  - Edits: PILLARS.md's Agreements row (capi's profile ↔ the harness's, proved by window-play).
  - Suite time: low. 14 s and 4 s of drawn steps; their waits on shot lines and the playable mark poll finer;
    window-play's hold is the content's ticks, unchanged.

- [x] **S4. window-ui on the harness.** Merged as `556e4160` (closed `198fa75f`).
  - Moves: scripts/window-ui.sh (its serve, ended and fail become S1's server start and end and S3's window).
  - Guards: per Q4, the `changed` server that serves three windowed clients in turn on one session included.
  - Proved by: the "window ui" drawn step green, every shot it checks present; L-G43VZPUGZADF4NJD and
    L-BYCWSZLDV5GKW3NJ's points kept.
  - Deletes: window-ui.sh.
  - Closes: B-T3TEPUFKCBJGZE7B by construction, as every suite step now reaps the servers it ends.
  - Suite time: low to medium. At 31 s it is the suite's longest scripted step and is serial visits; the port
    keeps them serial. A parallel split is a backlog candidate, not this step (Harvest).

- [x] **S5. The frame runs' judgement in the harness.** Merged as `a45f0812` (closed `7065d1bc`).
  - Moves the judgement first and the supervision after, as step 1 did with the stamp, so each step stays one
    coder run.
  - Moves: frames.sh's frames_judge's window reasons, frames_gates, frames_held, frames_checked,
    frames_unsynced_gates and frames_p50, with their constants (the lines a run reports, the untimed and interval
    limits, the present allowance), and frames_reported_on_work's `timing worker-job [` row (task/predict-build-measure),
    which is how a work run shows its overlay jobs were charged.
  - Adds: one reader of the client's report lines, shared with trial/logs.rs and timing.rs, so the crate keeps one
    parser of the format, and a subcommand frames.sh's frames_judge calls (`harness frames judge …`) until S7
    removes its caller.
  - Proved by: measure-test.sh's frames_judged cases and frames_unsynced_gates cases become unit tests, mapped one
    by one in Evidence (as step 1 mapped stamp-test's); window-smoke's client log read through the one reader, its
    `memory … frozen:`, `untimed gpu frames:`, `shot:` and `display:` lines included, which holds client/src's
    report lines and the reader together, with an Agreements row in PILLARS.md; `capi/src/walk_report.rs`'s
    `builds_report_line_matches_frames_judge` (which sources `scripts/frames.sh` through `bash -euc`) and its
    matching `PILLARS.md` Agreements row repointed to the harness's report reader; CI's Scenarios step green.
  - Deletes: those functions from frames.sh and their cases from measure-test.sh.
  - Suite time: likely down. The "measurement glue" step (about 10 s) loses its frame-judging cases to unit tests
    that cost milliseconds.

- [x] **S6. The run table in the harness.** Merged as `c494772f` (closed `b70d8388`).
  - Moves: bundle-run.sh's lists (runs, measurements, drawn, recorded).
  - Adds: one table in the harness, each run with its name, whether it measures, whether it draws, whether the
    store keeps it, and (once moved) how it runs. `harness runs <--list|--measurements|--drawn|--recorded>` answers
    for bundle-run.sh, and budget.sh's budget_run_measures asks the harness.
  - Proved by: unit tests of the table's answers, among them that a run taken out of the measurements neither
    waits nor is judged, replacing measure-test.sh's `reclassed` cases (which override bundle-run.sh's
    `--measurements` and so no longer reach the answer); measure-test.sh's `measures` rows green; checkout.rs's
    CI tests.
  - Deletes: the lists from bundle-run.sh, and measure-test.sh's `reclassed` cases.
  - Edits: PILLARS.md's Agreements row for bundle-run.sh ↔ the harness.
  - Records: D-C7EIVDWGT2AQC2Z7 superseded, D-EO3FNQ5PABCIKKM3's "lists remain bundle-run.sh's until step 3"
    amended (structural, so on the owner's Q3 answer).
  - Suite time: none (measure-test's rows ask the harness's binary, 3 ms a call).

- [x] **S7. The frame runs on the harness.** S7a merged as `bddb7f11`, S7b as `071ffa20`.
  - S7a (task/harness-frame-checks, U-C7YDXUMXCB4BWPKD) merged as `bddb7f11` (closed `65cc588d`): the stamped-run gate, the frames runner and the
    nineteen check and evidence runs (doll-grounded, glow, sky, darkened, coarse-look). S7b is the rest: frame,
    frame-unsynced, frame-players, crowd and dig, the measured runs.
  - Moves: frames.sh's frames_run and the seats' liveness, and every frames_run user: frame, frame-unsynced,
    frame-players (players, eyes, walk, beam, beam-night, beam-glow, beams, beams-coarse, beam-near,
    beam-glow-near, with frames_walk_gates, and build with frames_build_gates, task/predict-build-measure; its
    server and window take rtt-100 link options, so the harness's server launcher carries a run's extra server
    arguments as frames_server_args does; capi's builds_report_line_satisfies_frames_build_gates and its
    PILLARS.md Agreements row repoint with walk_report_text_satisfies_frames_walk_gates), crowd, dig, doll-grounded, glow (ten sets), sky (four), darkened (two,
    the inverted pass), coarse-look (two).
  - Adds:
    - the stamped-run gate (run-wait, stamp begin and end, run-verdict, in-process), which settles what can end a
      run before its stamp begins; S8's ui-screen, shot and evidence runs share it;
    - the frames runner on top of it, which starts the server, its seats and the windowed client through S1 and
      S3 and judges by S5; the runs as entries of the table (Q1), guards per Q4.
  - Callers:
    - the trial driver's rung table (trial/rung.rs `script`) runs the harness's own `run crowd` and
      `run frame-unsynced` as its child, not the shell scripts; tests/trial.rs keeps proving the driver (its rungs,
      a void rung run again, a leftover grandchild) without a client by handing the driver a stand-in rung command
      through the driver's library entry, not through a test-only variable read in production;
    - scenarios.sh's parts, ci.yml's Scenarios step for these runs, mise-tasks/frame and bundle-run.sh's cases
      call the runs by name (Q2).
  - Proved by:
    - unit tests of each run's definition and of the gate's order (nothing fails a stamped run between its stamp's
      begin and end; a start that fails reaches the verdict, D-V5L3RY3OGNJDL3DT);
    - measure-test.sh's `started` cases for frame and frame-players and its frames_run grep as harness integration
      tests over stand-in binaries;
    - `capi/src/walk_report.rs`'s `walk_report_text_satisfies_frames_walk_gates` (which sources
      `scripts/frame-players.sh` through `bash -euc`) and its matching `PILLARS.md` Agreements row repointed to the
      harness's frame gates;
    - CI's Scenarios step green;
    - one `mise run deploy <unit> scenarios` on the reference machine, judged, whose parts frame-unsynced,
      frame-players and frame-eyes are moved runs, so the bundle's release harness is proved end to end.
  - Deletes: frame.sh, frame-unsynced.sh, frame-players.sh, crowd.sh, dig.sh, doll-grounded.sh, glow.sh, sky.sh,
    darkened.sh, coarse-look.sh, frames.sh's frames_run and frames_judge, and S5's `frames judge` subcommand.
    frames.sh keeps `frames_shoot`, `frames_seat` and `frames_seats_held` (with `frames_seats_playing`,
    `frames_seats_left_why`, `frames_fail` and `frames_named`), `frames_standing_ticks` and
    `frames_guard_base_seconds` for pitch, walkers, action and ui-screen until S8 (Q8).
  - Done in two steps on one merge (task/harness-frame-measured, U-CDIP4EK4567NSLHD): step 1 the counted-tick
    frame runs (frame, frame-players, dig) with every runner input, step 2 the window mode, frame-unsynced,
    crowd and the trial's rung table. Its capi test is `walk_report_text_satisfies_the_walk_gate`;
    `builds_report_line_matches_frames_judge` keeps its name for B-VR2RH7FYQZKDBDNW.
  - Suite time: low. The suite runs none of these; measure-test loses its frames cases. Analysis time drops as
    shellcheck stops following frames.sh into env.sh for ten scripts (check-speed measured about 17.6 CPU-s of
    such re-analysis).
  - Size: the largest step. If the coder run cannot hold it, the lead splits it at the measured runs (frame,
    frame-unsynced, frame-players, crowd, dig) against the check runs (doll-grounded, glow, sky, darkened,
    coarse-look), with frames_run in both languages for one merge.

- [ ] **S8. The rest: the evidence runs, ui-screen and play; env.sh's process layer goes.**
  - Moves: pitch.sh, walkers.sh, action.sh (one seating mechanism, which closes B-FAVMUAPB7MRZ6YTC), first-person.sh,
    ui-screen.sh, and play.sh's shot and its `mise run run` play.
  - Behaviour, per Q6: pitch, walkers and action (one 300-tick visit each) run on the frames runner;
    first-person (eight short visits against eight servers) and ui-screen and the shot take the stamped-run gate
    without the frames gates, whose untimed-frame share is sized for hundreds of frames. Guards per Q4.
  - Content: pitch's, walkers' and action's sets get doll-grounded's short idle timeout (2 s). Today those
    scripts kill their server without waiting for it; the frames runner ends a server and waits for its stopped
    seats to be counted lost, which at the shipped 10 s would add about 10 s to each run in CI's Scenarios step.
  - Deletes:
    - frames.sh, and the six scripts;
    - env.sh's server_start, server_end, server_log_address, log_fresh, server_data, player_folder,
      player_join_seconds, player_join, window_fresh, window_client, display_in_use, display_mode,
      display_refresh_hz, gpu_power, xvfb_render_path and process_stop. test.sh asks the harness for Xvfb's render
      path, which it hands to `harness stamp-end`, so the text has one home.
    - Stay: display_needed (bundle-run.sh, scenarios.sh, trial.sh, until step 3); stop_on_exit and remove_on_exit,
      glue's cleanup for measure-test.sh, prune-builds-test.sh, sizes.sh and the lints.
  - Edits: bundle-run.sh's cases (pitch, walkers, action, first-person, ui-screen, shot), scenarios.sh's ui-screen
    part, ci.yml's Scenarios lines for pitch, walkers, action and first-person, mise-tasks/shot and run, and
    measure-test.sh: its `. frames.sh`, its render-path grep, its display refusal of play.sh, its display
    refusals of pitch, walkers, action and first-person (`unbundled_refused`), and its `started` cases for
    play.sh and ui-screen.sh, which move to the harness's integration tests beside S7's.
  - Proved by: CI's Scenarios step and the suite green; `mise run shot` and the ui-screen run locally with
    MORK_SOFTWARE_RENDER=1; a judged `mise run deploy <unit> scenarios` on the reference machine, all five parts of
    it now moved; `rg` finds no start of a server, a client or Xvfb under scripts/ or mise-tasks/.
  - Closes: B-4KMG5G4TFWBF2BCX, as every run that opens a window now does so through the table, which
    checks its drawn bit there, and a unit test ties scenarios and the trials to whether any of their parts draws.
  - Suite time: none directly (the suite runs none of them). Analysis drops further with env.sh's lines.
  - Folded from the backlog (2026-12-15 cull; the items were dropped as S8 owns them):
    - B-FAVMUAPB7MRZ6YTC: action.sh kept its own player list, seating wrapper, 4,500-tick lifetime and liveness
      check; on the frames runner its players are seated as pitch's and walkers' are, held seats are checked after
      shooting, and its shots still show both builders mid-strike (CI's Scenarios step).
    - B-4KMG5G4TFWBF2BCX: a new drawing run left off `tools/harness/src/runs.rs`'s `drawn` flag escapes the renderer
      gate silently; the unit test above is what holds it. Keep PILLARS.md Agreements current if it is a checkout
      check.
    - B-HYBVQ3IN6YLZISO6: pitch, walkers, action and first-person take the stamp and the renderer verdict
      (`tools/harness/src/verdict.rs#run_verdict`) per Q6, so on a MORK_DISPLAY whose GL is a software renderer they
      are refused as doll-grounded is; CI's MORK_SOFTWARE_RENDER=1 stays allowed.

- [ ] **S9. The slice's measurements and close.**
  - No code.
  - Measurements:
    - one counted `mise run suite-measure` on the measuring host, its step lines in Evidence (AGENTS.md, Adding a
      test, item 5), within 151 s;
    - check and analysis on CI within 60 s each, against their values at 3298c05b;
    - the harness's cold and warm dev build and release build, judged against the ceiling on the measuring host (Q5).
  - Records: every record that cites a deleted script or function is repointed (the lead, per merge: Records,
    below); `dp check` clean.
  - Harvest, then finalize.

## Records the plan touches

The lead repoints these on main in the merge that moves the code they name (AGENTS.md, Where unit records are
edited). Found by `rg` over .work (records of every kind and open units), PILLARS.md, AGENTS.md, ci.yml, code and
content at d07ff4d7, plus the design's Step 2 list. Each step's own `rg` (Rules) catches what lands meanwhile.

| Step | Records and files to repoint |
|---|---|
| S1 | L-MVCDRJGC2CP2SOMY (client-test half), L-S4C73MZL6PXGSMAZ, L-FKDX656PBBRZCNXK and L-2XJVQS2LZWAM7ALV (the wine runner now has two holders), PILLARS.md Agreements (client-test.sh's rows, the new layout row), server/tests/support/mod.rs's crash-scenario comment, content/sets/one-seat's header |
| S2 | content/sets/short-view-distance's header (D-AMIDXHPWYNKEHYTE is met, not changed) |
| S3 | L-YWYPHZCRLS5MYCWW and L-U6YTNNKJWH5T6HJW (window_close), L-YRNJK3TXR3K7JSKU (window-play half), L-QVANECC5AZS4TZCJ (log_fresh), PILLARS.md Agreements (window-play reads the profile), profile.rs's comment |
| S4 | L-G43VZPUGZADF4NJD, L-BYCWSZLDV5GKW3NJ, L-U66MKZ6KWRNXYS3O, L-YRNJK3TXR3K7JSKU (window-ui half), B-T3TEPUFKCBJGZE7B (closed after review 55: every measured suite step runs under the Supervisor) |
| S5 | D-5Z5Q2DZOX7OJWKY5 (frames_unsynced_gates, frames_present_allowance_us, measure-test.sh#paced), D-XDQ52J3CWCCNGQVL (frames_checked), D-4DCUEZRCVRYPM5K4 (frames_judge), D-ECQHIVSISCPWTPCY (frames.sh), L-OZNIB5CZTFPYQMXY, L-EDMZOHMXVC3V3ADM (waits for S8: measure-test.sh keeps judged_stamp), PILLARS.md Agreements (client report lines ↔ the reader; `BuildReportLine` ↔ the harness report reader), `capi/src/walk_report.rs#builds_report_line_matches_frames_judge`, trial/logs.rs's and client/src's report-line comments (report.h, measure.h, display.h) |
| S6 | D-C7EIVDWGT2AQC2Z7 (superseded, per Q3), D-EO3FNQ5PABCIKKM3 (structural, amended per Q3), D-V5L3RY3OGNJDL3DT and D-NBONQOCRU2UWE2FN (budget.sh#budget_run_measures), D-RU5OXNOXJ2EKDEIZ, D-ZPKOLVF6FK4D3ZIK, B-4O4VMLQQ3L2N3C5S's note, PILLARS.md Agreements (bundle-run.sh's row), budget.sh's comments |
| S7a | done at merge: L-FH5GKM55Y3M6E3HQ (glow.sh → frame_run.rs), D-V5L3RY3OGNJDL3DT (gate.rs), B-7DFWEFYU63FJGLLT and B-ZMJ5UBTQ43G7MLIE (the harness runs), content/sets headers naming the check scripts |
| S7b | D-CBCY4M2MH23FPM7A (frame.sh, frame-players.sh), D-NBONQOCRU2UWE2FN (frame.sh, the frame half), L-IB7KYENKBAM3YMSW, L-UAXDMTRPDSF3CJYD, L-CXZSX7O7KT4JLZLZ, L-QJRSJPSAI3AV32QW, L-PSOF5UMZYB7BAXGD (frames_seat), PILLARS.md Agreements (trials.json ↔ scenarios.sh; `capi/src/walk_report.rs` ↔ the harness frame gates), `capi/src/walk_report.rs#walk_report_text_satisfies_frames_walk_gates`, ci.yml's Scenarios step, trial/plan.rs's and trial/rung.rs's comments, scenarios.sh's and trial.sh's comments, content/sets headers naming the frame scripts, core/src/content/view.rs's and client.rs's comments, window_main.c's and window_close_main.c's comments |
| S8 | D-V5L3RY3OGNJDL3DT (env.sh#server_start, #window_fresh), D-NBONQOCRU2UWE2FN (play.sh, and its Consequences sentence on the unstamped evidence runs, per Q6), D-ZPKOLVF6FK4D3ZIK (play.sh), D-CASPI7AZT5UZOQAZ (walkers.sh), L-7JCOVNHRXLVOQIBP (play.sh), L-PSOF5UMZYB7BAXGD (server_start), L-HIBYQSNT77ESV437 (env half), L-5VA4VG3NYQBTN3RW, B-FAVMUAPB7MRZ6YTC (met), B-HYBVQ3IN6YLZISO6 (per Q6), B-4KMG5G4TFWBF2BCX (met), build.sh's comments, content/sets/first-person's header |
| S9 | D-SW75FPCZYXXXX77O's Consequences: "until they land, the process layer, the scenarios and bundle-run stay shell" narrows to bundle-run, and the ceiling's home becomes the measuring host (Q5) |

Backlog items whose text names a moved script, to be reworded by the lead in the merge that moves it (their work
stands): B-Z66SR4LIKVJH2G75, B-M2226Y2YATSJREK5, B-RFY5V7LOMCFXGAT7, B-N76FUYA3BOUDAMV3, B-CIRWSNYZCCMJIJB7,
B-BCBM5NPZW5TPH7GH, B-ZMJ5UBTQ43G7MLIE, B-TIMYKHMIKQH7BFTO, B-NDUF6IGMNBTIMFDF, B-6PXRH67DW35AI4PP,
B-7DFWEFYU63FJGLLT, B-U6JXC36C2ZSQVE4V, B-DFD5E7ISSGPXTMQH, B-DA4DK4U6PXFMSSZW.

Open units whose documents name a moved script, told by the lead when it moves: slice/test-shape (DESIGN.md),
slice/avatar, slice/predict-build, slice/predict-walk, task/devtools-keys, task/devtools-tracer,
and the project's STATE.md.

Checked and unchanged: D-K5AJIJIXNXIMPVTI and D-SW75FPCZYXXXX77O cite env.sh#harness, which stays;
D-KMHXC6H3SEWTS7QP, L-HSRKGEAM5EU2C7AR and L-ILEDGQERSJCQIG42 cite env.sh's paths, which stay;
L-DC3NCOM2VDYIVQR5, L-FXJDTYU3CTE6LPPL, L-OWVC7D42TOTTMAQK and D-PWALBU6IOERJVPIA cite bundle-run.sh, which is
step 3's; L-V5YNDBTIY4ZU74UM cites measure-test.sh's lock cases, which stay. Dated review files under
milestone/shared-world are history.

## The owner's calls

The owner took the recommended option on all eight (drive-calls/2026-12-14-harness-process.ask.json,
2026-12-14): Q1 the Rust table, Q2 the mise-tasks/harness task, Q3 move the lists at S6, Q4 guards from content plus
one margin, Q5 the measuring host, Q6 stamp and gate all four, Q7 unjudged, Q8 step by step. The options stay
below for the reasons.

1. **Q1. Where a run's definition lives (its set, ticks, sync, seats, eyes, check needs, its own gates).**
   - **Recommended: a table in the harness's Rust.** These are tests, not the game's moddable values. The game's
     values are already in the content sets each run names. Per-run gates (the walk's, darkened's inverted pass)
     are code either way.
   - A data file beside trials.json (`tools/harness/runs.json`): the arguments become data, but the gates still
     need code, so one run's definition splits in two.
   - One-line shell scripts per run kept as entry points: no change for callers, but a dozen scripts that do
     nothing but name arguments.
2. **Q2. How a checkout runs a moved run (CI's Scenarios step, mise-tasks/frame, shot and run, a person).**
   - **Recommended: a mise task `harness`, added in S1, that sources env.sh and calls its `harness`**
     (`mise run harness -- run doll-grounded`). env.sh's function stays the one way to the harness, and run names
     stay bundle-run.sh's.
   - An executable `scripts/harness.sh`: the same without mise, a second entry beside the function.
   - A mise task per run: many small tasks that drift from the run table.
3. **Q3. bundle-run.sh's lists (runs, measurements, drawn, recorded): move them into the harness now (S6), not in
   step 3.** A run that is a harness process must know in-process whether it measures. D-C7EIVDWGT2AQC2Z7 rules
   out the harness reading bundle-run.sh's lists, and structural D-EO3FNQ5PABCIKKM3 says they stay there until
   step 3.
   - **Recommended: move them now (S6),** superseding D-C7EIVDWGT2AQC2Z7 and amending D-EO3FNQ5PABCIKKM3; the
     harness is then the lists' one source and budget.sh asks it. Step 3 keeps bundle-run's process tree.
     B-4KMG5G4TFWBF2BCX closes at S8, once every window opens through the table.
   - Keep them in bundle-run.sh until step 3; every caller of a moved run hands it `measures` or `nothing`: keeps
     both decisions, but the trial driver, scenarios.sh, CI and the mise tasks each compute the word first, or a
     shell wrapper per measured run stays to do it.
   - Let the harness run `bundle-run.sh --measurements` until step 3: smallest change, against
     D-C7EIVDWGT2AQC2Z7's reason (a second reader of a shell script's output).
4. **Q4. Where a scenario process's guard (hang deadline) comes from, in place of the literal 60, 150 and 180 s
   in client-test, the window scripts and the evidence runs.**
   - **Recommended: from content, plus one named margin.** A client's guard is its set's visit timeout for each
     join or forget attempt it makes, plus the span of what it stays for, plus the margin. That span is its
     ticks over the tick rate, or its hold; for a windowed client, the longest of those and view.json's spans:
     a measured window's warm-up plus twice its longest, a viewpoint run's camera path (its holds and travels,
     and its settle frames on a light check); for ui-screen, its held frames on each screen at the slowest
     refresh it expects. A seated client that runs until stopped is guarded by its watcher's span. A server's
     guard is the guards of the visits it spans, in order, plus the set's idle timeout, not its session count
     times one visit (window-ui's `changed` serves three clients on one session; client-test's `full` spans
     three scenarios). A content retune then moves its guards with it. Applied in S2 to S4, S7 and S8; S1 keeps
     client-test's as they are for a one-to-one port.
   - One suite limit in mise.toml (a scenario guard in seconds) beside the suite's other limits: one knob, but
     one figure for very different processes, sized for the slowest (wine, asan on a loaded host).
   - A named constant per scenario in the harness: explicit, but the restating of content B-MAD5VM4UTP2MHXDP
     names as the problem.
5. **Q5. The harness build ceiling (dev cold 10 s, warm 2 s, release cold 15 s): where it is judged, as the
   machine it was set on is now the reference machine, which builds nothing (D-RU5OXNOXJ2EKDEIZ).**
   - **Recommended: the measuring host becomes its judged home** (D-SW75FPCZYXXXX77O edited): a baseline at S1
     and the judged reading at S9, each in a temporary target folder outside the checkout, under the measuring
     host's exclusive lock after the quiet wait. If the S1 baseline is already over (the crate has grown well
     past step 1's, serde_json included), the ceiling is reviewed against it, keep-then-review as
     D-P3OJF4OCK3VFPXCE did for the suite.
   - The build host under a shared lock, as step 1 did: no extra trip, but its load voids the timing
     (D-P3OJF4OCK3VFPXCE).
   - Not measured unless the crate gains a dependency: cheapest, but the crate roughly doubles in this slice.
6. **Q6. The evidence runs that draw (pitch, walkers, action, first-person) keep no stamp and never reach the
   renderer check (B-HYBVQ3IN6YLZISO6; D-NBONQOCRU2UWE2FN's Consequences). Once they are harness runs, do they
   take the stamp and the gate?**
   - **Recommended: yes, through the stamped-run gate they share with ui-screen and the shot;** pitch, walkers
     and action also take the frames runner (one long visit each), first-person does not (eight short visits,
     where the frames gates' untimed-frame share would fail on start-up frames alone). On a named display whose
     GL is a software renderer they are refused as doll-grounded already is; CI keeps MORK_SOFTWARE_RENDER=1,
     which stays allowed. D-NBONQOCRU2UWE2FN's sentence on them changes.
   - No: they stay unstamped through a flag of the runner, and B-HYBVQ3IN6YLZISO6 stays open.
7. **Q7. A run ended by a signal: the harness now catches HUP, INT and TERM.**
   - **Recommended: keep today's rule, not judged** (D-4DCUEZRCVRYPM5K4); the harness ends and reaps its groups and
     exits 128+n with no verdict.
   - Judge it as void: a stamped run then always leaves a verdict, a change to D-4DCUEZRCVRYPM5K4.
8. **Q8. Between S1 and S8 a server starts, and a window opens, two ways: in the harness for the moved runs, in
   env.sh for the rest. Between S7 and S8, frames_shoot and frames_seat exist in both languages for one merge.**
   - **Recommended: accept it.** Each merge deletes what it moved and S8 ends it. The owner chose steps
     (sheet 2026-12-09-harness), and each step stays one coder run and one review.
   - Fewer, larger merges (S3+S4, S7+S8): a shorter overlap, but steps a coder run and a review may not hold.

## Verification

How each success criterion (STATE.md) is shown:
1. env.sh's process layer gone, and nothing under scripts/ or mise-tasks/ starts a server, a client or Xvfb:
   `rg` at S8's merge, in Evidence.
2. The moved scripts deleted and each moved run reachable by its name: `bundle-run.sh --list` against the
   harness's table; CI's Scenarios step; the suite.
3. One supervisor that ends and reaps on drop, panic and signal, and a line wait that stops when its process
   ends: S1's integration and unit tests, by name.
4. client-test's sessions on test content, and no literal guard in any moved run: S2's diff and green client
   steps; `rg` for `timeout` and literal guards in the moved runs at S8.
5. Suite, check and analysis within budget at every merge and measured at the end: each merge's CI run id; S9's
   counted suite-measure step lines; check and analysis totals before and after.
6. The frame judgement's cases as unit tests, mapped one by one, and the report reader held to the client's lines:
   S5's Evidence.
7. The bundle's release harness runs the moved scenarios parts: S7's and S8's judged deploys of `scenarios`.
8. Harness build within its ceiling: S1's baseline and S9's reading, on the measuring host (Q5).
9. Records repointed: `dp check` clean and `rg` finds no record, open unit, PILLARS.md, AGENTS.md, ci.yml or
   code or content comment that cites a deleted script or function.
