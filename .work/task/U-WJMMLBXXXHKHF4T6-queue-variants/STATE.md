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
Measured; waiting on the owner's call (For the owner). The recommendation needs its pi review before it goes on an owner's sheet. The variant worktrees and scratch branches are removed.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Builds: 16,384 at d8b49240 (this branch); 32,768 at 6be8fdb5 and 65,536 at 8fe7edd4. Each scratch branch, `task/queue-variants-<cap>`, was one commit off d8b49240 that changed `workers::MAX_QUEUED_TASKS` and its asserted mirror `MORK_MAX_QUEUED_TASKS` (capi/src/state.rs), and nothing else. Neither was pushed or merged, and both are deleted.
- Runs: `mise run deploy U-WJMMLBXXXHKHF4T6 trial-view` from each build's worktree, bare, in three rounds of 16,384, 32,768 and 65,536 in that order (19:19 to 20:46, 2026-12-09), on the reference machine (powersave, on AC, X :0 with the compositor off). The trial driver cannot run chosen rungs, so the view trial ran whole. Its walk was the same on every build (32, 64, 128, 192, 160, then Confirm on 128 and 160), so each whole trial gives three runs of 128 m and three of 160 m.
- Voids: none in any rung run. Failures: 2 of the 9 trials (32,768 round 3 and 65,536 round 2) ended `failed` at their first rung, 32 m, before any rung that matters here. Each tripped frames.sh's unsynced gate: "frames came every 719 us at their median, slower than 15 tenths of the 479 us of work in them" (and 743 against 487). The limit is 718.5 us, so 719 missed it by under 1 us, at 1,377 fps. With at most 813 tasks out at 32 m, the queue plays no part. So 32,768 and 65,536 have two counted trials each, and 16,384 has three.
- Logs: the copies kept are under /home/agent1/scratch/mork/U-WJMMLBXXXHKHF4T6/<cap>-r<round>/ (deploy's own folder is replaced on each run), with the text logs shelved at dert http://192.168.9.73:8765/_/s/rgyytear6b. One line per rung run is at http://192.168.9.73:8765/_/s/hcynyon7km.

| capacity | process block bytes | queue bytes (2 x 4 B x cap) | rung | runs | join s, min..max (mean) | refused a run | most out | others % |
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

The process block grows by exactly the queue words: 131,072 bytes from 16,384 to 32,768 and 393,216 bytes to 65,536. It is allocated before the freeze (`memory process frozen`, D-PSG42SGCEEZ762OS).

**Finding.** As far as these runs show, the queue explains none of the 160 m join; the machine explains all of it. 160 m needs about 17,200 to 17,800 tasks out at its peak. Once the capacity holds that, every refusal is gone (0 in all 12 runs at 32,768 and 65,536), yet the join does not get shorter. Its mean rises from 5.64 s (5.21..5.89, n=9) to 5.96 s (5.63..6.29, n=6) and 5.95 s (5.51..6.37, n=6), about +0.3 s. That is about the width of each variant's own spread (0.7 to 0.9 s), so the runs do not prove a slowdown at 160 m. They do rule out a gain: no 160 m run at any capacity joined within the 5 s budget, and the fastest of all 21 was 5.21 s, at 16,384. At 192 m the bound clearly helps: 6.24 s (5.89..6.81) at 16,384 against 8.06 s and 7.87 s with nothing refused. 128 m is unchanged (means 3.92 to 4.07 s, ranges overlapping, never more than 11,506 out), as a control should be. The view's limit on the reference machine stays at 128 m whatever the capacity, bound by how fast the machine generates, lights and meshes the chunks. Why a deeper queue slows the join at 192 m was not measured. One untested candidate: refusals keep the replica's own order of the listed tasks, while a deep queue serves everything first in, first out.

## For the owner
Whether to raise `workers::MAX_QUEUED_TASKS` (B-F5YAB3CRTBGGMUYX's question; the limits slice's open call).
1. **Keep 16,384 (recommended).** Memory: 131,072 bytes of queue words (process block 643,072 bytes), no change. Join: 160 m in 5.21..5.89 s (mean 5.64), 192 m in 5.89..6.81 s (mean 6.24). Refusals at 160 m (1,228 to 2,225 a run) are back-pressure that costs nothing measurable and appears to help at 192 m.
2. **Raise to 32,768.** Memory: +131,072 bytes (process block 774,144). Join: 160 m in 5.63..6.29 s (mean 5.96, about +0.3 s, within the spread), 192 m in 7.54..8.58 s (mean 8.06, +1.8 s). No refusals up to 192 m.
3. **Raise to 65,536.** Memory: +393,216 bytes (process block 1,036,288). Join: 160 m in 5.51..6.37 s (mean 5.95, about +0.3 s), 192 m in 7.72..8.03 s (mean 7.87, +1.6 s). No refusals.

Neither raise brings 160 m within the 5 s join on the reference machine. A shorter join at 160 m has to come from the work per chunk or the order of the work, not from the queue's capacity.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: the workers' queue refusals at the view trial's 160 m rung on the reference machine are back-pressure, not the join's limit. With 32,768 or 65,536 tasks of capacity nothing is refused, but the 160 m join is no shorter (mean 5.96 and 5.95 s against 5.64 s) and the 192 m join is 1.6 to 1.8 s longer. A full queue at a rung that breaks the join does not by itself show that the queue binds (answers what L-VCVFIH5LDN32DY64 left unmeasured: what share of the 160 m join the refusals cost)
- [ ] backlog (perf): why a deeper workers' queue lengthens the view's join at 192 m (6.24 s at 16,384 against 7.87 to 8.06 s with nothing refused): the order a first-in, first-out queue serves a join's tasks in, compared with the replica's order for listed, refused tasks; then whether serving nearest first shortens the 160 m join on the reference machine (the 5 s budget, D-CBCY4M2MH23FPM7A)
- [ ] backlog: frames.sh's unsynced gate (frame interval at most 15 tenths of the work in it) fails the view trial's 32 m floor rung on the reference machine at a margin under 1 us (719 against 718.5 us, at 1,377 fps), 2 trials in 9 here; it ends the whole trial `failed` before any rung that matters. Judge the gate with a floor in microseconds, or treat it as void (run again) rather than failed
- [ ] learning: the trial driver cannot run chosen rungs, but one rung run alone is `mise run deploy <unit> frame-unsynced trial-view-<m>`, the same run the driver makes for that rung. A whole view trial is about 7.5 min a deploy and gives three runs each of the two boundary rungs while its walk keeps the same shape
- [ ] perf: measured only, no code changed. Done: the queue's capacity against the view's join at 128, 160 and 192 m on the reference machine. Not done: why the deeper queue slows 192 m, and the join's own cost at 160 m (backlog above). Gap left: the 160 m join (5.2 to 6.4 s against 5 s), the machine's, which stays the view's limit there

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 three rounds of trial-view on 16,384, 32,768 and 65,536 on the reference machine: no voids, 2 trials failed at 32 m on the unsynced gate; the queue explains none of the 160 m join; the owner's options written; the variant worktrees and scratch branches removed
