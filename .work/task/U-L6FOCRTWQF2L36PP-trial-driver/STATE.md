---
phase: execute
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - The trial driver walks the rungs of the actors, view and players trials as the limits slice's DESIGN.md says (Walking the rungs, One home per number, The steady window, KPIs and the one report, Packaging, Measurement validity), in the harness crate (tools/harness, D-SW75FPCZYXXXX77O), each rung a run that exists today, judged by the harness's void rules
  - 'The client''s chunk-slot cap MAX_SLOTS is raised to 65,536 (the owner, review-9: view-rungs = raise-slots, so the view trial reaches 256 m), with the worker queues sized apart from it if B-EGT3K2FIHTYBU37E says so; a hold at the cap is reported as the engine''s cap, not as the machine''s limit'
  - The driver's laws are unit-tested in the crate and its shell side in scripts/measure-test.sh, CI green on linux and windows; one trial run from a bundle on the reference machine through mise run deploy produces the one report with its stamp
---

# task/trial-driver

## Purpose
The limits slice's second unit: the driver that walks a trial's rungs, judges each ran rung against the budgets and writes the one report (the slice's DESIGN.md), so that "how much fits on this machine" has an answer; and the engine's view cap raised so that the view trial can reach 256 m.

## Scope
In: MAX_SLOTS raised to 65,536 with the worker queues sized apart from it (B-EGT3K2FIHTYBU37E, consumed here); the view rungs content admits up to 256 m; the harness's `trial` subcommand (walking, verdicts from tools/harness/trials.json, the memory poll, report.json and report.md); the bundle-run entries and bundle.sh shipping trials.json; the shell side in measure-test.sh; a first view trial on the reference machine.
Out: whatever the Harvest lists as follow-on, each line saying why.

## Context & constraints
- The trial instruments are merged (task/trial-instruments): the measured window and `window:` line, p95, the void verdict in every frame run that measures and in world.sh, the `trial-*` sets and `players_limit`.
- Harness code lives in tools/harness (D-SW75FPCZYXXXX77O); the rung run judges void, the driver reads its exit (DESIGN.md, Shape); each number has one home (DESIGN.md).
- Static allocation (D-PSG42SGCEEZ762OS): MAX_SLOTS is a declared capacity; raising it must state its memory cost.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
CI on the branch (ci.yml, linux and windows); then review and merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The cap (criterion 2). MAX_SLOTS is 65,536 (core/src/content/client.rs); the worker queues are sized by `workers::MAX_QUEUED_TASKS` (16,384 tasks out: queued, in work or done and not yet taken back), and a task past it is refused and listed to be tried again, the path a full slot list already took (replica.rs `request`, `retop`, `mesh`). Memory (D-PSG42SGCEEZ762OS): the cap itself costs nothing until content asks for it, as a session block is sized from its content's view distance; the two queues in the process block shrink from 2 x 49,152 to 2 x 16,384 words (384 KiB to 128 KiB; tied to the raised cap they would have been 1.5 MiB). What the cap lets content ask, `session::footprint` with the base set's pages per column, a palette of at most 256 kinds (one byte a voxel) and, in brackets, a wider one: 128 m 113 MB (179), 160 m 172 MB (271), 192 m 240 MB (379), 224 m 321 MB (507), 256 m 410 MB (649); the first refused is 280 m (73 x 73 x 13 chunks with the ring). Tests: `workers::tests::the_tasks_out_are_bounded_apart_from_the_slots_until_one_is_taken_back`, `content::client::tests::a_view_distance_lies_inside_the_world_and_what_the_session_holds` (256 m admitted, 280 m refused), run locally with `cargo test -p mork-core`.

- The driver (criterion 1). `harness trial run <actors|view|players> <folder>` (tools/harness/src/trial/): plan.rs reads tools/harness/trials.json, the one home of the client's budgets (each citing D-CBCY4M2MH23FPM7A), the rungs and the memory cap, and refuses it whole for anything missing, unknown or out of order; walk.rs is Ascend, Narrow, Confirm and Stop over a `Rungs` runner and nothing else; rung.rs runs each rung as the run that exists today (crowd.sh at the count, frame-unsynced.sh on trial-view-<m>, world.sh `--ignored players_limit` with MORK_TRIAL_PLAYERS) in `rungs/<value>-<run>/` through env.sh's new `MORK_RUN_DIR`, its output in console.log, its process tree's resident memory polled every 250 ms against 80 % of MemAvailable at its start and ended there (capped-memory); logs.rs reads the figures from the lines the runs print and judges each limit on bucket upper bounds, the players' by the scenario's own `trial:` line; report.rs writes report.json and report.md. A view rung run that is void only because its window never opened, on a host the void rule (verdict.rs `why_void`, through the new `counts`) says was quiet, is the view's join cap, `capped-join`, not a void (DESIGN.md's Cap column: "a join that does not finish inside the visit's timeout"). A limit that holds at the last rung is reported as the engine's cap (`engine_cap`, and "the engine's cap, not this machine's limit" in report.md), criterion 2's second half. All three trials are wired: bundle-run.sh's runs trial-actors, trial-view, trial-players (each a measurement, the first two drawn) run scripts/trial.sh, and bundle.sh ships trials.json.
- Tests (criterion 3, the crate and the shell): `cargo test -p mork-harness` 47 pass locally: walk.rs's laws (ascend's stride and last rung, narrow on runs already made, confirm's three-each and its settled/unsettled rule, breaks-at-floor, holds-at-cap, void re-run and third void, failed, capped stops the ascent, host-bound), logs.rs (the lines read, KPIs on upper bounds, actors' share, verdicts, the scenario's line), plan.rs (the checkout's trials.json loads; every view rung has its set and every set is a rung; refusals), report.rs, and tests/trial.rs, the harness as a process over a stand-in rung script (a void rung re-run, the walk to 48/64 settled, report.json and report.md). measure-test.sh: the trials measure as their rung runs do (drawn ones not in software) and MORK_RUN_DIR moves a run's folder. clippy and rustfmt clean; lint-shell clean. The harness's dev build with serde_json: cold 3.9 s, warm 0.3 s (D-SW75FPCZYXXXX77O's ceiling 10 s and 2 s).
- The first trial on the reference machine (criterion 3): `mise run deploy U-L6FOCRTWQF2L36PP trial-view` at 6c89c73d, exit 0, 421 s from start to logs back, logs-hold passed on every rung's stamp. britkab2 (i5-8250U, UHD 620, powersave, balanced on AC, X :0 with the compositor off, reference true): 9 rung runs, none void, others 1.0 to 4.0 %. Ascend 32, 64, 128 held, 192 broke; Narrow 160 broke; Confirm 128 held 3 of 3 and 160 broke 3 of 3: **frame settled at 128 m, not at 160, bound by join** (the 5 s connect-to-playable budget: 128 m joined in 3.6 to 4.4 s, 160 m in 5.3 s). Every other figure held with room at 192 m: GPU p99 3.6 ms of 14, frame p99 2.5 ms of 8, resident 358 MiB, GPU memory 225 MiB; 128 m draws at 449 fps unsynced with GPU p99 2.1 ms.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: DESIGN.md's Risks bullet "**The view trial's rungs past 128 m.**" is settled (the owner, review-9: raise-slots; task/trial-driver): replace it with "- **The view trial's top rungs.** MAX_SLOTS is 65,536 (`core/src/content/client.rs`), so content admits the view up to 256 m by 48 m (58,357 chunks with the ring) and refuses 280 m; the session block is sized from the content, so the cap costs nothing until a rung asks, and the workers' queues are sized apart from it (`workers::MAX_QUEUED_TASKS`). The 256 m session is about 410 MB (649 with a palette past 256 kinds), which the reference machine's 7.6 GB may meet as `capped-memory`." and in the trials table's view row replace "32, 48, 64, 96, 128 m horizontal, the rungs content admits; vertical 48 m throughout (D-CBCY's), coarse rings scaled with it. 160 to 384 m wait on the owner's call (Risks)" with "32, 48, 64, 96, 128, 160, 192, 224, 256 m horizontal (tools/harness/trials.json); vertical 48 m throughout (D-CBCY's), coarse rings scaled with it".
- [ ] backlog: DESIGN.md's table of states gains "| `capped-join` | a view rung run whose measured window never opened (the view was not whole in the window's longest wait) on a host the void rule says was quiet (verdict.rs `counts`); the limit is then "below this rung, bound by the join" |", and its report.json sketch follows the driver: a rung's `verdicts` map each limit to its verdict, `broke` as `{kpi, said}` and the `figures` judged, `outcome` says ran, void, failed, capped-memory or capped-join, and each limit entry carries its own `spread` and `engine_cap`.
- [ ] backlog: B-KNPYPSBAFAV4TXTJ says "raise MAX_SLOTS (the workers' queues are sized by it)": MAX_SLOTS is 65,536 now and the queues are sized apart (`workers::MAX_QUEUED_TASKS`, task/trial-driver); rewrite the line as "raise the slots content asks for, which MAX_SLOTS (65,536) admits; the workers' queues are sized apart from it".
- [ ] backlog: deploy's `harness logs-hold` verifies every stamp under out/run, so a trial with a rung run void because its stamp was refused (a governor or power line that changed) fails the hold for the whole trial, though the trial counted the rung as void and went on. Let logs-hold hold a trial by its report: every stamp a ran rung's report entry names verifies, a void one need not.
- [ ] backlog: `trial compare <report.json>...` (DESIGN.md, The report; criterion 3 of the slice) and the results archive `out/trials-<host>-<name>.tar.gz` with `mise run bundle` (DESIGN.md, Packaging) are not in task/trial-driver: the driver and its one report come first, and compare needs two machines' reports to be worth its code.
- [ ] backlog: a view rung whose view is not whole as its window closes ("not whole at close") is void by frames_judge, so a view too far to keep whole ends the trial void after three, not as a limit. If the first reference-machine trials show it at the top rungs, judge it as the join cap is (rung.rs), by the void rule alone.
- [ ] learning: perf: the harness gains serde_json (no derive), already in the lockfile for tools/assets; its dev build is cold 3.9 s, warm 0.3 s on rob1, inside D-SW75FPCZYXXXX77O's 10 s and 2 s.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 MAX_SLOTS raised to 65,536 (the owner, review-9) with the worker queues sized apart from it by MAX_QUEUED_TASKS; B-EGT3K2FIHTYBU37E consumed and its file deleted in this commit; the view rungs 160, 192, 224 and 256 m added as content sets
- 2026-12-09 the trial driver: `harness trial run` (tools/harness/src/trial/, trials.json), scripts/trial.sh, bundle-run's trial-actors, trial-view and trial-players, bundle.sh ships trials.json, env.sh's MORK_RUN_DIR; all three trials wired, `trial compare` and the archive left to the Harvest
- 2026-12-09 the first view trial on the reference machine through deploy: frame settled at 128 m, bound by the join
