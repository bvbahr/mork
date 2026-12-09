---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - 'On a quiet reference machine at the powersave governor, measured runs of mesh_job::bench from main and from main with the block table as it was before slice/content''s merge (71682af: 2 bytes a block, opaque a bool, nothing before the blocks) give its p50s and job counts side by side, with their stamps'
  - The difference is explained (job mix, the light table's stride, MorkBlock's size or other) by an A/B that isolates it, or shown to be within run-to-run spread
  - A real regression is fixed with CI green, or accepted by a decision that says why; the perf line says which
---

# task/mesh-p50

## Purpose
Settle whether slice/content made a worker's mesh job slower: its loaded rob1 runs read mesh-job p50 about 10 % above main's.

## Scope
In: a fixed-workload bench of the mesh job alone; A/Bs of it on the reference machine between main and variants of main that undo or exaggerate slice/content's change to the block table; a fix or a decision if a real cost remains.
Out: making the mesh job faster than it was before slice/content; frame runs of the commit before slice/content (it cannot be deployed to the reference machine, and its mesh-job timing is on another clock than main's).

## Context & constraints
Measured runs hold `flock -x` on the host's measurement lock, wait for a quiet host and a powersave governor, and are void above 7 % other load (D-4DCUEZRCVRYPM5K4's rule). Code is validated on GitHub Actions only.

### Origin
Promoted from backlog: B-LWMKKTRSYI2UETCN Mesh-job p50 about 10 % up after slice/content on a loaded rob1

### Why
Performance work. slice/content's rob1 runs under heavy foreign load showed mesh-job p50 median 736 us on the branch against about 656 on main. A Fable review refuted the false-sharing hypothesis by the layout and found the only hot-path change in LightVolume::lay and flood_blocks (table lookups at stride 3 instead of 2, bounds 64 instead of 9), worth 1-2 % at most; generation p50 78 to 83 us is plausibly real (shape numbers now run-time divisors).

