---
phase: execute
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - the view trial's 128 m and 160 m rungs measured on the reference machine with the worker queue's capacity at 16,384, 32,768 and 65,536 (each a build of its own, allocated before the freeze, its process block bytes stated), several runs a rung, joins, refusals and high-water reported per variant
  - a finding that says how much of the 160 m join is the queue and how much the machine, as far as the runs show, with its spread
  - 'main keeps MAX_QUEUED_TASKS at 16,384: the variants are measurement builds only; the owner''s call is put with the numbers'
---

# task/queue-variants

## Purpose
Tell how much of the view trial's 160 m join on the reference machine (4.9 to 6.1 s against the 5 s budget) comes from the workers' queue capacity and how much from the machine, so the owner can decide whether to raise `workers::MAX_QUEUED_TASKS`, and at what memory.

## Scope
In: three measurement builds of the capacity (16,384, the baseline, on this branch; 32,768 and 65,536 on scratch branches `task/queue-variants-<cap>`, each one commit off this branch that changes the constant alone), each run on the reference machine through `mise run deploy U-WJMMLBXXXHKHF4T6 trial-view`, interleaved; the table, the finding and the owner's options here.
Out: changing the capacity on main (the owner's call); any change to the trial driver or the runs (none is needed: see Next); merging the scratch branches, which are removed when done.

## Context & constraints
- The capacity's one home is `workers::MAX_QUEUED_TASKS` (core/src/workers.rs); the C API mirrors it as `MORK_MAX_QUEUED_TASKS` (capi/src/state.rs) under a const assertion, so a variant's commit changes that mirror with it or does not build.
- Both queues (jobs and done) are `Fifo<u32, MAX_QUEUED_TASKS>` in the process block, so each queue word costs 4 bytes twice: 128 KiB at 16,384, 256 KiB at 32,768, 512 KiB at 65,536; the client prints the process block's bytes when it freezes (`memory process frozen: block`), allocated before the freeze (D-PSG42SGCEEZ762OS).
- The trial driver walks the rungs by its one rule (Ascend, Narrow, Confirm) and has no way to run chosen rungs; a whole view trial is about 5 min of rung runs, and with its limit between 128 and 160 m gives three runs of each. Should a variant move the limit, the walk's Confirm moves with it, and 128 m gets fewer runs.
- deploy replaces `$MORK_OUT/deploy/<unit>-<name>/<run>/` on each run, so each run's logs are copied aside before the next deploy of the same build.

### Origin
Promoted from backlog: B-F5YAB3CRTBGGMUYX perf: measure fixed-capacity worker queues on the view trial's 128 and 160 m rungs

### Why
perf (task/trial-driver). The view trial's join limit on the reference machine is 128 m, and at 160 m, the first rung past it, the workers' queue is under pressure: 1,441 to 1,784 `submit` refusals a run (at 59ddab50; 1,292 to 2,306 at ebccdb15), `workers::MAX_QUEUED_TASKS` (16,384) all out in every run, none refused at 128 m (at most 10,919 to 11,187 out). A refusal proves pressure, not that it caused the 5.2 to 5.8 s join, so the limit cannot yet be laid on the queue or on the machine.

### Notes
Measure controlled fixed-capacity variants: the queue's capacity declared at, say, 16,384, 32,768 and 65,536, each allocated before the freeze with its footprint stated (D-PSG42SGCEEZ762OS), on the 128 m and 160 m rungs (`mise run deploy <unit> trial-view`, or the two rungs alone), to tell how much of the join is the queue and how much the machine. The result feeds the owner's call on whether to remove the queue bottleneck, and at what memory cost (each 16,384 tasks more is 2 x 64 KiB of queue words in the process block). The capacity's one home is `workers::MAX_QUEUED_TASKS` (core/src/workers.rs), held to the client's `MORK_MAX_QUEUED_TASKS` by a const assertion.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Rounds 2 and 3 running (round 1 done: every run exit 0, none void); then the table, the finding and the owner's options. Builds: 16,384 at d8b49240 (detached worktree), 32,768 at 6be8fdb5 (`task/queue-variants-32768`), 65,536 at 8fe7edd4 (`task/queue-variants-65536`); each run's logs kept under /home/agent1/scratch/mork/U-WJMMLBXXXHKHF4T6/<cap>-r<round>/.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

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
