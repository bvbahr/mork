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
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Held on criterion 2 for the owner's call on the light-work gate. The players fix (criterion 1) is in; left for it: CI on the branch (the lead's), then the players trial on the reference machine after merge.
The call: the view trial's 32 m rung failed frames.sh's unsynced gate on the reference machine's HD 530, frames every 887 us at their median against 575 us of work, over the 15 tenths (862 us) the gate allows, though every budget held. Judging such light work by the refresh alone (frames beating 9 tenths of it) was tried and withdrawn on review: a run of 575 us of work capped by a driver limiter at 120 fps on a 60 Hz screen (about 8,333 us a frame) would pass it, which the ratio gate fails; not every throttle holds frames to a refresh or past.
Options, the recommendation first:
1. (recommended) A bounded, measured allowance for presenting a frame beside the ratio: frames within 15 tenths of their work plus a fixed allowance in microseconds, set from the presenting cost measured on the reference machine (about 310 us at 32 m on the HD 530; about 240 us, 719 against 479, on the earlier one) with margin, and kept as a number of record. It passes the 32 m rung and still fails the 120 fps cap by thousands of microseconds; it holds for the standing frame scenario and the trials alike, one rule.
2. The view trial's rungs start higher on this machine, where the work outgrows the presenting cost. It changes no gate, but it moves the trial's rungs by the machine, and how high is itself a guess per GPU: a faster GPU meets the same miss at its own floor rung, so the trial would not find its floor there.
3. Accept beating the refresh as the throughput rule for light work (what this branch first did): simplest, and true to D-NBONQOCRU2UWE2FN's throughput bullet as written, but a frame limiter above the refresh would pass as valid throughput.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1 (players): world.sh pipes world-test through env.sh's `libtest_lines`, which ends libtest's `test <name> ... ` announcement where a test's output (or its result) follows it. logs.rs `a_players_rung_reads_from_the_log_world_sh_writes` reads the reference machine's own players line from that log shape (tick p99 73, steady 79, join 5.28 s, verdict holds, judged Holds) and shows the unended shape is not read; measure-test.sh proves `libtest_lines` on libtest's shape, a quiet test's result and the summary left alone. Locally, the release world-test (`build.sh linux --bundle`) run with `--nocapture --test-threads 1 --ignored players_limit`, MORK_TRIAL_PLAYERS=1, through `libtest_lines`: exit 0, `test players_limit ...`, then `players: 1 seated, ...` and `trial: holds` each at their line's start (world.sh itself waited on a host other agents held at 93 % CPU, so the binary ran through the same pipe without the wait).
- Criterion 2 (view): held for the owner's call (Next); nothing changed for it here.
- Suite: `mise run check` and scripts/measure-test.sh pass on this commit (the players fix alone); the whole `mise run test` (unmeasured) passed on the earlier tree that also held the withdrawn frames.sh change: rust tests 584 passed, 2 skipped, the suite 101 s of its 120 s, time not judged.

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
