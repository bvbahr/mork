---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - On a quiet reference machine at the powersave governor, measured runs of mesh_job::bench from main and from main with the block table as it was before slice/content's merge (71682af: 2 bytes a block, opaque a bool, nothing before the blocks) give its p50s and job counts side by side, with their stamps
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
Time the bench on the thread's CPU, then 5 interleaved rounds of main against the before-table variant on the reference machine; write the Reading, the perf line and the two learnings from the result; finalize. The frame series is dropped (Log).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Instrument: mesh-job p50 is the `timing mesh-job [wall]` line of the `frame` run (`mise run deploy <unit> frame`, scripts/frames.sh), every mesh job a worker runs, the empty ones that leave through `Mesher::has_faces` included; its `counted` is the meshed count. On the wall clock at both commits measured here; main times it on the worker thread's CPU since 7ef36f49 (pump-cpu), so these p50s include waits for a CPU that today's figure leaves out. Before = 71682af (cf945b0's first parent), after = 758f269 (main), each built in a detached worktree of its own under /home/agent1/scratch/mork/U-YRRAF6LJFHLD6BRD/ (prep.sh); a measured run is run.sh <side> <label> under `flock -x` (waits for 30 s at most 7 % others and a powersave governor, void above 7 % over the run), series.sh interleaves them.
- The job mix is not fixed: slice/content's runs held a 6-chunk view (2240 chunks, about 5030 mesh jobs, both sides alike); today's content holds 16 each way and 6 up and down (15925 chunks), and two runs of the same before build counted 43845 and 39493 mesh jobs, since remeshes follow the order chunks arrive in, which load moves.
- Load moves the p50 more than the question's gap: the same before build read p50 520 us at 13.1 % others and 608 us at 26.0 % others (both void). slice/content's own main runs spread 592-824 us under its load; its branch 688-768.
- Measured runs that count: none yet. s1-before-1 void (13.1 %), s1-before-1-try2 void (26.0 %), s1-before-1-try3 stopped while waiting for a quiet host. Logs: /home/agent1/scratch/mork/U-YRRAF6LJFHLD6BRD/runs/.
- A throwaway form of the bench ran once on rob1 on 71682af and on main (R=1: 54 jobs, 47 with faces, 16204 quads on each side): the two commits generate the same world.
- The bench is now the world scenario `mesh_job::bench` (server/tests/world.rs), shipped in the bundle's world-test and run through `mise run deploy <unit> world --ignored --exact mesh_job::bench` (scripts/world.sh): the one run that ships an optimised test binary, which waits for a quiet target and voids by the rule, so no run was added to bundle-run.sh. It mirrors `workers::mesh_chunk`: chunks laid from slots at the palette's width; 1014 neighbourhoods (13 x 13 columns, 3 chunks below the surface's to 2 above, seed 5, the base set), one warm pass, then 4 timed. A local sanity run (rob1, loaded, not a measurement): 888 with faces, 314774 quads, 8.8 s.
- Criterion 1 as first worded could not be met: 71682af (and 758f269) carry a deploy.sh that takes no lock on the target and a stamp without the power line; only a deploy from 1d6fee58 (task/deploy-lock) on (D-ZPKOLVF6FK4D3ZIK, D-I3IQ65MTM54VNXKW) may run there, and it builds the checkout it is in, so the commit before slice/content cannot be timed on the reference machine without porting its code onto today's scripts. Its rob1 numbers stay as above, all void.
- Criterion 2, the isolating A/B on the reference machine (britkab2, i5-8250U, 8 threads), 5 interleaved rounds through `mise run deploy U-YRRAF6LJFHLD6BRD world --ignored --exact mesh_job::bench`, every run exit 0 and counted (none void): main = b29b67a9 (MorkBlock 3 bytes, the table read at stride 3), padded = the same with MorkBlock padded to 4 bytes (bundle b29b67a96c-4f70c519, uncommitted, in /home/agent1/scratch/mork/U-YRRAF6LJFHLD6BRD/wt-padded). Both sides 1014 jobs a pass, 888 with faces, 314774 quads.
  - main all p50 963 / 964 / 963 / 963 / 964 us, p99 1283-1292, mean 887-888; with faces p50 987-988; empty p50 373.
  - padded all p50 980 / 982 / 982 / 982 / 982 us, p99 1287-1291, mean 900-901; with faces p50 1005-1007; empty p50 397.
  - Conditions on every stamp: governor powersave, power profile balanced, on AC, others 0.0-0.1 % during the run, the target's lock held exclusively. Logs: /home/agent1/scratch/mork/U-YRRAF6LJFHLD6BRD/bench-ref/r-<side>-<round>/ (series deploy-series.sh, log deploy-series-r.log); a trial round t-* read the same.
  - Reading: run-to-run spread is about 1 us (0.1 %) on each side; padding to 4 bytes is 1.9 % slower overall and 6 % on the empty jobs, which are almost all lay. The 3-byte stride is not a cost, so the light table's stride, the one hot-path change the review found, does not explain a 10 % gap; the job mix and load do (the counts and p50s above: 43845 vs 39493 jobs for one build, p50 520 vs 608 us with load alone).
- Criterion 3: no regression of the mesh job's code was found, so there is nothing to fix; the padded variant stays a throwaway. CI 48255977692 green on b29b67a9.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: a frame run's mesh-job count is not fixed by the build and the content: remeshes follow the order chunks arrive in, which load moves (43845 vs 39493 jobs for one build), so a mesh-job p50 compares only beside its counted, and a code-cost question needs a fixed job set
- [ ] learning: a code-cost question about the mesh job is asked of `mesh_job::bench` (server/tests/world.rs) on the reference machine, not of a frame run's mesh-job p50: its fixed 1014 neighbourhoods repeat within 0.1 % from run to run there, where a frame run's job count and p50 move with load
- [ ] learning: a commit older than today's deploy cannot be measured on the reference machine: its own deploy takes no lock there, and today's builds only the checkout it is in, so a before/after A/B there is made of variants of today's code
- [ ] perf: done: the mesh job's fixed-workload bench, shipped in the world scenarios, and an A/B on the reference machine showing MorkBlock's 3-byte stride costs nothing (padding to 4 bytes is 1.9 % slower); not done: the commit before slice/content timed on the reference machine, and the frame series; gaps: none open in the mesh job's code, the frame run's mesh-job p50 stays a figure that load and job mix move (learning above)

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-09 measured series stopped at the lead's request for outside load: another project's sessions held rob1 at load about 18, and run.sh had held `flock -x` over 40 minutes waiting for a quiet host, queueing others' builds; the lock is not taken again until the lead says rob1 is quiet
- 2026-12-09 bench A/B on the reference machine: 5 rounds each side, all counted; criterion 1 held for the owner
- 2026-12-09 criterion 1 amended by the lead: the before side is main with the block table of 71682af, on mesh_job::bench, since 71682af cannot be deployed to the reference machine and a frame run's job set is not fixed (Evidence); Scope follows
- 2026-12-09 the frame series dropped by the lead, with no backlog item: its before side cannot run on the reference machine, its figure is not a fixed workload, and main's mesh-job p50 there is B-34HS2RYG4D2XUCKU's to read when the budgets are re-judged
