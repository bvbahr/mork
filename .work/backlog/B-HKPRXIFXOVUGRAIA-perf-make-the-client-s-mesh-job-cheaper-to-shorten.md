---
created: 2026-12-12
---

# B-HKPRXIFXOVUGRAIA perf: make the client's mesh job cheaper, to shorten the meshing tail after the join

## Why
After every chunk is held, the player still waits for the rest of the view distance to be meshed.

## Notes
- The owner, 2026-12-12 (drive-calls/2026-12-12-join-mesh: backlog): the join ends at every chunk held (about 3.1 s against 5 s), so no budget fails; the tail to every chunk meshed (about 2 s more on the reference machine) is the rest of the view distance filling in on these runs. Over the whole join mesh jobs took 83 % of the client's two workers' CPU (server/tests/support/world.rs). Ideas from task/join-split: split the mesh job's parts, extend mesh_job::bench to the coarse levels, judge in scenario-world; a 13 % saving was a target, never measured.
- task/join-split: mesh_job::bench covers only the finest level, but roughly 12,000 of the 14,157 jobs in the viewer opening were coarse. Include coarse levels before extrapolating bench savings to the opening. Worker CPU includes the tail; it does not establish a saving at held.
