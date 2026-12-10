---
phase: finalize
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
In: world.sh's log made well formed at its source (env.sh `libtest_lines`), the players reader proven on the reference machine's log; frames.sh's unsynced work-ratio gate given a bounded presenting allowance measured on the reference machine's Radeon (the owner's answer, D-5Z5Q2DZOX7OJWKY5); the view and players trials run on the reference machine.
Out: the GPU the trials draw on (the owner's); the trials' software checks in CI (slice Harvest).

## Context & constraints
- libtest, one test at a time and uncaptured (world.sh's `--test-threads 1 --nocapture`), writes `test <name> ... ` and ends that line only with the result, so the scenario's first line, `players: `, followed it on the same line; the harness reads every log by its lines' starts (logs.rs), and world.log is world.sh's own artefact, read by people and greps too, so the log is made well formed where it is written, not searched by the reader.
- frames.sh's unsynced gates (D-NBONQOCRU2UWE2FN): the frames must come within 15 tenths of the work in them (to catch a throttle), and where the work leaves a refresh room they must also beat the refresh. Presenting a frame is a per-frame cost the GPU timer and the main thread's CPU leave out, so light work fails the ratio alone (the HD 530 at 32 m: 887 us against 575 us of work). The refresh gate alone passes a frame limiter above the refresh (review, Log), so the ratio stays and gets an allowance added, not widened (D-5Z5Q2DZOX7OJWKY5).

## Next
Criterion 3: the lead pushes the branch, runs CI and a pi review, marks review 24's light-frame-gate answer applied and merges; the trials' results go up to slice/limits' Evidence.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1 (players): world.sh pipes world-test through env.sh's `libtest_lines`, which ends libtest's `test <name> ... ` announcement where a test's output (or its result) follows it. logs.rs `a_players_rung_reads_from_the_log_world_sh_writes` reads the reference machine's own players line from that log shape (tick p99 73, steady 79, join 5.28 s, verdict holds, judged Holds) and shows the unended shape is not read; measure-test.sh proves `libtest_lines` on libtest's shape, a quiet test's result and the summary left alone. Merged to main 49003f7c (CI 48477382437 green, linux and windows; pi reviewed).
- Criterion 2 (view), the presenting cost on the reference machine's Radeon (VERDE, radeonsi, DRI_PRIME=1; powersave; X :0, compositor off, 60.02 Hz), `mise run deploy U-RUISFG4T5AVRXFOM frame-unsynced trial-view-<m>` at 7b14682f clean, each exit 0, measured under the lock, the cost read as the frame interval's p50 upper bound less the slower of the GPU's and the main thread's p50 upper bounds: 32 m 3,551 − 2,495 = 1,056 us (282.5 fps, others 1.2 %); 32 m again 3,551 − 2,463 = 1,088 us (282.8 fps, others 1.1 %); 48 m 3,999 − 2,943 = 1,056 us (250.8 fps, others 1.3 %, terrain's GPU 2.4 times 32 m's). The cost holds per frame as the work grows, so it is added as a fixed allowance: frames.sh `frames_present_allowance_us`, 2,000 us, nearly twice the largest; the HD 530's was about 310 us. Without it the Radeon's 32 m frames passed the ratio with 191 us to spare. Logs: /tmp/claude-1002/s/904752232464/scratchpad/U-RUISFG4T5AVRXFOM/m32-1, m32-2 and m48-1 on the build host.
- Criterion 2, the test: measure-test.sh `paced` feeds `frames_unsynced_gates` at 60 Hz: the HD 530's 32 m shape (887 against 575) and the Radeon's (3,551 against 2,495) pass; a 120 fps limiter over 575 us of work (8,333 us, which beats the refresh) fails the ratio; the first interval past 1.5 times the work plus the allowance fails and the one at it passes.
- View trial on the reference machine's Radeon (same machine line as above), `mise run deploy U-X5SCOV2KF2G6VDXU trial-view` at ae0d0e23, exit 0 in 315 s, 9 rung runs, none void, none failed by a gate, others 1.1 to 2.7 %: 32 m holds (281.7 fps, frames beat the refresh), 64 m and 128 m hold; **the frame limit holds at 128 m and not at 160 m, unsettled, bound by system.max**: terrain-upload's worst frame at 160 m was 3,064 us in its first run (budget 3,000) and 2,385 and 2,602 in the two confirming runs, which held; at 128 m GPU p99 5.4 ms of 14, frame p99 2.2 ms of 8, join 2.9 s of 5; 192 m broke system.max (terrain-upload 3.1 ms p99) and join (6.0 s), with 6,390 submits refused at the workers' queue. The client reports 0 bytes of GPU memory on the Radeon at every rung (Harvest). (A first attempt exited 1 before it shipped: its bundle met the suite's build of the same checkout; not a run.)
- Players trial on the reference machine, `mise run deploy U-X5SCOV2KF2G6VDXU trial-players` at ae0d0e23, exit 0 in 653 s, 11 rung runs, none void, others 0.3 to 1.1 %, every rung's figures read from world.sh's log: **the server limit holds at 24 players and not at 32, settled, bound by steady** (the steady send rate to the busiest player: 256 kbit/s at 24, at the budget; 271 to 280 at 32); tick p99 1.2 to 1.4 ms at 24 and 1.8 to 2.0 at 32 of 8, no load overruns or missed ticks; the report's join reads 4.9 to 5.3 s at every rung, one player included, not judged by this trial (owner, report).
- Trials' logs: /tmp/claude-1002/s/904752232464/scratchpad/U-RUISFG4T5AVRXFOM/trials-ae0d0e23 on the build host (report.md under each run/trials/<trial>).
- Suite at ae0d0e23: `mise run check` passes; the whole `mise run test` (unmeasured) passes, rust tests 626 passed, 2 skipped, measurement glue among its steps, 104 s of its 120 s, time not judged; measure-test.sh alone failed once in its deploy stand-in (a broken pipe in budget_run_measures, Harvest) and passed on rerun.
- Merged to main f245969e (CI 48484772626 green; measure-test.sh passes on the merged tree). Review 24's sheet marked applied (both answers in).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog (dropped): drop B-TC6CGWP5ON2TKPVY (the unsynced frame gate fails trials at very high frame rates): the presenting allowance (D-5Z5Q2DZOX7OJWKY5) covers the 32 m misses it records (719 against 718.5 us)
- [x] learning (L-OZNIB5CZTFPYQMXY): presenting a frame on the reference machine is a fixed cost per frame the GPU timer and the main thread's CPU leave out, about 1.1 ms on its Radeon through DRI_PRIME (the same at 32 m and 48 m) and about 310 us on its HD 530, so at high frame rates the frame interval is not a multiple of the work
- [x] backlog (already fixed on main by fe34accd, budget_run_listed reads the list whole): budget_run_measures (scripts/budget.sh) pipes `bundle-run.sh --list` into `grep -q` under pipefail, so a producer that writes after grep has matched and exited takes SIGPIPE and the run is refused as not one of bundle-run.sh's runs (exit 2); seen once in measure-test.sh's deploy stand-in (bundle-run.sh line 29, printf: write error: Broken pipe), passed on rerun. A defect on main that can fail a real deploy
- [x] backlog (perf, B-FMXAUQXJ4VPGVLQ7): the client reports 0 bytes of GPU memory on the reference machine's Radeon (radeonsi through DRI_PRIME; the view trial at every rung), so the gpu-memory budget is judged on a reading that measures nothing there
- [x] backlog (perf, B-QXMC4MREPKVBUYV4): the players trial's join reads 4.9 to 5.3 s at every rung on the reference machine, one player included, against the 5 s join budget, which that trial does not judge; whether the scenario's join is the budget's join is to be established
- perf: the gate that judges throughput runs, not the game: the presenting cost measured on the reference machine (Evidence) and the allowance set from it; no gap left in this unit

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 world.sh's log made well formed (libtest_lines); frames.sh's work-ratio gate kept to work that fills most of a refresh
- 2026-12-10 review (pi): the refresh alone passes a frame limiter above the refresh; the frames.sh change withdrawn, the light-work gate held for the owner's call
- 2026-12-10 owner (review 24, light-frame-gate = measured-allowance): presenting cost measured on the Radeon; frames.sh's unsynced gates take a 2,000 us presenting allowance (D-5Z5Q2DZOX7OJWKY5), proven by measure-test.sh
- 2026-12-10 view and players trials on the reference machine's Radeon at ae0d0e23: view holds at 128 m (160 m unsettled, terrain-upload's worst frame), its 32 m rung passing; players holds at 24 (steady)
- 2026-12-10 phase execute → finalize
