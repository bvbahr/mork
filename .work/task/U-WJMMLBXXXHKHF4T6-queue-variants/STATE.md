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
Measured, and the recommendation checked by pi (kept, its wording qualified; applied here). It now waits for the owner's call (For the owner). The variant worktrees and scratch branches are removed.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Builds: 16,384 at d8b49240 (this branch); 32,768 at 6be8fdb5 and 65,536 at 8fe7edd4. Each scratch branch, `task/queue-variants-<cap>`, was one commit off d8b49240 that changed `workers::MAX_QUEUED_TASKS` and its asserted mirror `MORK_MAX_QUEUED_TASKS` (capi/src/state.rs), and nothing else. Neither was pushed or merged, and both are deleted.
- Runs: `mise run deploy U-WJMMLBXXXHKHF4T6 trial-view` from each build's worktree, bare, in three rounds (19:19 to 20:07, 2026-12-09), on the reference machine (powersave, on AC, X :0 with the compositor off). The rounds were interleaved in the fixed order 16,384, 32,768, 65,536, not randomised or counterbalanced, so effects of order or heat remain possible. The trial driver cannot run chosen rungs, so the view trial ran whole. Its walk was the same in every completed trial (32, 64, 128, 192, 160, then Confirm on 128 and 160), so each one gave three runs of 128 m and three of 160 m. Each build's repeats of a rung come from only 3, 2 and 2 completed trials.
- Voids: none in any rung run. Failures: 2 of the 9 trials (32,768 round 3 and 65,536 round 2) ended `failed` at their first rung, 32 m, before any rung that matters here. Each tripped frames.sh's unsynced gate: "frames came every 719 us at their median, slower than 15 tenths of the 479 us of work in them" (32,768), and 743 us against 487 us (65,536). The limits are 718.5 and 730.5 us, so the first missed by 0.5 us and the second by 12.5 us, at about 1,350 fps. At most 779 and 877 tasks were out in those runs, far below either capacity, so the queue's capacity did not cause them. So 32,768 and 65,536 have two counted trials each, and 16,384 has three.
- Logs: the copies kept are under /home/agent1/scratch/mork/U-WJMMLBXXXHKHF4T6/<cap>-r<round>/ (deploy's own folder is replaced on each run), with the text logs shelved at dert http://192.168.9.73:8765/_/s/rgyytear6b. One line per rung run is at http://192.168.9.73:8765/_/s/hcynyon7km.

| capacity | process block bytes | queue bytes (2 x 4 B x cap) | rung | runs | join s, min..max (mean) | refused submissions a run | most out (observed) | others % |
|---|---|---|---|---|---|---|---|---|
| 16,384 | 643,072 | 131,072 | 128 m | 9 | 3.56..4.49 (4.07) | 0 | 10,977..11,400 | 1.5..1.9 |
| 16,384 | | | 160 m | 9 | 5.21..5.89 (5.64) | 1,228..2,225 | 16,384 (the bound) | 1.2..2.1 |
| 16,384 | | | 192 m | 3 | 5.89..6.81 (6.24) | 13,919..14,305 | 16,384 (the bound) | 1.1..1.8 |
| 32,768 | 774,144 | 262,144 | 128 m | 6 | 3.60..4.57 (3.92) | 0 | 11,095..11,506 | 1.3..2.0 |
| 32,768 | | | 160 m | 6 | 5.63..6.29 (5.96) | 0 | 17,162..17,627 | 1.2..1.7 |
| 32,768 | | | 192 m | 2 | 7.54..8.58 (8.06) | 0 | 24,751..24,875 | 1.3..1.4 |
| 65,536 | 1,036,288 | 524,288 | 128 m | 6 | 3.46..4.29 (3.94) | 0 | 11,048..11,436 | 1.5..1.9 |
| 65,536 | | | 160 m | 6 | 5.51..6.37 (5.95) | 0 | 17,205..17,783 | 1.2..1.6 |
| 65,536 | | | 192 m | 2 | 7.72..8.03 (7.87) | 0 | 24,543..24,803 | 1.0..1.3 |

The 160 m joins one by one, in seconds: 16,384: 5.21 5.33 5.54 5.66 5.73 5.74 5.80 5.89 5.89; 32,768: 5.63 5.78 5.96 5.97 6.17 6.29; 65,536: 5.51 5.68 6.00 6.01 6.11 6.37.

A refusal is a submission `submit` turned away and retried at a later pump (replica.rs `request`): no task is dropped, and one task may be refused more than once. Others' share is the whole rung run's, the trial driver's memory poll among it; a low share does not exclude interference or heat during the join.

The process block grows by exactly the queue words: 131,072 bytes (128 KiB) from 16,384 to 32,768 and 393,216 bytes (384 KiB) to 65,536. It is allocated before the freeze (`memory process frozen`, D-PSG42SGCEEZ762OS).

**Finding.** These results hold only for the view trial's join, a static view filling from nothing, on the reference machine. They say nothing of a moving view's streaming, other content or other hardware.
- Refusals: raising the capacity removed every one observed. Across 32,768 and 65,536 there were none in all 12 runs at 160 m and all 4 at 192 m. 32,768 already removes them all through 192 m, and 65,536 shows no further benefit. The observed high-water at 160 m was about 17,200 to 17,800 tasks out; that is an observation, not what the rung needs.
- 160 m: no improvement in the join was observed. The mean was 5.64 s (5.21..5.89, n=9) at 16,384, 5.96 s (5.63..6.29, n=6) at 32,768 and 5.95 s (5.51..6.37, n=6) at 65,536. The rises of about 0.32 and 0.31 s are smaller than each build's own range (0.68, 0.66 and 0.86 s). Overlapping ranges are not a significance or equivalence test, so the runs show neither a slowdown nor a gain. None of the 21 joins at 160 m met the 5 s budget; the fastest was 5.21 s, at 16,384.
- 192 m: with the larger queues the observed mean joins were longer, 8.06 s and 7.87 s against 6.24 s (5.89..6.81), about +1.82 and +1.64 s. The ranges do not overlap, but there are only 3, 2 and 2 runs.
- 128 m: no clear change (means 3.92 to 4.07 s, ranges overlapping, at most 11,506 out, none refused).

The limits of the method: changing the capacity changes both which tasks are admitted and the order they are served in. The net join time therefore cannot isolate what the retries cost, any benefit that offsets it, or what the remaining bottleneck is. That would take counterbalanced repeats and timing of the join's stages.

What the runs do show: on this machine, no capacity tried shortened the 160 m join, so the view's join limit there stays at 128 m. Why the larger queues' joins are longer at 192 m was not measured. One untested candidate: refused tasks wait in the replica's own order of listed tasks, while a deep queue serves everything first in, first out.

## For the owner
Whether to raise `workers::MAX_QUEUED_TASKS` (B-F5YAB3CRTBGGMUYX's question; the limits slice's open call). The figures are for the view trial's join (a static view filling from nothing) on the reference machine only. A refusal is a retried submission, not a dropped task.
1. **Keep 16,384 (recommended).**
   - Why: raising the capacity removed every observed refusal at 160 m but gave no observed improvement in the join (means 5.64, 5.96 and 5.95 s), and none of the 21 runs met 5 s. At 192 m the larger queues' observed mean joins were 1.64 to 1.82 s longer, though on few runs. These results do not isolate what the refusals cost or establish the remaining bottleneck, but they give no measured reason to spend the extra memory.
   - Memory: no change (131,072 bytes of queue words in a 643,072-byte process block).
   - Join: 160 m in 5.21..5.89 s (mean 5.64, n=9), with 1,228 to 2,225 refused submissions a run; 192 m in 5.89..6.81 s (mean 6.24, n=3).
2. **Raise to 32,768.**
   - Memory: +131,072 bytes, 128 KiB (process block 774,144).
   - Join: 160 m in 5.63..6.29 s (mean 5.96, n=6), no improvement observed; 192 m in 7.54..8.58 s (mean 8.06, n=2), observed +1.82 s.
   - Already removes every refusal observed through 192 m.
3. **Raise to 65,536.**
   - Memory: +393,216 bytes, 384 KiB (process block 1,036,288).
   - Join: 160 m in 5.51..6.37 s (mean 5.95, n=6), no improvement observed; 192 m in 7.72..8.03 s (mean 7.87, n=2), observed +1.64 s.
   - No benefit observed beyond 32,768.

Neither raise was observed to bring 160 m within the 5 s join on the reference machine.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: on the reference machine, the view trial's join (a static view filling from nothing) improved in no run when the workers' queue was raised past 16,384. 32,768 and 65,536 removed every observed refusal (a refusal is a retried submission, not a dropped task) through 192 m. Yet the 160 m join's mean was 5.96 and 5.95 s against 5.64 s, within each build's range, and at 192 m the observed means were 1.64 to 1.82 s longer, on few runs. A full queue at a rung that breaks the join does not by itself show that the queue binds. This bears on what L-VCVFIH5LDN32DY64 left unmeasured, the share of the 160 m join the refusals cost: no share was observed, though the net join time cannot isolate it
- [ ] backlog (perf): why the view's join at 192 m on the reference machine was observed longer with a deeper workers' queue (mean 6.24 s at 16,384, n=3, against 7.87 and 8.06 s with nothing refused, n=2 each). Study it by counterbalanced repeats and timing of the join's stages, starting with the order a first-in, first-out queue serves a join's tasks in, compared with the replica's order for listed, refused tasks; then whether serving nearest first shortens the 160 m join on the reference machine (the 5 s budget, D-CBCY4M2MH23FPM7A)
- [ ] backlog: frames.sh's unsynced gate (frame interval at most 15 tenths of the work in it) failed the view trial's 32 m floor rung on the reference machine in 2 of the 9 trials here. One ran 719 us against a limit of 718.5 (missed by 0.5 us), the other 743 us against 730.5 (missed by 12.5 us), both at about 1,350 fps, where a frame takes under 0.75 ms and a little scheduling moves the ratio. Each ended the whole trial `failed` before any rung that matters. Make the gate robust at such frame rates: an absolute floor in microseconds beside the ratio, or a run that misses it judged void (run again) rather than failed
- [ ] learning: the trial driver cannot run chosen rungs, but one rung run alone is `mise run deploy <unit> frame-unsynced trial-view-<m>`, the same run the driver makes for that rung. A whole view trial is about 6 to 7.5 min a deploy, and a completed one gives three runs each of the two boundary rungs while its walk keeps the same shape
- [ ] perf: measured only, no code changed. Done: the queue's capacity against the view's join at 128, 160 and 192 m on the reference machine. Not done: why the deeper queue slows 192 m, and the join's own cost at 160 m (backlog above). Gap left: the 160 m join (5.2 to 6.4 s against 5 s), which no capacity tried shortened, so it stays the view's limit on the reference machine; its bottleneck is not established

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 three rounds of trial-view on 16,384, 32,768 and 65,536 on the reference machine: no voids, 2 trials failed at 32 m on the unsynced gate; no improvement in the 160 m join observed with a larger queue; the owner's options written; the variant worktrees and scratch branches removed
- 2026-12-09 pi checked the recommendation and kept it. Three facts corrected: one gate miss was 12.5 us, not under 1 us; at most 877 tasks out at 32 m; the runs took 19:19 to 20:07. The wording qualified: no improvement observed; refusals are retried submissions; the high-water is as observed; no clear change at 128 m; the rounds were interleaved in a fixed order; 32,768 already removes every refusal; the static view's join on the reference machine only
