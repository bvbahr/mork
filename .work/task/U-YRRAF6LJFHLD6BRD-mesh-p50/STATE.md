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
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-LWMKKTRSYI2UETCN Mesh-job p50 about 10 % up after slice/content on a loaded rob1

### Why
Performance work. slice/content's rob1 runs under heavy foreign load showed mesh-job p50 median 736 us on the branch against about 656 on main. A Fable review refuted the false-sharing hypothesis by the layout and found the only hot-path change in LightVolume::lay and flood_blocks (table lookups at stride 3 instead of 2, bounds 64 instead of 9), worth 1-2 % at most; generation p50 78 to 83 us is plausibly real (shape numbers now run-time divisors).

### Notes
Settle it on a quiet reference machine at one governor: compare the runs' meshed counts (empty chunks leave early through has_faces, so the p50's job mix can differ), and A/B with MorkBlock padded to 4 bytes.


## Next
Waits for task/reference-machine's merge: per the Drive settings the A/B now runs on the reference machine through mise run deploy, not on rob1. Then: the fixed-workload bench (task/mesh-p50 d1dcf05's mesh_p50_bench, in /home/agent1/scratch/mork/U-YRRAF6LJFHLD6BRD/) as 5 interleaved rounds, then the frame series, 3 runs each side.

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
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