### Notes
Settle it on a quiet reference machine at one governor: compare the runs' meshed counts (empty chunks leave early through has_faces, so the p50's job mix can differ), and A/B with MorkBlock padded to 4 bytes.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Done: the bench on the thread's CPU and the three-side A/B on the reference machine (Evidence). Next: the lead's review of the result, then finalize. The frame series is dropped (Log).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Instrument: mesh-job p50 is the `timing mesh-job [wall]` line of the `frame` run (`mise run deploy <unit> frame`, scripts/frames.sh), every mesh job a worker runs, the empty ones that leave through `Mesher::has_faces` included; its `counted` is the meshed count. On the wall clock at both commits measured here; main times it on the worker thread's CPU since 7ef36f49 (pump-cpu), so these p50s include waits for a CPU that today's figure leaves out. Before = 71682af (cf945b0's first parent), after = 758f269 (main), each built in a detached worktree of its own under /home/agent1/scratch/mork/U-YRRAF6LJFHLD6BRD/ (prep.sh); a measured run is run.sh <side> <label> under `flock -x` (waits for 30 s at most 7 % others and a powersave governor, void above 7 % over the run), series.sh interleaves them.
- The job mix is not fixed: slice/content's runs held a 6-chunk view (2240 chunks, about 5030 mesh jobs, both sides alike); today's content holds 16 each way and 6 up and down (15925 chunks), and two runs of the same before build counted 43845 and 39493 mesh jobs, since remeshes follow the order chunks arrive in, which load moves.
- Load moves the p50 more than the question's gap: the same before build read p50 520 us at 13.1 % others and 608 us at 26.0 % others (both void). slice/content's own main runs spread 592-824 us under its load; its branch 688-768.
- Measured runs that count: none yet. s1-before-1 void (13.1 %), s1-before-1-try2 void (26.0 %), s1-before-1-try3 stopped while waiting for a quiet host. Logs: /home/agent1/scratch/mork/U-YRRAF6LJFHLD6BRD/runs/.
- A throwaway form of the bench ran once on rob1 on 71682af and on main (R=1: 54 jobs, 47 with faces, 16204 quads on each side): the two commits generate the same world.
- The bench is now the world scenario `mesh_job::bench` (server/tests/world.rs), shipped in the bundle's world-test and run through `mise run deploy <unit> world --ignored --exact mesh_job::bench` (scripts/world.sh): the one run that ships an optimised test binary, which waits for a quiet target and voids by the rule, so no run was added to bundle-run.sh. It mirrors `workers::mesh_chunk`: chunks laid from slots at the palette's width; 1014 neighbourhoods (13 x 13 columns, 3 chunks below the surface's to 2 above, seed 5, the base set), one untimed pass faulting the scratch in, then 4 timed on the thread's CPU (`thread_cpu`, since a843ad68; b29b67a9 timed it on the wall clock). A local sanity run (rob1, loaded, not a measurement): 888 with faces, 314774 quads, 8.8 s.
- Criterion 1 as first worded could not be met: 71682af (and 758f269) carry a deploy.sh that takes no lock on the target and a stamp without the power line; only a deploy from 1d6fee58 (task/deploy-lock) on (D-ZPKOLVF6FK4D3ZIK, D-I3IQ65MTM54VNXKW) may run there, and it builds the checkout it is in, so the commit before slice/content cannot be timed on the reference machine without porting its code onto today's scripts. Its rob1 numbers stay as above, all void.
- First A/B, on the wall clock, at b29b67a9: 5 interleaved rounds on the reference machine (i5-8250U, 8 threads) through `mise run deploy U-YRRAF6LJFHLD6BRD world --ignored --exact mesh_job::bench`, every run exit 0 and counted (none void): main's mesh job (the branch tip b29b67a9, whose hot path is main's; MorkBlock 3 bytes, the table read at stride 3) against padded, the same with MorkBlock padded to 4 bytes (bundle b29b67a96c-4f70c519, uncommitted, in /home/agent1/scratch/mork/U-YRRAF6LJFHLD6BRD/wt-padded). Both sides 1014 jobs a pass, 888 with faces, 314774 quads.
  - main all p50 963 / 964 / 963 / 963 / 964 us, p99 1283-1292, mean 887-888; with faces p50 987-988; empty p50 373.
  - padded all p50 980 / 982 / 982 / 982 / 982 us, p99 1287-1291, mean 900-901; with faces p50 1005-1007; empty p50 397.
  - Conditions on every stamp: governor powersave, power profile balanced, on AC, others 0.0-0.1 % during the run, the target's lock held exclusively. Logs: /home/agent1/scratch/mork/U-YRRAF6LJFHLD6BRD/bench-ref/r-<side>-<round>/ (log deploy-series-r.log); a trial round t-* read the same.
- Criterion 1 and 2, the A/B on the thread's CPU, at a843ad68: 5 interleaved rounds of three sides on the reference machine, the same deploy, every run exit 0 and counted (none void): main (a843ad68, bundle a843ad6803), before-table (main with the block table as at 71682af: `MorkBlock { opaque: bool, emission: u8 }`, 2 bytes, `solid` in an array of its own after the blocks, `kinds` after both; bundle a843ad6803-8c484c8b, uncommitted, in /home/agent1/scratch/mork/U-YRRAF6LJFHLD6BRD/wt-before-table, whose header.sh lets that one bool through) and padded (bundle a843ad6803-99e2e7f6). Every side 1014 jobs a pass, 888 with faces, 314774 quads.
  - main all p50 905 / 900 / 901 / 901 / 905 us, p99 1206-1217, mean 826-828; with faces p50 924-928; empty p50 332.
  - before-table all p50 973 / 973 / 973 / 972 / 973 us, p99 1278-1303, mean 897-898; with faces p50 995-996; empty p50 397.
  - padded all p50 999 / 999 / 998 / 999 / 999 us, p99 1313-1322, mean 932-933; with faces p50 1022-1023; empty p50 439.
  - Conditions on every stamp: governor powersave, power profile balanced, on AC, others 0.0-0.1 % during the run, the target's lock held exclusively. Logs: /home/agent1/scratch/mork/U-YRRAF6LJFHLD6BRD/bench-ref/d-<side>-<round>/ (series deploy-series.sh, log deploy-series-d.log). A first try, c-*, stopped when before-table's build refused its bool in the header; its main run read the same as d-main.
  - Reading: run-to-run spread is at most 5 us (0.6 %) on each side. With the table as it was before slice/content the job is 7.8 % slower (20 % on the empty jobs, 397 against 332 us, which are almost all lay); padding to 4 bytes is 10.8 % slower here (32 % on the empty jobs), and was 1.9 % slower (6 %) at b29b67a9, though light.rs, mesh.rs, block.rs and chunk.rs did not change between the two: the lay loop's cost moves with its codegen by several per cent, so only sides built together compare. Within each series main is the fastest, so slice/content's change to the block table made the mesh job faster, not slower, and does not explain a 10 % gap. Load on a wall clock does: slice/content's runs counted the same jobs on both sides (about 5030), its main runs alone spread 592-824 us and the branch's 688-768 lie inside that, and one build here read p50 520 and 608 us at 13 % and 26 % others. The gap is within the run-to-run spread of the loaded host (criterion 2's second branch).
- Criterion 3: no regression of the mesh job's code: main's table is 7.8 % faster than the one before slice/content, so there is nothing to fix or accept; the variants stay throwaways. CI 48255977692 green on b29b67a9.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: A frame run's mesh jobs are not a fixed set, so a question about the mesh job's code is asked of mesh_job::bench
  - read_if: you compare mesh-job timings between two builds; you suspect a change made meshing or lighting a chunk slower
  - refs: server/tests/world.rs#mesh_job, scripts/world.sh
  - Observation: One build, run twice as a frame run at a 16-chunk view, counted 43845 and 39493 mesh jobs: remeshes follow the order chunks arrive in, which load moves. The world scenario mesh_job::bench meshes the same 1014 neighbourhoods on every run, generation outside the clock, and repeated within 0.1 % over 5 runs a side on the reference machine (p50 963-964 us).
  - Why it matters: A frame run's mesh-job p50 compares only beside its counted, and not across builds as a cost of the code. An A/B of the mesh job's code is two builds of the bench, interleaved, through `mise run deploy <unit> world --ignored --exact mesh_job::bench`; a difference of 1 % is visible there. The p50s that raised the question were wall-clock ones on a loaded host (L-KJ3JEKDUXOPNVGSC, L-2F3F3OPZ7SQ2PKS6).
- [x] learning: A commit from before deploy took the reference machine's lock cannot be measured there, so a before/after A/B is made of variants of the current code
  - read_if: you want to measure an old commit on the reference machine; you plan a before/after measurement across a merge
  - refs: scripts/deploy.sh, scripts/bundle-run.sh
  - Observation: Deploy builds and ships the checkout it runs in. A checkout of a commit before 1d6fee58 (task/deploy-lock, 2026-12-09) carries a deploy that takes no measurement lock on the target and a stamp without the power part, so its run there would be neither exclusive nor judged (D-I3IQ65MTM54VNXKW).
  - Why it matters: The before side of an A/B there is the current code with the one change undone, built as an uncommitted variant in a worktree of its own (the bundle's provenance names the change's hash). It also isolates the change, which two commits a slice apart do not.
- [x] perf: done: the mesh job's fixed-workload bench on the thread's CPU, shipped in the world scenarios; on the reference machine, the block table as it was before slice/content against main (7.8 % slower than main), and padded to 4 bytes (10.8 % slower; 1.9 % at b29b67a9 on the wall clock): the table's layout does not explain the 10 % seen on a loaded rob1, which was within that host's spread on a wall clock; not done: frame runs of the commit before slice/content, which cannot run on the reference machine and would not compare (job counts move, and the two commits time the job on different clocks); gaps: none

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-09 measured series stopped at the lead's request for outside load: another project's sessions held rob1 at load about 18, and run.sh had held `flock -x` over 40 minutes waiting for a quiet host, queueing others' builds; the lock is not taken again until the lead says rob1 is quiet
- 2026-12-09 bench A/B on the reference machine: 5 rounds each side, all counted; criterion 1 held for the owner
- 2026-12-09 criterion 1 amended by the lead: the before side is main with the block table of 71682af, on mesh_job::bench, since 71682af cannot be deployed to the reference machine and a frame run's job set is not fixed (Evidence); Scope follows
- 2026-12-09 the frame series dropped by the lead, with no backlog item: its before side cannot run on the reference machine, its figure is not a fixed workload, and main's mesh-job p50 there is B-34HS2RYG4D2XUCKU's to read when the budgets are re-judged
- 2026-12-09 the Fable review's fixes: the bench on the thread's CPU, one percentile in the tests' support; the three-side A/B on the reference machine, main fastest
- 2026-12-09 phase execute → finalize
