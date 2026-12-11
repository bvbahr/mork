---
phase: execute
awaiting: owner
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The terrain step's timing is split so a run names which part of a frame's terrain step spiked (pages copied, the pump's completions, or other)
  - That part is bounded per frame, with the bound's reason in the code
  - Three judged runs on the reference machine keep terrain's system.max under 3 ms, and terrain's GPU and the frame's p99 are no worse than the merge base's
  - mise run check and mise run test pass
---

# task/terrain-spike

## Purpose
One frame's terrain step took 3,368 us in a frame-unsynced visit, over the 3 ms system.max; the owner keeps 3 ms and treats the spike as a cost to fix (sheet scenario-breaches, system-max: fix-spike).

## Scope
In: the client's terrain step (`upload_world`: the pages copied, the carried lights, the cull), its timings, and a per-frame bound on the part that spiked, as content where it is the core's pump (D-H5IHV2IDAGC7ZF3S).
Out: the 3 ms budget itself (the owner's, kept); terrain's GPU cost (D-ZNEPML7YU2PGJMU4).

## Context & constraints
The terrain step is one system under `system.max` (D-CBCY4M2MH23FPM7A); its parts were timed together. Judged on the reference machine by `mise run deploy U-TXGDYQSKBDJBYEKG frame-unsynced`, the whole-visit run the spike was seen in (the `scenarios` run's frame-unsynced part is the same script).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Awaiting the owner: how to meet 3 ms with the cull as the cost (sheet drive-calls/2026-12-11-terrain-cull, question cull). The spike is the cull, not the pages copied or the pump (Evidence), and the cull has no per-frame bound short of drawing less. A bound on it is a visible change or the view distance's pages, the owner's; a cheaper cull (testing chunks or blocks of chunks, not pages) is a design change to the terrain renderer, for the lead to scope. Criteria 2 and 3 wait on that call.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1 (6ca28595): the terrain step is timed whole (`terrain-upload`, the system `system.max` holds) and in parts, `terrain-pages` (the pages copied) and `terrain-cull` (the runs seen listed and handed to the GPU); the carried lights are the rest. Two `mise run deploy U-TXGDYQSKBDJBYEKG frame-unsynced` at 6ca28595 on the reference machine (clean, powersave, compositor off, others 0.9 and 1.0 % of the CPU) name the cull: run 2's step went over, 3,133 µs, its cull 3,075 µs, its pages at most 119 µs.

  | run | commit | terrain-upload p99 / max µs | terrain-cull p99 / max | terrain-pages p99 / max | frame p99 | gpu-terrain p99 | gpu p99 |
  |---|---|---|---|---|---|---|---|
  | base 1 | 69632269 | 1,888..1,903 / 2,088 | (not apart) | (not apart) | 2,688..2,719 | 4,096..4,159 | 6,016..6,079 |
  | base 2 | 69632269 | 1,856..1,871 / 2,614 | | | 2,688..2,719 | 4,096..4,159 | 6,016..6,079 |
  | base 3 | 69632269 | 1,760..1,775 / 2,171 | | | 2,592..2,623 | 4,096..4,159 | 6,016..6,079 |
  | split 1 | 6ca28595 | 2,048..2,079 / 2,185 | 2,016..2,031 / 2,138 | 52 / 158 | 2,976..3,007 | 4,096..4,159 | 6,016..6,079 |
  | split 2 | 6ca28595 | 2,048..2,079 / 3,133 | 2,016..2,031 / 3,075 | 44 / 119 | 2,944..2,975 | 4,096..4,159 | 6,016..6,079 |

  The base runs are valid as the split runs are: the lock held, powersave, compositor off, others 0.8, 1.0 and 0.8 % of the CPU; base 2 and 3 first failed writing their bundle to a full /scratch (Harvest) and were run again.

  The frame p99 and terrain-upload p99 of these batches do not overlap (base taken first), so one base and one split run were taken in turn, twice. They overlap: the shift was the machine between the batches, not the split, which costs no frame time these runs can show (its four thread-CPU clock reads and two records a frame are a few µs).

  | run, in order | commit | frame p99 | terrain-upload p99 / max | terrain-cull p99 | gpu-terrain p99 | others |
  |---|---|---|---|---|---|---|
  | base 4 | 69632269 | 2,976..3,007 | 1,952..1,967 / 2,438 | (not apart) | 4,096..4,159 | 1.0 % |
  | split 3 | 6ca28595 | 3,008..3,039 | 2,048..2,079 / 2,206 | 2,000..2,015 | 4,096..4,159 | 1.1 % |
  | base 5 | 69632269 | 2,944..2,975 | 2,000..2,015 / 2,728 | | 4,096..4,159 | 1.0 % |
  | split 4 | 6ca28595 | 2,784..2,815 | 1,888..1,903 / 2,102 | 1,840..1,855 | 4,096..4,158 | 1.2 % |

  Consoles in /scratch/agent1/mork/U-TXGDYQSKBDJBYEKG (base-1..3.log, split-1..2.log, inter-base-1..2.log, inter-split-1..2.log; the split runs' bundle is named d47eab9a, whose code is 6ca28595's).
- What the cull spends, from three probe runs on the reference machine (uncommitted instruments on 6ca28595, removed): listing the runs (`list_seen`) is nearly all of it, mean 480 of 515 µs and at most 2,608 of 2,633, handing them to the GPU about 35 µs. The live pages it walks every frame grow to 22,115 at the visit's wide end (p50 11,520..11,647, mean 12,109 per frame), in 12,256 chunks, of which at most 6,411 pages are seen (p50 4,000). Its cost grows faster than the live pages: `list_seen` p50 344 µs over the median frame's 11,500 pages is about 30 µs a thousand, its p99 1,920 µs at the wide end's 22,000 about 90 (its mean 480 over 12,109, about 40). Both counts are per frame over the same script, so the weighting is the same; the walk is dearer per page as the live set grows, by more than the seen pages grow (1.6 times), for a cause not measured. What pushes the step past 3 ms is the wide end's pages walked every frame, with a frame's noise on top of a 2 ms p99.
- What would not help, measured on the build host (a benchmark of `list_seen`'s shape at 22,000 pages, unjudged): the box test inlined or without branches, the pages walked in page order, the seen pages carried with their facings: none moves the cost, hot or with caches flushed. Testing each chunk once saves at most the 45 % of box tests that repeat a chunk, the box test being about 40 % of the walk.
- Criterion 4 for 6ca28595, gpc21 (not judged, no lock): `env -u MORK_OUT mise run check` passes (35 s of 60); `mise run test` passes, the suite 88 s of 151, rust tests 33 s, 813 passed and 7 skipped.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: the terrain step's CPU is its cull, not its pages: `list_seen` walks every live page every frame, and its cost grows faster than the pages: on the reference machine about 30 µs a thousand at the median frame's 11,500 pages, about 90 at the 128 m view distance's wide views' 22,115, about 2 ms at p99; the pages copied stay under 160 µs, as the pump's completions bound them. Refs: client/src/terrain.c#list_seen, capi/src/timings.rs.
- [ ] backlog (perf), into B-CTMK6BEQ2XTF4SEV (cull by chunk, already filed; review 37 noted this unit's figures on it): a cheaper terrain cull, so the terrain step keeps under 3 ms with room: the cull's work is every live page each frame, which nothing bounds below the view distance's pages. Candidates: test chunks, or blocks of chunks, rather than pages, which needs the live pages grouped by chunk (the core's live list mostly is, 13,600 changes of chunk along 22,115 pages in 12,256 chunks). Evidence in this unit's STATE.
- [ ] backlog: rename the `terrain-upload` timing (`terrain-step`, say): it times the whole step, nearly all of it the cull, while `terrain-pages` times the C `terrain_upload`. The budget names it, so the rename moves `trials.json` and the baselines with it.
- [ ] perf: done: the terrain step timed in parts, which names its cull as the spike; five merge-base runs and four split runs on the reference machine, the last four taken in turn: the split costs no frame time they show, the batches' 11 % frame p99 gap (2,592..2,719 against 2,944..3,071) being the machine between them. Not done: a bound or a cheaper cull (Next). Gap: `system.max` on terrain-upload at 2,088 to 3,133 µs against 3 ms.
- [ ] process: /scratch on the build host filled (243 MB free) and a deploy failed writing its bundle; `mise run prune-builds --remove` freed 70 GB of builds whose checkouts were gone. The prune runs only at integrate, so a run of dead worktrees fills the disk between merges.

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 three merge-base runs on the reference machine (Evidence); the terrain step's pages and cull timed apart (`terrain-pages`, `terrain-cull`) inside the whole `terrain-upload`
- 2026-12-11 two split runs and three probes on the reference machine: the spike is the cull (Evidence); held on the lead's call, as a per-frame bound on the cull is the owner's and a cheaper cull a design change
- 2026-12-11 review fixes: two base and two split runs taken in turn put the batches' frame p99 gap on the machine, not the split; the cull's cost per page restated as growing with the pages; the TerrainPages doc and frames.sh's comment made exact
- 2026-12-11 the split merged to main; gated on the owner's sheet terrain-cull
