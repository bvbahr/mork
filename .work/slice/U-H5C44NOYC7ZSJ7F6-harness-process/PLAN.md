# Plan

Harness step 2 (task/harness-language's DESIGN.md, Migration 2; `dp dig U-TVC5SXMRLGBEEUFG`): env.sh's process
layer becomes the harness's supervisor, and every script that uses it moves with it. Read at 3298c05b. The
owner's calls (below) shape S6 to S8; the steps before them hold whichever way those go.

## What moves, as the tree is today

The design's list predates several scripts; this is the list at 3298c05b, each a step below or named as staying.

| Moves | Users of env.sh's process layer (server_start, server_end, player_join, log_fresh, server_log_address, window_client, window_close, window_fresh, display_*, gpu_power, process_stop) |
|---|---|
| S1 | client-test.sh (its own start_server, stop_server, `pkill -P`, its EXIT trap; wine_runner, wine_path, variant_runner's use) |
| S3 | window-smoke.sh, window-play.sh (its `sed` read of client.json and server.json, its `harness profile` call) |
| S4 | window-ui.sh (its own serve, ended, fail, EXIT trap) |
| S5, S7 | frames.sh and every frames_run user: frame.sh, frame-unsynced.sh, frame-players.sh (eight runs), crowd.sh, dig.sh, doll-grounded.sh, glow.sh (ten runs), sky.sh (four), darkened.sh (two), coarse-look.sh (two) |
| S8 | pitch.sh, walkers.sh, action.sh (frames_shoot, frames_seat), first-person.sh, ui-screen.sh, play.sh (the shot and `mise run run`) |

Stays shell (glue that runs things in a line, D-SW75FPCZYXXXX77O): scenarios.sh, world.sh, trial.sh, test.sh,
deploy.sh, bundle.sh, budget.sh's step runner and fd 9 wrappers, env.sh's paths. bundle-run.sh stays until step 3
(B-4O4VMLQQ3L2N3C5S); each step here edits its case table so every run keeps its name. kill_tree stays with it.

## Steps

Each step is one coder run and one review, merges alone with the suite green on CI (linux, windows, windows-run),
and deletes the shell it replaces in the same merge. Each step's Evidence carries the suite's step lines from a
local unmeasured run before and after for the steps it touches, and check's and analysis's totals before and after.

Order and parallelism: S1 and S6 first, in parallel (no shared file but bundle-run.sh's case table, a one-line
merge). Then S2 and S3 in parallel, then S4 and S5 in parallel, then S7, then S8, then S9.

- [ ] **S1. The supervisor, and client-test on it.**
  - Moves: scripts/client-test.sh, whole, behaviour unchanged (same sets, same scenarios), so the port is diffable.
  - Adds to the harness:
    - `sys`: kill of a process group, a `sigaction` for HUP, INT and TERM that sets a flag the waits check, and
      `PR_SET_PDEATHSIG` in the child before exec (each with its SAFETY reason, as sys.rs already holds).
    - `process`: one type that starts a child in a group of its own and owns it, ending and reaping the group on
      drop, on a panic and on a caught signal, with a deadline in place of `timeout`.
    - One wait for a log line with a deadline that also stops once the process has ended, and on failure says
      what the log held (CR-stripped, for wine).
    - A log emptied before its process starts (log_fresh's rule), and a server's data folder removed with it.
    - `server`: one start (variant, content set, sessions, address, data, guard) that returns the address from
      the `listening` line, one end that checks the `sessions:` line, and one headless player join.
    - The subcommand per Q1/Q2: `harness run client-test <linux|asan|windows>`.
  - Paths: the harness takes the binaries' and content's places from what env.sh's `harness` hands it, the
    layout under MORK_OUT, with a checkout test holding the two together and an Agreements row in PILLARS.md, so
    the layout keeps one home per language and a test where the two meet.
  - Proved by:
    - unit tests of the line wait (a line already there, one that comes late, never, a process that ended first);
    - an integration test in the manner of tests/supervise.rs: the harness over a stand-in that leaves a
      grandchild, signalled mid-run with each of HUP, INT and TERM, leaves nothing running, exits 128+n, and
      writes no verdict;
    - a start that fails says why, with the log;
    - the suite's "client linux" and "client asan" steps, and `MORK_WINE=1` once locally for the windows
      variant, in Evidence.
    - The harness's own tests start no real server (stand-ins only), so server/tests/servers.txt is untouched and
      the real binaries are proved by the suite's scenario steps.
  - Deletes: scripts/client-test.sh, and env.sh's wine_runner and wine_path, whose only user it was.
  - Edits: test.sh's two or three steps, bundle-run.sh's `client-test` case, PILLARS.md's Agreements rows that name
    client-test.sh, and server/tests/support/mod.rs's comment.
  - Suite time: low. Two undrawn steps of about 7 s each, whose time is the server's and the clients'. The line
    wait polls finer than the shell's 0.1 s, so they should not grow. CI's 105 s hold covers them.

- [ ] **S2. client-test's sessions on test content, its guards from content (the rest of B-MAD5VM4UTP2MHXDP).**
  - Moves: nothing more; it changes what S1 ported.
  - Scenarios: each scenario names its set at the start. Those about how a session starts and ends run on `test`
    or an overlay of it (D-AMIDXHPWYNKEHYTE). Those that check the base world stay on base, with the reason beside
    them. The overlays it needs are written as overlays of test (short view distance, one seat, a short idle
    timeout); test-skewed is there already.
  - Guards: each process's guard comes from where Q4 says, and no literal `60` stays.
  - Proved by: the client steps green on linux and asan; content.sh compiles the overlays; base-only overlays that
    no longer have a user are deleted, or kept with the user named.
  - Deletes: the base overlays only client-test used, if any (one-seat, scenario: checked at the step).
  - Suite time: low, likely down: test content is smaller than base, so joins and visits fill sooner.

- [ ] **S3. The windowed client, and window-smoke and window-play on it.**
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
  - Proved by:
    - unit tests of the xrandr and display-line readers and of the render path's text;
    - the suite's "window without assets" and "window play" drawn steps green;
    - window-smoke's client log read through the harness's report reader, which holds the client's report lines
      and the reader together (the design's "Held together by tests"), the first half of S5's agreement.
  - Deletes: window-smoke.sh, window-play.sh.
  - Suite time: low. 14 s and 4 s of drawn steps; their waits on shot lines and the playable mark poll finer;
    window-play's hold is the content's ticks, unchanged.

- [ ] **S4. window-ui on the harness.**
  - Moves: scripts/window-ui.sh (its serve, ended and fail become S1's server start and end and S3's window).
  - Proved by: the "window ui" drawn step green, every shot it checks present; L-G43VZPUGZADF4NJD and
    L-BYCWSZLDV5GKW3NJ's points kept.
  - Deletes: window-ui.sh.
  - Suite time: low to medium. At 31 s it is the suite's longest scripted step and is serial visits; the port
    keeps them serial. A parallel split is a backlog candidate, not this step (Harvest).

- [ ] **S5. The frame runs' judgement in the harness.**
  - Moves the judgement first and the supervision after, as step 1 did with the stamp, so each step stays one
    coder run.
  - Moves: frames.sh's frames_judge's window reasons, frames_gates, frames_held, frames_checked,
    frames_unsynced_gates and frames_p50, with their constants (the lines a run reports, the untimed and interval
    limits, the present allowance).
  - Adds: one reader of the client's report lines, shared with trial/logs.rs and timing.rs, so the crate keeps one
    parser of the format, and a subcommand frames.sh's frames_judge calls (`harness frames judge …`) until S7
    removes its caller.
  - Proved by: measure-test.sh's frames_judged cases and frames_unsynced_gates cases become unit tests, mapped one
    by one in Evidence (as step 1 mapped stamp-test's); the report reader against a real client log (S3's
    window-smoke check); CI's Scenarios step green (it runs the check runs).
  - Deletes: those functions from frames.sh and their cases from measure-test.sh.
  - Suite time: likely down. The "measurement glue" step (about 10 s) loses its frame-judging cases to unit tests
    that cost milliseconds.

- [ ] **S6. The run table in the harness (only if Q3 is "move the lists now").**
  - Moves: bundle-run.sh's lists (runs, measurements, drawn, recorded).
  - Adds: one table in the harness, each run with its name, whether it measures, whether it draws, whether the
    store keeps it, and (once moved) how it runs. `harness runs <--list|--measurements|--drawn|--recorded>` answers
    for bundle-run.sh, and budget.sh's budget_run_measures asks the harness. B-4KMG5G4TFWBF2BCX is met as the moved
    runs are: a moved run that draws says so where it opens its window.
  - Proved by: unit tests of the table's answers; measure-test.sh's `measures` rows unchanged and green;
    checkout.rs's CI tests.
  - Deletes: the lists from bundle-run.sh.
  - Records: D-C7EIVDWGT2AQC2Z7 is superseded or edited, per Q3.
  - Suite time: none (measure-test's rows ask the harness's binary, 3 ms a call).

- [ ] **S7. The frame runs on the harness.**
  - Moves: frames.sh's frames_run, frames_shoot, frames_seat and the seats' liveness, and every frames_run user:
    frame, frame-unsynced, frame-players (players, eyes, walk, beam, beam-night, beam-glow, beams, beams-coarse,
    beam-near, beam-glow-near, with frames_walk_gates), crowd, dig, doll-grounded, glow (ten sets), sky (four),
    darkened (two, the inverted pass), coarse-look (two).
  - Adds: the frames runner, which settles what can end a run before its stamp begins, waits through the gate
    in-process (run-wait, stamp begin and end, run-verdict), starts the server, its seats and the windowed client
    through S1 and S3, and judges by S5; the runs as entries of the table (Q1).
  - Callers:
    - the trial driver's rung table (trial/rung.rs `script`) runs `harness run crowd` and `frame-unsynced` as its
      child, not the shell scripts;
    - scenarios.sh's parts, ci.yml's Scenarios step, mise-tasks/frame and bundle-run.sh's cases call the runs by
      name (Q2).
  - Proved by:
    - unit tests of each run's definition and of the runner's order (nothing fails a stamped run between its
      stamp's begin and end; a start that fails reaches the verdict, D-V5L3RY3OGNJDL3DT);
    - measure-test.sh's remaining frames cases (start failures reach the verdict) as integration tests over
      stand-in binaries;
    - CI's Scenarios step green;
    - one `mise run deploy <unit> scenarios` on the reference machine, judged, whose parts frame-unsynced,
      frame-players and frame-eyes are moved runs, so the bundle's release harness is proved end to end.
  - Deletes: frame.sh, frame-unsynced.sh, frame-players.sh, crowd.sh, dig.sh, doll-grounded.sh, glow.sh, sky.sh,
    darkened.sh, coarse-look.sh, and frames.sh's frames_run, frames_judge and S5's `frames judge` subcommand.
    frames.sh keeps only frames_shoot and frames_seat for pitch, walkers and action until S8 (Q8).
  - Suite time: low. The suite runs none of these; measure-test loses its frames cases. Analysis time drops as
    shellcheck stops following frames.sh into env.sh for ten scripts (check-speed measured about 17.6 CPU-s of
    such re-analysis).
  - Size: the largest step. If the coder run cannot hold it, the lead splits it at the measured runs (frame,
    frame-unsynced, frame-players, crowd, dig) against the check runs (doll-grounded, glow, sky, darkened,
    coarse-look), with frames_run in both languages for one merge.

- [ ] **S8. The rest: the evidence runs, ui-screen and play; env.sh's process layer goes.**
  - Moves: pitch.sh, walkers.sh, action.sh (one seating mechanism, which closes B-FAVMUAPB7MRZ6YTC), first-person.sh,
    ui-screen.sh, and play.sh's shot and its `mise run run` play.
  - Behaviour: the evidence runs take the stamp and the gate or not, per Q6.
  - Deletes:
    - frames.sh, and the six scripts;
    - env.sh's server_start, server_end, server_log_address, log_fresh, server_data, player_folder,
      player_join_seconds, player_join, window_fresh, window_client, window_close, display_in_use, display_mode,
      display_refresh_hz, gpu_power, xvfb_render_path (test.sh's use moves to the harness's name for it) and
      process_stop.
    - stop_on_exit and remove_on_exit stay while measure-test.sh, prune-builds-test.sh, sizes.sh and the lints use
      them: they are glue's cleanup, not supervision.
  - Edits: mise-tasks/shot and mise-tasks/run.
  - Proved by: CI's Scenarios step and the suite green; `mise run shot` locally with MORK_SOFTWARE_RENDER=1; rg
    finds no start of a server, a client or Xvfb under scripts/ or mise-tasks/ but bundle-run.sh's.
  - Suite time: none directly (the suite runs none of them). analysis drops further with env.sh's lines.

- [ ] **S9. The slice's measurements and close.**
  - No code.
  - Measurements:
    - one counted `mise run suite-measure` on the measuring host, its step lines in Evidence (AGENTS.md, Adding a
      test, item 5), within 151 s;
    - check and analysis on CI within 60 s each, against their values at 3298c05b;
    - the harness's cold and warm dev build and release build against D-SW75FPCZYXXXX77O's ceiling, where Q5
      says.
  - Records: every record that cites a deleted script or function is repointed (the lead, per merge: Records,
    below); `dp check` clean.
  - Harvest, then finalize.

## Records the plan touches

The lead repoints these on main in the merge that moves the code they name (AGENTS.md, Where unit records are
edited). Found by `rg` over .work/decisions, .work/learnings, PILLARS.md, AGENTS.md, ci.yml and
server/tests/support at 3298c05b, plus the design's Step 2 list.

| Step | Records and files to repoint |
|---|---|
| S1 | L-MVCDRJGC2CP2SOMY (client-test half), L-S4C73MZL6PXGSMAZ, PILLARS.md Agreements (client-test.sh's two rows), server/tests/support/mod.rs's crash-scenario comment |
| S2 | none beyond S1's (D-AMIDXHPWYNKEHYTE is met, not changed) |
| S3 | L-YWYPHZCRLS5MYCWW and L-U6YTNNKJWH5T6HJW (window_close), L-YRNJK3TXR3K7JSKU (window-play half), L-QVANECC5AZS4TZCJ (log_fresh), PILLARS.md Agreements (window-play.sh reads the profile) |
| S4 | L-G43VZPUGZADF4NJD, L-BYCWSZLDV5GKW3NJ, L-U66MKZ6KWRNXYS3O, L-YRNJK3TXR3K7JSKU (window-ui half) |
| S5 | D-5Z5Q2DZOX7OJWKY5 (frames_unsynced_gates, frames_present_allowance_us, measure-test.sh#paced), D-XDQ52J3CWCCNGQVL (frames_checked), D-4DCUEZRCVRYPM5K4 (frames_judge), L-OZNIB5CZTFPYQMXY, L-EDMZOHMXVC3V3ADM (measure-test's fixed-tick stamps) |
| S6 | D-C7EIVDWGT2AQC2Z7 (per Q3), D-V5L3RY3OGNJDL3DT and D-NBONQOCRU2UWE2FN (budget.sh#budget_run_measures), D-RU5OXNOXJ2EKDEIZ, D-ZPKOLVF6FK4D3ZIK, B-4O4VMLQQ3L2N3C5S's note, B-4KMG5G4TFWBF2BCX |
| S7 | D-CBCY4M2MH23FPM7A (frame.sh, frame-players.sh), D-NBONQOCRU2UWE2FN (frame.sh, the frame half), L-IB7KYENKBAM3YMSW, L-UAXDMTRPDSF3CJYD, L-CXZSX7O7KT4JLZLZ, L-QJRSJPSAI3AV32QW, L-FH5GKM55Y3M6E3HQ, L-PSOF5UMZYB7BAXGD (frames_seat), PILLARS.md Agreements (trials.json ↔ scenarios.sh), ci.yml's Scenarios step |
| S8 | D-V5L3RY3OGNJDL3DT (env.sh#server_start, #window_fresh, #display_needed if it moves), D-NBONQOCRU2UWE2FN and D-ZPKOLVF6FK4D3ZIK (play.sh), D-CASPI7AZT5UZOQAZ (walkers.sh), L-7JCOVNHRXLVOQIBP (play.sh), L-PSOF5UMZYB7BAXGD (server_start), L-HIBYQSNT77ESV437 (env half), L-5VA4VG3NYQBTN3RW, B-FAVMUAPB7MRZ6YTC (met), B-HYBVQ3IN6YLZISO6 (per Q6) |
| S9 | D-SW75FPCZYXXXX77O's Consequences ("until they land, the process layer, the scenarios and bundle-run stay shell" narrows to bundle-run) |

Checked and unchanged: D-K5AJIJIXNXIMPVTI and D-SW75FPCZYXXXX77O cite env.sh#harness, which stays;
D-KMHXC6H3SEWTS7QP, L-HSRKGEAM5EU2C7AR and L-ILEDGQERSJCQIG42 cite env.sh's paths, which stay;
L-DC3NCOM2VDYIVQR5, L-FXJDTYU3CTE6LPPL, L-OWVC7D42TOTTMAQK and D-PWALBU6IOERJVPIA cite bundle-run.sh, which is
step 3's; L-V5YNDBTIY4ZU74UM cites measure-test.sh's lock cases, which stay.

## Open questions for the owner

Each with its options, the recommendation first. None is decided here.

1. **Q1. Where a run's definition lives (its set, ticks, sync, seats, eyes, check needs, its own gates).**
   - **Recommended: a table in the harness's Rust.** These are tests, not the game's moddable values. The game's
     values are already in the content sets each run names. Per-run gates (the walk's, darkened's inverted pass)
     are code either way.
   - A data file beside trials.json (`tools/harness/runs.json`): the arguments become data, but the gates still
     need code, so one run's definition splits in two.
   - One-line shell scripts per run kept as entry points: no change for callers, but a dozen scripts that do
     nothing but name arguments.
2. **Q2. How a checkout runs a moved run (CI's Scenarios step, mise-tasks/frame, shot and run, a person).**
   - **Recommended: a mise task `harness` that sources env.sh and calls its `harness`**
     (`mise run harness -- run doll-grounded`). env.sh's function stays the one way to the harness, and run names
     stay bundle-run.sh's.
   - An executable `scripts/harness.sh`: the same without mise, a second entry beside the function.
   - A mise task per run: many small tasks that drift from the run table.
3. **Q3. bundle-run.sh's lists (runs, measurements, drawn, recorded): move them into the harness now (S6), not in
   step 3.** A run that is a harness process must know in-process whether it measures. D-C7EIVDWGT2AQC2Z7 rules
   out the harness reading bundle-run.sh's lists.
   - **Recommended: move them now (S6),** superseding D-C7EIVDWGT2AQC2Z7 (or editing its Consequences); the
     harness is then the lists' one source and budget.sh asks it. Step 3 keeps bundle-run's process tree.
     B-4KMG5G4TFWBF2BCX is closed by construction.
   - Keep them in bundle-run.sh until step 3; every caller of a moved run hands it `measures` or `nothing`: keeps
     the decision, but the trial driver, scenarios.sh, CI and the mise tasks each compute the word first, or a
     shell wrapper per measured run stays to do it.
   - Let the harness run `bundle-run.sh --measurements` until step 3: smallest change, against
     D-C7EIVDWGT2AQC2Z7's reason (a second reader of a shell script's output).
4. **Q4. Where a scenario process's guard (hang deadline) comes from, in place of client-test's and window-ui's
   `timeout 60`.**
   - **Recommended: from content, plus one named margin.** The client's guard is the set's own visit timeout
     plus a named start-up margin in the harness, and a server's is the sum of its sessions' guards. A content
     retune then moves its guard with it.
   - One suite limit in mise.toml (e.g. a scenario guard in seconds) beside the suite's other limits: one knob,
     but one figure for very different visits.
   - A named constant per scenario in the harness: explicit, but the restating of content B-MAD5VM4UTP2MHXDP
     names as the problem.
5. **Q5. The harness build ceiling (dev cold 10 s, warm 2 s, release cold 15 s): where to measure it, as the
   machine it was first measured on is now the reference machine, which builds nothing (D-RU5OXNOXJ2EKDEIZ).**
   - **Recommended: on the measuring host, once at S9,** as a data point under the measuring host's lock beside
     the suite's measured run; the ceiling stands as stated.
   - On the build host under `flock -s`, as step 1 did when the build host was that machine: no extra trip, but a
     loaded host.
   - Not measured unless the crate gains a dependency: cheapest, but the crate roughly doubles in this slice.
6. **Q6. The evidence runs that draw (pitch, walkers, action, first-person) keep no stamp and never reach the
   renderer check (B-HYBVQ3IN6YLZISO6). Once they share the frames runner (S8), do they take the stamp and the
   gate?**
   - **Recommended: yes, by construction.** One runner, one path. On a named display whose GL is a software
     renderer they are refused as doll-grounded already is. CI keeps MORK_SOFTWARE_RENDER=1, which stays allowed.
     It changes D-V5L3RY3OGNJDL3DT's Consequences sentence on the unstamped runs.
   - No: S8 keeps them unstamped through a flag of the runner, and B-HYBVQ3IN6YLZISO6 stays open.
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
1. env.sh's process layer gone, and no script starts a server, a client or Xvfb: `rg` at S8's merge, in Evidence.
2. The scripts deleted and each run reachable by its name: `bundle-run.sh --list` against the harness's table;
   CI's Scenarios step; the suite.
3. One supervisor that ends and reaps on drop, panic and signal: S1's integration test, by name.
4. client-test's sessions on test content, its guards from Q4's source: S2's diff and green client steps.
5. Suite, check and analysis within budget at every merge and measured at the end: each merge's CI run id; S9's
   counted suite-measure step lines; check and analysis totals before and after.
6. The frame judgement's cases as unit tests, mapped one by one, and the report reader held to the client's lines:
   S5's Evidence.
7. The bundle's release harness runs a moved measured run: S7's judged deploy of `scenarios`.
8. Harness build within its ceiling: S9, where Q5 says.
9. Records repointed: `dp check` clean and `rg` finds no record that cites a deleted script or function.
