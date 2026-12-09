---
date: 2026-12-09
read_if:
  - you compare mesh-job timings between two builds
  - you suspect a change made meshing or lighting a chunk slower
refs:
  - server/tests/world.rs#mesh_job
  - scripts/world.sh
---

# L-VVX6UCWSC4IZLENN A frame run's mesh jobs are not a fixed set, so a question about the mesh job's code is asked of mesh_job::bench

## Observation
One build, run twice as a frame run at a 16-chunk view, counted 43845 and 39493 mesh jobs: remeshes follow the order chunks arrive in, which load moves. The world scenario mesh_job::bench meshes the same 1014 neighbourhoods on every run, generation outside the clock, and repeated within 0.1 % over 5 runs a side on the reference machine (p50 963-964 us).

## Why it matters
A frame run's mesh-job p50 compares only beside its counted, and not across builds as a cost of the code. An A/B of the mesh job's code is two builds of the bench, interleaved, through `mise run deploy <unit> world --ignored --exact mesh_job::bench`; a difference of 1 % is visible there. The p50s that raised the question were wall-clock ones on a loaded host (L-KJ3JEKDUXOPNVGSC, L-2F3F3OPZ7SQ2PKS6).
