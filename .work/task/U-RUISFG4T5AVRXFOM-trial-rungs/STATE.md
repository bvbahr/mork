---
phase: execute
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - harness trial reads the players scenario's figures from a rung run's log as world.sh prints it through libtest, proven by a test fed that log shape
  - the view trial's rungs are judged on the trial's budgets, not failed by a gate that measures presentation pacing rather than a budget (or the gate's place in a rung is justified and the rungs chosen so it holds), proven by a test
  - CI green on the branch
---

# task/trial-rungs

## Purpose
The players and view trials run through on the reference machine: the players trial reads its scenario's line behind libtest's own 'test <name> ... ' prefix, and the view trial's low rungs are not failed by frames.sh's unsynced-pacing gate on a machine that presents slower than it draws (slice/limits Evidence and Next)

## Scope
In: world.sh's log made well formed at its source (env.sh `libtest_lines`), the players reader proven on the reference machine's log; the view trial's light rungs and frames.sh's unsynced work-ratio gate, as a call for the owner (Next), frames.sh unchanged here.
Out: running the trials on the reference machine (the lead's, after merge); the GPU the trials draw on (the owner's); the trials' software checks in CI (slice Harvest).

## Context & constraints
- libtest, one test at a time and uncaptured (world.sh's `--test-threads 1 --nocapture`), writes `test <name> ... ` and ends that line only with the result, so the scenario's first line, `players: `, followed it on the same line; the harness reads every log by its lines' starts (logs.rs), and world.log is world.sh's own artefact, read by people and greps too, so the log is made well formed where it is written, not searched by the reader.
- frames.sh's unsynced gates (D-NBONQOCRU2UWE2FN): the frames must come within 15 tenths of the work in them (4b71cb56, to catch a throttle "a throttled screen would leave far behind"), and where the work leaves a refresh room they must also beat the refresh (48cf5ef6). On the reference machine's HD 530 at 32 m the frames came every 887 us at their median against 575 us of work (1,129 fps): the gap, about 310 us, is presenting a frame, a per-frame cost the GPU timer and the main thread's CPU leave out, systematic rather than noise (B-TC6CGWP5ON2TKPVY records the same gate missed by a hair on the earlier reference machine, 719 against 718.5 us). Which light-work runs count is a measurement-validity policy, so it is the owner's (Next).


## Next
Criterion 2, the owner's answer (2026-12-10, review 24's sheet drive-calls/2026-12-10-review-24.ask.json, light-frame-gate = measured-allowance): frames.sh's unsynced gate passes frames within 15 tenths of their work plus a bounded presenting allowance in microseconds, measured on the reference machine's Radeon (DRI_PRIME=1, the GPU the budgets are judged on) with margin and kept as a number of record; a test shows a 120 fps driver cap on a 60 Hz screen still fails it. Then the view and players trials on rob1 (mise run deploy U-X5SCOV2KF2G6VDXU trial-view, trial-players), then mark the sheet applied. The players fix is merged (49003f7c).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1 (players): world.sh pipes world-test through env.sh's `libtest_lines`, which ends libtest's `test <name> ... ` announcement where a test's output (or its result) follows it. logs.rs `a_players_rung_reads_from_the_log_world_sh_writes` reads the reference machine's own players line from that log shape (tick p99 73, steady 79, join 5.28 s, verdict holds, judged Holds) and shows the unended shape is not read; measure-test.sh proves `libtest_lines` on libtest's shape, a quiet test's result and the summary left alone. Locally, the release world-test (`build.sh linux --bundle`) run with `--nocapture --test-threads 1 --ignored players_limit`, MORK_TRIAL_PLAYERS=1, through `libtest_lines`: exit 0, `test players_limit ...`, then `players: 1 seated, ...` and `trial: holds` each at their line's start (world.sh itself waited on a host other agents held at 93 % CPU, so the binary ran through the same pipe without the wait).
- Criterion 2 (view): held for the owner's call (Next); nothing changed for it here.
- Suite: `mise run check` and scripts/measure-test.sh pass on this commit (the players fix alone); the whole `mise run test` (unmeasured) passed on the earlier tree that also held the withdrawn frames.sh change: rust tests 584 passed, 2 skipped, the suite 101 s of its 120 s, time not judged.
- Criterion 1 merged to main 49003f7c (CI 48477382437 green on the branch merged with the reconciled main, linux and windows; pi reviewed).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: drop B-TC6CGWP5ON2TKPVY (the unsynced frame gate fails trials at very high frame rates): this task removes the work-ratio gate where the work leaves a refresh room, so the 32 m misses it records (719 against 718.5 us) cannot recur
- [ ] learning: on the reference machine's HD 530 at 32 m a frame came about 310 us after its 575 us of work (887 us at 1,129 fps): presenting a frame is a fixed cost the GPU timer and the main thread's CPU leave out, so at very high frame rates the frame interval is not a multiple of the work
- perf: no performance surface of the game: the change is how world.sh writes its log (one sed in the pipe, line by line); nothing measured, no gaps left

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 world.sh's log made well formed (libtest_lines); frames.sh's work-ratio gate kept to work that fills most of a refresh
- 2026-12-10 review (pi): the refresh alone passes a frame limiter above the refresh; the frames.sh change withdrawn, the light-work gate held for the owner's call
