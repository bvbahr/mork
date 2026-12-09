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

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The cap (criterion 2). MAX_SLOTS is 65,536 (core/src/content/client.rs); the worker queues are sized by `workers::MAX_QUEUED_TASKS` (16,384 tasks out: queued, in work or done and not yet taken back), and a task past it is refused and listed to be tried again, the path a full slot list already took (replica.rs `request`, `retop`, `mesh`). Memory (D-PSG42SGCEEZ762OS): the cap itself costs nothing until content asks for it, as a session block is sized from its content's view distance; the two queues in the process block shrink from 2 x 49,152 to 2 x 16,384 words (384 KiB to 128 KiB; tied to the raised cap they would have been 1.5 MiB). What the cap lets content ask, `session::footprint` with the base set's pages per column, a palette of at most 256 kinds (one byte a voxel) and, in brackets, a wider one: 128 m 113 MB (179), 160 m 172 MB (271), 192 m 240 MB (379), 224 m 321 MB (507), 256 m 410 MB (649); the first refused is 280 m (73 x 73 x 13 chunks with the ring). Tests: `workers::tests::the_tasks_out_are_bounded_apart_from_the_slots_until_one_is_taken_back`, `content::client::tests::a_view_distance_lies_inside_the_world_and_what_the_session_holds` (256 m admitted, 280 m refused), run locally with `cargo test -p mork-core`.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 MAX_SLOTS raised to 65,536 (the owner, review-9) with the worker queues sized apart from it by MAX_QUEUED_TASKS; B-EGT3K2FIHTYBU37E consumed and its file deleted in this commit; the view rungs 160, 192, 224 and 256 m added as content sets
