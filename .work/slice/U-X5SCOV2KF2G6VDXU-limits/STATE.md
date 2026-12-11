---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'A design the owner approves: the fixtures, the dimensions each ramps, the KPIs and their one report format, how a run is packaged so the owner can run it on any machine, and how it reuses frames.sh, crowd.sh, scenarios.sh, bundle.sh and tools/harness through scripts/env.sh#harness rather than adding a second way'
  - The fixtures run from a bundle on the reference machine (mise run deploy) and on a machine the owner runs by hand, each producing the report with its stamp (D-RD4M4XKIL3AKTVZI)
  - A first report from the reference machine and one from the owner's machine, side by side
awaiting: owner
---

# slice/limits

## Purpose
Owner, 2026-12-09: fixtures that test mork's limits, run on the reference machine and on the owner's own machine, measuring every KPI: frame time, fps, p50/p95/p99, tick time, load, memory, bandwidth. Here a fixture is a **trial** (DESIGN.md, Terms): it steps one dimension through its declared **rungs** until a budget breaks, so the result is where the limit is on that machine, not only pass or fail. The slice ships three trials: actors drawn, view distance, players seated.

## Scope
In: the actors, view and players trials, each stepping one dimension until a D-CBCY4M2MH23FPM7A budget breaks; the steady window, p95 and the `window:` line in the client and core; the void verdict in every frame run that measures (budget_run_measures) and in world.sh (B-AHDLGENGYCIIONZC); one report (JSON and a Markdown table, side by side by `compare`); packaging as bundle-run entries for deploy and as an archive the owner runs by hand on Linux; the display detected into the render path (DESIGN.md).
Out: an edits trial and a UI script trial (Harvest; owner call C5); the trials' software checks in CI (Harvest); Windows (C4); new budgets (none set here; the GPU and memory ones are confirmed on the reference machine's Radeon, owner 2026-12-10); the standing frame scenario's own window.

Plan: its units are merged: task/trial-instruments, then, after task/harness-language's step 1, task/trial-driver in the harness crate (4914b45a), then task/trial-rungs (f245969e), which fixed the two defects the reference machine's trials found; the view and players trials have run on the reference machine's Radeon, which judges the budgets (the owner, 2026-12-10: D-CBCY4M2MH23FPM7A, D-MGVB3Y5TZOICNH6Y; the build host's deploy env sets DRI_PRIME=1) (Evidence). The workers' queue stays at 16,384 (the owner, 2026-12-09): a deeper queue did not shorten the view's join (L-O4XVKRUNRQACBUCB). What bounds the 160 m join is not established; B-6XLF3BQTXLYEMPEQ studies it when the frontier needs a larger view.

## Context & constraints
- Uses deploy's locks and the `power` stamp part (task/reference-machine, merged). The reference machine draws on agent1's own X11 session on :0, compositor off (MORK_DEPLOY_ENV=MORK_DISPLAY=:0).
- Two units in sequence: task/trial-instruments merges before harness-language step 1 starts (it touches frames.sh, env.sh and bundle-run.sh, which step 1 waits on); task/trial-driver, harness code, goes in harness-language's crate after step 1.
- Measurement rules reused, not re-implemented: the harness's stamp, `verdict::quiet`, `verdict::powersave`, `lock::measured` and `wait::wait_quiet`, reached through `scripts/env.sh#harness` and `scripts/budget.sh`'s measurement gate, together with `frames_run`'s gates; each number has one home (DESIGN.md, One home per number).

