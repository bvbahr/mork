# Plan

## Steps
- [ ] Task 1, the tracer (task/sector-cull), merged: the sector cull end to end, its tests green
- [ ] Task 2 (task/cull-judged): the three judged runs and the shots, against the tracer's merge commit's first parent
- [ ] Finalize: the criteria against the evidence, the harvest, the perf line

## Children
Each is a task under this slice, opened when it starts. Task 2 depends on task 1.

1. **task/sector-cull** (the tracer). This is the whole mechanism, narrow enough to run end to end in one change. It plays as before, with a cheaper cull.
   - *Core.* `core/src/pages.rs`:
     - `PageList` keeps each live page in its sector's chain, with `SECTOR_CHUNKS` beside `RUN_QUADS` in `core/src/session.rs`, carrying the reason.
     - It holds a link to the next and the previous page, and a dense array of the occupied sectors with each one's first page and count, in a `PosTable` from the sector's key to its place.
     - All of it is laid in the arena from `mesh_pages` and `resident_chunks`.
     - `show` and `hide` take the mesh's chunk from the replica's entry, and the flat live list and `live_at` go.
     - A module test runs a seeded show-and-hide churn and checks the contract after every step (DESIGN, How it is proved, part 2).
     - The tables' footprint test still passes with the larger tables.
   - *C API.* `capi/src/state.rs#MorkTerrain` drops `live` and gains `sectors`, `sector_count` and `next_live`, with `MorkTerrainSector` and `MORK_SECTOR_CHUNKS` in the generated header. Its doc states the contract. The server tests' support reads the live list too (`server/tests/support/mod.rs`, `sky_light`). It walks the sectors' chains instead, and asserts the contract on the real view as it walks (DESIGN, How it is proved, part 3).
   - *Client.*
     - The pure listing moves into `client/src/terrain_cull.c` and `.h`, which have no sokol: the sectors' test, then each chunk's test once for its pages, the ring count and the runs.
     - `terrain.c` keeps the GPU's part and copies `next_live` and the sectors in `terrain_upload`.
     - `terrain_init` sizes them from the session spec it is given.
     - The sector's box is computed with its high corner from its last chunk, so that it contains its pages' boxes in floating point (DESIGN, Why the equality is exact).
     - `terrain_upload` checks the counts, and the cull's walk is bounded (DESIGN, What the client checks).
     - The reason for the sectors goes at the cull.
     - The cull reports the pages it examined, for the test.
   - *Docs that name the live list follow the change:*
     - `terrain.h`'s header comment, the renderer's fields and `terrain_upload`'s comment;
     - `capi/src/timings.rs`'s `TerrainPages` ("the live list copied for the cull");
     - `capi/src/ffi.rs`'s `mork_core_terrain_taken`;
     - `core/src/pages.rs`'s module doc and `PagesView`.
   - *Reported to the lead, not edited on the branch* (AGENTS.md, Where unit records are edited):
     - the records whose refs name `client/src/terrain.c#list_seen`, which moves: L-HG74MGKXZUORH7OS, L-YI4MHUBTJH6IPEKV, L-ABW7MWOMT4JOWVFK, L-GD2FKL5WRNUN7H5R, D-ZNEPML7YU2PGJMU4 and D-U7L7SO3U36QOEKYE;
     - B-NN2IDHGQDW4H4W6O, whose first note (the ring ordering split out and a unit test that rings never decrease) this task does. Its second note, the actors-first pass and the strict depth test, stays.
   - *Test.*
     - `client/src/terrain_cull_test.c` in unit-test (`unit_test.h`, `scripts/build.sh`) compares the sector cull with the page-by-page cull, kept there as the oracle, over a scripted view (DESIGN, part 1).
     - It asserts that pages added behind the camera add none to the pages examined.
     - unit-test links `camera` and the core library, as ui-test does, or `Frustum` and its two functions move out of `camera.c` into a file that needs no core. The task picks the cleaner of the two and says why.
   - *Unjudged look.* `frame-unsynced` on the build host, to see that the visit runs and `terrain-cull` falls. No judgement.
   - *Perf line.* Its own `perf:` Harvest line (AGENTS.md, Performance is accounted for): what it did, what it left to task 2, and the gap until task 2's runs.
   - *Carries.*
     - Criterion 1, the grouping, the bound and its test.
     - Criterion 3's three tests.
     - Criterion 4.
   - *Done when.*
     - `mise run check` and `mise run test` pass.
     - The unit test and the core's test are green.
     - Review is addressed and the task is merged.
     - After the merge it goes on the demo server, as every tracer does (AGENTS.md, Drive). What the owner should find there is no change.
2. **task/cull-judged**.
   - *Runs.* Three `mise run deploy U-CK4FWCSFXCHETKT3 frame-unsynced` runs on the reference machine at task 1's merge commit, interleaved with three at its first parent from a detached worktree (DESIGN, How the three judged runs are taken). A void run is taken again. Each run's logs are copied out before the next.
   - *Shots.* The window scenarios' shots at both commits, side by side through dert, and the runs drawn at each viewpoint.
   - *Perf line.* The Evidence table and the slice's `perf:` Harvest line.
   - *Carries.*
     - Criterion 2.
     - Criterion 3's shots.
   - *If a run misses a mark.* The task stops and reports with the figures. The next levers are in DESIGN's Risk: each sector's pages as a contiguous range, then each sector's chunk positions beside its chain. They are planned then, not now.

## Verification
- Same pages:
  - `terrain_cull_test.c` checks the scripted view against the oracle.
  - `pages.rs` checks the grouping's contract.
  - The server tests' support checks the contract on the C API's real view.
  - The shots are compared side by side, and the runs drawn at each viewpoint as numbers.
- Bound: the unit test's off-screen pages add nothing to the pages the cull examines.
- Budget: three judged runs, interleaved with the base.
- Suite: `mise run check`, `mise run test`, and CI's linux and windows jobs on the branch.
