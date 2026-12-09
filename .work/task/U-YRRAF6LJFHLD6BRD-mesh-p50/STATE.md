---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - On a quiet reference machine at the powersave governor, measured runs of main and of the commit before slice/content's merge give mesh-job p50 and meshed counts side by side, with their stamps
  - The difference is explained (job mix, the light table's stride, MorkBlock's size or other) by an A/B that isolates it, or shown to be within run-to-run spread
  - A real regression is fixed with CI green, or accepted by a decision that says why; the perf line says which
---

# task/mesh-p50

## Purpose
Settle whether slice/content made a worker's mesh job slower: its loaded rob1 runs read mesh-job p50 about 10 % above main's.

## Scope
In: measured rob1 runs of the commit before slice/content's merge (71682af, cf945b0's first parent) and of main (758f269), interleaved; a deterministic A/B of the mesh job alone; a fix or a decision if a real cost remains.
Out: making the mesh job faster than it was before slice/content.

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
The bench A/B on the reference machine, 5 interleaved rounds of `mise run deploy U-YRRAF6LJFHLD6BRD world --ignored --exact mesh_job::bench`: main as it is, and main with MorkBlock padded to 4 bytes (a throwaway worktree). The commit before slice/content cannot run there (below).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Instrument: mesh-job p50 is the `timing mesh-job [wall]` line of the `frame` run (`mise run deploy <unit> frame`, scripts/frames.sh), every mesh job a worker runs, the empty ones that leave through `Mesher::has_faces` included; its `counted` is the meshed count. Before = 71682af (cf945b0's first parent), after = 758f269 (main), each built in a detached worktree of its own under /home/agent1/scratch/mork/U-YRRAF6LJFHLD6BRD/ (prep.sh); a measured run is run.sh <side> <label> under `flock -x` (waits for 30 s at most 7 % others and a powersave governor, void above 7 % over the run), series.sh interleaves them.
- The job mix is not fixed: slice/content's runs held a 6-chunk view (2240 chunks, about 5030 mesh jobs, both sides alike); today's content holds 16 each way and 6 up and down (15925 chunks), and two runs of the same before build counted 43845 and 39493 mesh jobs, since remeshes follow the order chunks arrive in, which load moves.
- Load moves the p50 more than the question's gap: the same before build read p50 520 us at 13.1 % others and 608 us at 26.0 % others (both void). slice/content's own main runs spread 592-824 us under its load; its branch 688-768.
- Measured runs that count: none yet. s1-before-1 void (13.1 %), s1-before-1-try2 void (26.0 %), s1-before-1-try3 stopped while waiting for a quiet host. Logs: /home/agent1/scratch/mork/U-YRRAF6LJFHLD6BRD/runs/.
- Deterministic A/B prepared on rob1, never measured there: a throwaway `mesh_p50_bench` test (bench-body.rs, applied by bench-apply.sh to detached worktrees wt-bench-before and wt-bench-after, uncommitted) times begin + lay 27 + has_faces + flood + mesh at level 0 over the same 1014 chunk neighbourhoods around the surface of seed 5 with shipped content, every chunk generated before the clock. Both sides do identical work (sanity run, R=1: 54 jobs, 47 with faces, 16204 quads on each side), so the job mix is out of it. bench-run.sh runs one under its stamp and the same quiet rule.
- The bench is now the world scenario `mesh_job::bench` (server/tests/world.rs), shipped in the bundle's world-test and run through `mise run deploy <unit> world --ignored --exact mesh_job::bench` (scripts/world.sh): the one run that ships an optimised test binary, which waits for a quiet target and voids by the rule, so no run was added to bundle-run.sh. It mirrors `workers::mesh_chunk`: chunks laid from slots at the palette's width; 1014 neighbourhoods (13 x 13 columns, 3 chunks below the surface's to 2 above, seed 5, the base set), one warm pass, then 4 timed. A local sanity run (rob1, loaded, not a measurement): 888 with faces, 314774 quads, 8.8 s.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: a frame run's mesh-job count is not fixed by the build and the content: remeshes follow the order chunks arrive in, which load moves (43845 vs 39493 jobs for one build), so a mesh-job p50 compares only beside its counted, and a code-cost question needs a fixed job set
- [ ] process: a measured run that waits for a quiet host while holding `flock -x` queues every `flock -s` build behind it for up to the hour (scripts/test.sh does the same by design); on a host loaded by another project that wait never ends and blocks everyone. Waiting for quiet before taking the lock, then checking again under it, would let builds through

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-09 measured series stopped at the lead's request for outside load: another project's sessions held rob1 at load about 18, and run.sh had held `flock -x` over 40 minutes waiting for a quiet host, queueing others' builds; the lock is not taken again until the lead says rob1 is quiet