## Next
Awaiting the owner: the actors trial (and trial-view, trial-players) on their Linux desktop from the bundle at 85ccf750cb, rebuilt 2026-12-11 and served at http://files.lan/gpc21/agent1/mork/mork-bundle-85ccf750cb.tar.gz (delete it once results are in); asked on drive-calls/2026-12-11-limits-trials (dert shelf), with the feel question. Then: harness trial hold, harness trial compare against the reference machine's report, and the answers on drive-calls/2026-12-10-trials. Not waiting on the owner: take the view trial again on the reference machine, as its 160 m join has moved (B-PHRGSAWCU2PNIIMB).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The design (criterion 1): DESIGN.md, its owner calls answered (Log, sheet limits/limits.ask.json; review-9's view-rungs), kept true to the code as built through task/trial-driver's harvest.
- The instruments (task/trial-instruments, merged): p95, the measured window and `window:` line, the void verdict in every frame run that measures and in world.sh, the `trial-*` content sets, `players_limit`.
- The driver (task/trial-driver, merged at 4914b45a, CI 48368325497 green on linux and windows): `harness trial run <actors|view|players>` in tools/harness/src/trial/ walks Ascend, Narrow, Confirm and Stop over the rungs and budgets of tools/harness/trials.json (one home for the client's budgets, each citing D-CBCY4M2MH23FPM7A), each rung run the run that exists today under a supervisor of its own (`harness trial supervise`, a subreaper), its process tree's memory polled against 80 % of MemAvailable; it writes report.json and report.md, and `harness trial hold` and `harness trial compare` hold and set side by side results from any machine. MAX_SLOTS is 65,536, so content admits the view to 256 m; the workers' queues are sized apart from it (`workers::MAX_QUEUED_TASKS`, 16,384). Packaging: `mise run bundle` writes the bundle archive, trial.sh the results archive.
- The three trials are wired (criterion 2, in part): bundle-run.sh's `trial-actors`, `trial-view` and `trial-players` run scripts/trial.sh, and bundle.sh ships trials.json. Run on the reference machine so far: the view trial only.
- The view trial on the reference machine (i5-8250U, UHD 620, powersave, X :0 with the compositor off), `mise run deploy U-L6FOCRTWQF2L36PP trial-view`, four times (the last at ebccdb15), each exit 0 with its logs held, 9 rung runs, none void, others 1.0 to 4.3 %: **the frame limit holds at 128 m and breaks at 160 m, settled, bound by the join** (the 5 s connect-to-playable budget: 128 m joined in 3.5 to 4.4 s, 160 m in 4.9 to 6.1 s); every other figure held with room at 192 m (GPU p99 3.6 ms of 14, frame p99 2.5 ms of 8). At 160 m the workers' queue is full: `submit` refused 1,292 to 2,306 a run with all 16,384 tasks out, none at 128 m (at most about 11,000 out), so the report qualifies the limit "pressure seen"; that is pressure, not proof it caused the join (B-F5YAB3CRTBGGMUYX, L-VCVFIH5LDN32DY64).
- The reference machine is rob1 again (D-RU5OXNOXJ2EKDEIZ: i7-6820HQ, Radeon HD 8890M), not the i5-8250U the view trial ran on above; deploys from deb15 at main c5b325f3 drew on rob1's integrated Intel HD 530, as MORK_DEPLOY_ENV sets MORK_DISPLAY=:0 and no DRI_PRIME=1 (the Radeon answers as AMD VERDE, radeonsi, under DRI_PRIME=1); those figures are evidence only, since the budgets are judged on the Radeon (the owner, 2026-12-10)
- Actors trial on rob1 (HD 530), mise run deploy U-X5SCOV2KF2G6VDXU trial-actors, exit 0, measured, governor powersave, others 1.8 to 5.0 %: frame settled, holds at 128 actors, not at 192, bound by system.max (3 ms; 1.8 to 2.3 ms at 128, 2.4 to 3.3 at 192); actors.gpu-share settled, holds at 384, not at 512 (3.6 ms at 384, 4.7 at 512; its budget deferred, D-I3IQ65MTM54VNXKW); GPU p99 3.1 ms at 128, 6.5 at 512; resident 226 MiB; join 2.9 to 3.3 s. Logs: $MORK_BUILD/d55edcba8856/deploy/U-X5SCOV2KF2G6VDXU-c5b325f352/trial-actors
- Players trial on rob1: exit 1 at rung 1, 'the scenario printed no figures', though the scenario ran and held (1 seated, tick p99 73 us, steady 79 kbit/s, trial: holds): libtest prints 'test players_limit ... ' before the test's own output on the same line, and logs.rs reads only lines that start with 'players: ', so the players trial has never read a rung through a bundle
- View trial on rob1 (HD 530): exit 1 at rung 32 m: the rung's frame run ended 1 on frames.sh's gate 'frames came every 887 us at their median, slower than 15 tenths of the 575 us of work in them' (unsynced, 1129 fps): at 32 m on this machine presenting a frame costs more than drawing it, so the gate fails a run that holds every budget
- Trials on rob1's Radeon (DRI_PRIME=1, powersave, compositor off) at ae0d0e23, task/trial-rungs merged f245969e (CI 48484772626): view, exit 0, 9 rung runs none void: holds at 128 m (GPU p99 5.4 of 14 ms, frame p99 2.2 of 8 ms, join 2.9 of 5 s), not at 160 m, unsettled, bound by the single-system worst frame (terrain upload 3,064 us in one run, 2,385 and 2,602 in the confirming two); 192 m breaks worst frame and join. Players, exit 0, 11 rung runs none void: holds at 24 players, not at 32, settled, bound by the steady rate (256 kbit/s at 24, 271 to 280 at 32); tick p99 1.2 to 2.0 of 8 ms. The unsynced frame gate allows 2,000 us of presenting (D-5Z5Q2DZOX7OJWKY5, L-OZNIB5CZTFPYQMXY). GPU memory reads 0 there (B-FOYAMUIRWG6ZJ7LT); the players join reads about 5 s at every rung (B-QXMC4MREPKVBUYV4). Logs: task/trial-rungs' Evidence.
- Actors trial on the reference machine (mise run deploy U-X5SCOV2KF2G6VDXU trial-actors at d3db90a0, 557 s, exit 0; governor powersave): actors.gpu-share settled, holds at 256 actors, breaks at 384 (5.8 ms of 4); frame unsettled, holds at 96, breaks at 128 on system.max (noisy, 1.8-3.0 ms of 3 at 96). Results archive on the reference machine at ~agent1/mork-runs/U-X5SCOV2KF2G6VDXU-d3db90a0d2-trial-actors/out/trials-rob1-d3db90a0d2.tar.gz; logs in the build's deploy/U-X5SCOV2KF2G6VDXU-d3db90a0d2/trial-actors.
- Owner, trials sheet: present-allowance = keep (2,000 us), view-160 = more-runs (run 160 m more times on the reference machine to settle it), refresh-gate-allowance = allow-both (the presenting allowance in frames.sh's refresh check too).
- task/poll-subtree (U-3WTB5CTBAC2SBPKF): the trial poll reads only the supervisor's subtree (tools/harness/src/trial/rung.rs#Find), 1.08 ms of CPU a pass on the reference machine's view trial (0.95 to 1.21 a run) against the full scan's 7.4 to 9.6 ms; its cost now grows with the run's threads (B-3QG5W2WGPMNNQL4I)
- task/view-unwhole (U-4K5XRS4XPRSRJPTF, merged at 683b3a89; CI 48787805196 at 9ce648dc): the view trial ends `capped-whole` on the third rung run in a row void only because the view was not whole as its window closed (D-ECQHIVSISCPWTPCY, tools/harness/src/trial/walk.rs#attempt); until a run's client and server status reach the driver such a cap can be a failed process (B-NDUF6IGMNBTIMFDF), and a cap at the lower boundary rung in Confirm comes out unsettled, a walk rule DESIGN's Walking the rungs does not yet state (B-WE6BMSOP6SZZ4XLC)
- task/bundle-cost (U-4GEEEVJZ5BEROGOU, merged at 9230aecb; CI 48787745429 at 597b4e79): the results archive's line gives its size, as bundle-archive.sh's does (scripts/trial.sh); a view trial's archive is about 5 MB and the bundle 61.7 MB packed, 71 % of it debug info; neither size is budgeted, and their trend is to be kept per merge (the owner, D-KYQJMLQT7PWN4AUQ, task/size-trend); stripping the debug info takes the bundle to 17.8 MB packed (B-QC7NA3U4P2F2E7IH)

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog (perf): an edits trial: builds a second shown, the windowed client building in its own view at rungs of whole server ticks between builds (break and place every 15, 8, 4, 2, 1 ticks, the last one build a tick, the most one client may ask; the server's desk cap bounds the rest, D-6SOY4R5SXJMLFWWL); judged on the frame's budgets, edit-shown, mesh-job and terrain-upload p99 reported; the server's whole-run tick reported, not judged. Reuses dig.sh with its rates as arguments and the trial driver
- [ ] backlog: the trials' software checks in CI's Scenarios step: each drawn trial's first rung under llvmpipe and players' first rung headless, after B-ZMJ5UBTQ43G7MLIE's frame run joins that step, so a broken trial shows before a deploy; never a limit
- [x] backlog: note on B-RETNLXFQNLMZ63M3 that its "count included" is declined: the crowd's framing, kind and default count move into the `trial-actors` content set, and the count stays a run argument (`--actors`), as it drives the client's own measuring load, not the game's
- [ ] backlog (perf): the standing frame scenario reads its figures over a measured window, as the trials do; it moves every baseline, so it is its own change
- [ ] decision: slice/test-shape's measured run (scenarios, D-XZPKTZAKR3B25SHE) reads trials.json's budgets, and the server's figures (tick, load overruns, missed ticks, rates) are added there; trials.json stays limits' home of the budgets and the trials' runs are unchanged (agreed with slice/test-shape, U-ZNOMEY6DKQTPHO2G)

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 DESIGN.md: four fixtures over today's step runs, the steady window, one report, the bundle by deploy and by hand; six owner calls
- 2026-12-09 DESIGN.md revised after the lead's Fable review: trials and rungs for fixtures and steps; three trials (edits and CI checks to Harvest); two units, the instruments before harness-language step 1; the void verdict in the rung run; players a fresh process a rung, host-bound apart; one home per number; the window ends the visit; verdict states breaks-at-floor and capped-memory; the display settled
- 2026-12-09 owner (sheet limits/limits.ask.json): words=trial-rung, when=split, composited=lower-bound (and every stamp records whether a compositor runs; the owner's machine runs none, as far as they know), rules-elsewhere=measured-only, windows=linux-first, ui-trial=defer, return=scp. The owner also wants to watch a trial run and say whether it feels OK: a trial on the owner's machine is watched in its window, and the report keeps a line for the owner's feel per trial.
- 2026-12-09 overarching review 10: the players trial's text follows the scenario (walkers and one viewer at the centre, seats raised to the rung, CPU attributed as the process clock allows); the scenario was right, the design text the lead's
- 2026-12-09 owner (review-9, view-rungs): raise MAX_SLOTS to 65,536 inside the limits slice (reaches 256 m). The owner's comment: a powerful machine should not be limited by a low hard cap; the view cap is a soft one, set from an in-vitro measurement and a heuristic, not a fixed low number (D-CBCY)
- 2026-12-09 owner (review-9, stamp-importance): D-RD4M4XKIL3AKTVZI is ranked structural
- 2026-12-10 trials on rob1 from deb15: actors settled (frame 128, gpu-share 384); players and view fail on two defects (Next)
- 2026-12-10 drive: the owner's calls on the presenting allowance and the 160 m rung asked on drive-calls/2026-12-10-trials (dert shelf)
- 2026-12-11 fix/review-35 (overarching review 35, finding 2): criterion 1 and DESIGN's Problem name scenarios.sh where bench.sh was, retired by slice/test-shape's step 6
