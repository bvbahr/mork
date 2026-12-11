# Design: slice/terrain-cull

## The problem, in figures

task/terrain-spike's measured case (its last version, `dev-proc dig U-TXGDYQSKBDJBYEKG`; L-HG74MGKXZUORH7OS), on the reference machine, `frame-unsynced`:

- The terrain step (`terrain-upload`) reached 2,088 to 3,133 µs at its max over five merge-base and four split runs; its p99 was 1,760..2,079. The cull (`terrain-cull`) was nearly all of it: p99 1,840..2,031, max 3,075; the pages copied (`terrain-pages`) at most 158.
- Inside the cull, `list_seen` was mean 480 of 515 µs and max 2,608 of 2,633; handing the runs to the GPU about 35.
- `list_seen` tests every live page every frame: up to 22,115 at the visit's wide end (p50 about 11,600, mean 12,109), in 12,256 chunks, of which at most 6,411 are seen (p50 4,000). It costs about 30 µs a thousand pages at the median frame and about 90 at the wide end.
- Tuning the loop did not move it (L-HG74MGKXZUORH7OS), and testing each chunk once saves at most about 18 %.
- The frame's p99 was 2,592..3,039 µs, terrain's GPU p99 4,096..4,159 and the GPU's p99 6,016..6,079.

From the code, at the base set's view distance (`content/local/client.libsonnet`, 128 m by 48 m, coarser beyond 48 and 96):

- The held volume is 35 × 35 × 13 chunks, so 15,925 resident chunks (`ClientWorldContent::resident_chunks`).
- The session has 33,232 mesh pages (`ClientWorldContent::mesh_pages`: 225 × 72 + 504 × 21 + 496 × 13).
- The camera's far plane is the fog's end, 128 m (`camera_path_step`), and its vertical field of view is 70°.

The core keeps the live list as a swap-remove stack (`core/src/pages.rs#PageList`). It knows each page's chunk only through the page header the worker wrote. The client copies the whole list each frame in `terrain_upload` and walks it in `list_seen`.

What the measured case shows: the cull's cost is set by the pages it rejects, about two thirds of those it walks, and that number grows with the view. So only a test that rejects many pages at once bounds the cull. Shaving work off each page does not.

## Choices weighed

### A. Group the live pages into sectors of chunks, and cull sectors before pages (chosen)

A **sector** is a cube of chunks, `SECTOR_CHUNKS` a side, aligned to the world: chunk `c` lies in sector `c.div_euclid(SECTOR_CHUNKS)` on each axis. The word is new on purpose. "Block" is the voxel's word, and also names the memory a client lends (D-WBK5FRXWG7ZVCJJW). "Cell" is the coarse mesh's, and "region" and "parcel" are taken too.

The cull tests each occupied sector's box against the frustum. A rejected sector costs one test. In a sector that may be seen, the cull examines its pages, and tests each chunk's box once for all that chunk's pages, as its pages come together.

**Where the grouping lives.** There are three places it could live. The core keeps it (chosen), for these reasons:

- *In the core's live list.* The core already changes the live list in exactly two places, `PageList::show` and `PageList::hide`. Both run in the pump, as a mesh is delivered or retired (`core/src/replica.rs`). Both know the mesh's chunk: the replica passes its entry's position. Keeping each sector's pages current costs O(1) a page there:
  - each page holds a link to the next and the previous page of its sector;
  - a sector holds its first page and its page count;
  - a `PosTable` finds a sector's place from its key.
  
  Grouping in the core removes the per-page work from the frame instead of moving it. The pump bounds its own changes per call (`MorkPumpLimits`, D-H5IHV2IDAGC7ZF3S).
- *In the renderer alone*, there are two ways, and neither works:
  - The client could rebuild the sectors each frame from the live list, with a counting pass. That is cheaper than the box tests, but its work still grows with every live page, which the first criterion rules out.
  - The client could keep the sectors current from changes. To do that it must learn which pages left the live list. Today's view does not say: `PagesView` gives the whole live list and the pages to copy, but not the pages that left. It would then hold a mirror of the core's live set, kept in step through the C API. D-KFVSEX4SLQPSYIIH turned down that kind of split, because the mirror drifts. A page withdrawn before it was copied, or shown again for another chunk before the client looked, are exactly the cases where the two would part.
- *In both*, with the core keeping per-chunk lists and the client grouping chunks into sectors, the client still walks every chunk each frame (12,256 at the wide end). That is the same growth one level up.

So the grouping is the core's and the test is the renderer's. The sector edge is shared through the header as a constant, as `MORK_RUN_QUADS` is.

**The C API.** `MorkTerrain` changes as follows:

- It drops `live`.
- It keeps `live_count`, which the measured window reports.
- It gains `sectors`, a dense array of `MorkTerrainSector { int32_t low[3]; uint32_t first; uint32_t pages; }`, where `low` is the sector's lowest chunk.
- It gains `sector_count`.
- It gains `next_live`, one `u32` per page: the next page of the same sector, or `MORK_NO_PAGE`.

Its doc states the contract the client's cull rests on. Every live page appears in exactly one sector's chain. Its chunk lies in that sector's box. A chain has exactly `pages` pages. The page counts add up to `live_count`.

What the client checks, and what a bad view does:

- **At upload.** `terrain_upload` rejects the view and returns false, as it does today for counts past the pages, if:
  - `sector_count` is past its capacity;
  - `live_count` is past `page_count`;
  - the sectors' `pages` do not add up to `live_count`.

  These are O(sectors) checks.
- **At the cull.** `terrain_cull` has no failure path, and it also runs after the session has ended. So its walk cannot overrun what is sized from the pages:
  - it ends a chain at a link that is not a page;
  - it walks at most a sector's `pages` steps in each sector;
  - it walks at most `live_count` pages in all.

  `seen_pages`, `seen_order` and `drawn_runs` are sized from `page_count`, as now, so a core that broke the contract could list wrong pages but never write past the lists.

Within a sector, the core inserts each mesh's pages together at the head of the chain, so a chunk's pages sit side by side. The client then tests a chunk once and reuses its box, ring and facing for the pages that follow.

**Static allocation (D-PSG42SGCEEZ762OS).** Everything is sized from the session's declared capacities, in the session block's arena, at `Tables::lay`:

- The links: two `u32` a page, for `mesh_pages` pages. That is 266 KB at the base set.
- The sectors: at most one per held chunk, as a sector exists only while one of its chunks has a live mesh. So the dense array and the `PosTable` are sized from `resident_chunks`. That is 15,925 sectors, about 0.3 MB for the array and about 0.5 to 0.65 MB for the table, at its half-full load.

  A tighter bound from the held volume's box, at most 10 × 10 × 4 = 400 sectors at the base set, does not hold at every instant. Chunks kept behind are let go only when room is needed (`follow_view_distance`), so the held chunks are not always inside one box. A fuller table rejecting would be a defect. It cannot happen at this capacity, and the core asserts it.
- The client's copy: `next_live` (4 B a page, 133 KB) and the sectors, `malloc`'d once in `terrain_init` beside the renderer's other lists. Its capacity comes from the same `MorkSessionSpec` it opens the session with (`resident_chunks`). `terrain_upload` rejects a count past its capacity, as it does for pages today.

The links take the place of the flat list and `live_at`, which are the same size, so the session block grows by the sectors and their table, about 0.85 to 1.0 MB, against the client's 2 GiB budget (D-CBCY4M2MH23FPM7A).

**The sector's edge.** A larger sector means fewer sector tests but more pages examined at the frustum's edges. An unjudged benchmark on the build host, loaded at the time, settled it. It is build-host data, not a judgement (PILLARS, One reference machine).

- It used a synthetic held volume of the base set's shape: 20,081 live pages in 12,186 chunks, three pages a chunk in the near part, two in the first coarse ring and one beyond. The pages were taken from a shuffled pool and the list churned.
- It culled from 600 directions, pitches up to ±69°, three times each.
- Its source and output are in the unit's scratch folder, named after U-CK4FWCSFXCHETKT3 (`bench.c`, `hot.txt`, `cold.txt`).

| cull | mean µs | pages examined | sectors |
|---|---|---|---|
| page by page (`list_seen`'s shape) | 398 | 20,081 | |
| sectors of 2 chunks | 172 | 4,098 | 2,263 |
| sectors of 4 | 180 | 5,694 | 400 |
| sectors of 8 | 238 | 9,374 | 72 |

The table's figures are hot. With the caches flushed before each cull (`cold.txt`) they were 473, 210, 212 and 262 µs.

- In every direction and variant, the sector cull listed the same runs as the page-by-page cull: the same count and the same set. Rings were not compared. Both culls share the ordering, so ring order follows, but the benchmark did not check it; the unit test will (below).
- Walking each sector's pages as one contiguous range, rather than as a chain, saved 4 % hot and 8 % cold at the chosen edge. Skipping the page tests in a sector the frustum wholly holds saved nothing beyond the noise. Both are left out of the tracer. The contiguous range is the named next lever (Risk, below).
- Ordering by ring and listing the runs took about 30 µs of each cull in every variant.

**Chosen: 4 chunks (32 m).** It costs about the same as 2 with a sixth of the sectors, so a smaller table and fewer tests as the view grows. It is a constant in the core beside `RUN_QUADS`: like the run length, it trades two costs of the mechanism (D-ZNEPML7YU2PGJMU4), so it is a limit of the mechanism rather than content. The tracer's judged runs confirm it on the reference machine.

**What it does.**

*To the frame's CPU.* After the change, the cull's work is the occupied sectors (about 400 at the base set) plus the pages of the sectors the frustum may see. That is about the pages seen plus a fringe at the frustum's edges, and it is what terrain draws. Pages behind the camera and beside the frustum cost nothing.

On the build host this was 45 % of the page-by-page walk at 20,000 live pages. Scaled onto the measured case's 2.0 ms p99, that would project to about 0.9 ms on the reference machine. This is only a rough projection, for three reasons:

- it applies a mean over random directions to a p99 at the wide end;
- terrain-spike found the cost per page at the wide end three times the median's, for a cause not measured;
- the build host does not show that growth.

If the growth is cache misses on the pages' headers, the sector cull keeps it for the pages it examines. The three judged runs are what count.

The pump pays O(1) per page shown or hidden, for pages it already touches.

The client's copy, `next_live` plus the occupied sectors, replaces the copy of the live list:

- `next_live` is copied whole each frame the core's view is taken: 133 KB at the base set. That is O(`page_count`), a constant of the session, where the old copy was O(live pages), 88 KB at most.
- It is a `memcpy`, not a walk, timed in `terrain-pages`, which held under 160 µs with the old copy.
- Copying only what changed would need the changed links named, a second list to keep. It is not worth it unless `terrain-pages` shows the copy.

*To terrain's GPU.* No change is expected, and criterion 2 measures it. The same runs are listed in the same ring order, so the same slots are drawn. Order within a ring changes from the live list's swap-remove order to sector order. That order was never fixed, and it moves overdraw within a ring only (L-ABW7MWOMT4JOWVFK). The picture is the same either way, under the strictly-nearer depth test (D-U7L7SO3U36QOEKYE).

*Risk.* The risk is low to moderate:

- One mechanism changes shape across the C API.
- The core's grouping and the client's cull must agree on the contract. A test holds each side, and one holds the seam (next section).
- The equivalence argument rests on the sector's box being computed so that it contains its pages' boxes in floating point (next section).
- If the judged runs fall short, the cost left is the pages examined. The next levers, in order, are:
  - each sector's pages as a contiguous range;
  - each sector's chunk positions carried beside its chain, so that a page's header is read only once the page is seen.

### B. The cull off the frame thread

The cull could run on its own thread, overlapping the frame's other CPU work and joined before the world is drawn. A cull for the last frame's camera instead would need no join.

- *Cost.* A thread in the client (`threads.c`), a hand-off of the camera and the lists, and double-buffered copies of `next_live` or of the live list.
- *What it does to the figures.*
  - `terrain-upload` and `frame` are the main thread's own CPU, as a drawing measurement times them (D-NBONQOCRU2UWE2FN, `MorkTiming::Frame`). Both would fall: the cull's CPU would leave them, and the join's wait uses none.
  - `frame-interval`, the wall clock, would still wait for the cull whenever the cull outlasted the work it overlaps. Between the camera's placing and the world's draw (`frame` in `client/src/window_main.c`), only the actors' update and upload are there for it to overlap, and their cost follows the actors in view, not the terrain. In a wide view with few actors the cull would still mostly be waited on.
  - The reference machine's four cores already carry two core workers, the network thread, the UI script's thread and, in single player, the server.
  - So the budget's figures would improve while the frame the player sees would not. The figures would stop measuring the cost they exist for.
  - A cull for the last frame's camera would let terrain trail the camera by a frame at the edges of the picture, which `terrain_culled_for` refuses for a shot. That is a visible change, the owner's.
- *Left.* It moves the cost rather than removing it, and the cost still grows with every live page as the view grows.

### C. The cull on the GPU

A compute pass could test every live page, count each ring, sum the counts and scatter the runs nearest first (D-U7L7SO3U36QOEKYE). The draw would then read its count from an indirect buffer. The pinned sokol has `sg_draw_indirect`, and terrain already needs compute (`terrain_supported`).

- *Cost.* Three dispatches and their barriers, an indirect buffer, the live list or the sectors uploaded each frame, and new shader code in the client's GLSL.
- *What it does to the figures.*
  - The CPU's cull would fall to the dispatches.
  - Terrain's GPU time would gain the compute pass, on a 2013 GPU where terrain's share is the tightest budget (gpu-terrain p99 4.1 ms of 7). The second criterion asks that terrain's GPU be no worse than the base's.
  - The runs drawn, which the measured window reports from the CPU's count (`measure_frame_end`) and L-GD2FKL5WRNUN7H5R's fit is to be remade on, would need a delayed read-back.
  - The page-by-page cull could no longer be compared in a test without a GPU.
  - The software renderer, which CI's shots use, would run the compute pass on the CPU.
- *Left.* It is a larger change to the draw path and to what a run measures, for a cost the sector cull removes on the CPU. It is the lever to reach for if a farther view distance makes even the seen pages too dear on the CPU. That is a backlog candidate at finalize (Harvest), not this slice.

## How "draws exactly the same pages" is proved

The sector cull and the page-by-page cull must list the same runs in the same ring order. The proof has four parts.

1. **The client's cull, against the page-by-page cull, over a scripted view.**
   - The pure listing moves out of `terrain.c` into a module with no GPU calls (`client/src/terrain_cull.c`), which the client's unit-test binary links (`scripts/build.sh`, `unit_test.h`).
   - Its test (`terrain_cull_test.c`) keeps today's `list_seen` as the oracle: in the test, not the client, so there is no second cull in the game. The oracle repeats the ring, facing and run logic, so a later change to how the cull lists runs changes the oracle with it. A comment at the oracle says so.
   - The test builds a held volume of the base set's shape, from the chunk counts and pages per chunk above, at positions both sides of zero, grouped by the core's contract.
   - The volume includes sectors whose low corner is far from the eye, where the float error of a corner is largest.
   - It then culls along a scripted view: turns through every heading at several pitches, from eyes placed at a sector's corner, at its middle, and stepping across sector and chunk borders.
   - At each step, it asserts that both lists hold the same runs in every ring, and that each list's rings never decrease.
   - It also asserts the work bound, the slice's first criterion as an observable: pages added in sectors behind the camera add nothing to the pages the cull examines.
2. **The core's grouping, against its contract.** A module test in `core/src/pages.rs` shows and hides meshes of many chunks in a seeded churn. That includes a page shown, hidden and shown again before it is taken, and a sector emptied and filled again. After each step it checks:
   - every live page lies in exactly one sector's chain;
   - its chunk lies in that sector's box;
   - each chain's length is its count;
   - the counts sum to `live_count`.
3. **The seam, on the real view.** The server tests' support walks the sectors' chains in place of the flat list (`server/tests/support/mod.rs`, `sky_light`). That walk asserts the same contract on the `MorkTerrain` the C API really hands out:
   - each page's header chunk lies inside its sector's box, computed from `low` and the sector's edge;
   - each chain's length is its `pages`;
   - the counts sum to `live_count`.

   Today `sky_light` has one caller, the roof world's settled light (`server/tests/world.rs`). That world holds 27 chunks from −1 to 1 on each axis, so at most 8 sectors, on both sides of zero.

   What this covers that parts 1 and 2 cannot: `low` as laid, `div_euclid` below zero, and `first` and `next_live` as laid. It extends a shared scenario and starts no server of its own, so `server/tests/servers.txt` is unchanged.

   What it does not cover:
   - It reads the Rust constant, not the generated header's. The header is generated from the Rust constant (`scripts/header.sh`), so the two cannot differ.
   - It does not read what `terrain_upload` copies on the client's side. That copy rests on part 4.
4. **What the client draws, end to end.**
   - The window scenarios' shots (the viewpoints of `content/local/view.libsonnet`) are taken of the tracer's merge commit and of its first parent. They are looked at side by side in the Evidence and must show the same terrain.
   - The runs drawn at each viewpoint's end, which the client prints, are compared as numbers.
   - The held world is not exactly the same set between two runs (L-VVX6UCWSC4IZLENN), so a difference is explained from the live pages beside it, or it is a defect.

**Why the equality is exact rather than close.** `frustum_may_see` tests a box's corner farthest along each plane's normal. Rounding is monotone, so the test is monotone in the box's corners. The sector's verdict therefore stands for each of its pages only if every page's box lies inside the sector's box *as rounded*. The design has to compute the sector's box so that this holds.

- *Low corner.* The page's is `fl(c·8 − off)`, and the sector's is the same formula at its lowest chunk. It is monotone in `c`, so it holds.
- *High corner.* The page's is `fl(fl(c·8 − off) + 8)`. A sector's high corner of `fl(fl(s·8 − off) + 32)` would be rounded at another magnitude, and could fall up to about a micrometre below its last page's. The benchmark did exactly that, and its 600 directions never met such a plane.
- So the sector's high corner is the page formula at its last chunk: `fl(fl((s + SECTOR_CHUNKS − 1)·8 − off) + 8)`. That is monotone in `c`, so every page's box lies inside its sector's box by construction.

The argument also needs the sector's test and the page's test to be one function, compiled once. Two copies of the expression, inlined or contracted differently, would be two tests that round differently. So both go through `frustum_may_see`. The code's reason at the sector's box says both of these things.

Then a plane that leaves the sector's box wholly outside leaves each page's box outside too, and the page-by-page cull would reject those pages as well. In a sector that may be seen, every page gets the same test the page-by-page cull gives it. Part 1 checks the result. Part 1's volume includes the corners where the error is largest, but it cannot stand in for the construction.

## How the three judged runs are taken

- **The command.** `mise run deploy U-CK4FWCSFXCHETKT3 frame-unsynced`, bare, on the reference machine.
  - The slice's runs are of the tracer's merge commit on main. The base runs are of that commit's first parent, from a detached worktree, deployed under the same unit id, as task/terrain-spike did.
  - `frame-unsynced` is the whole-visit run the spike was seen in, with the wide views L-YI4MHUBTJH6IPEKV says to judge per-page work on.
  - The run waits for a quiet machine and takes its lock itself (AGENTS.md, Drive).
  - A void run is run again and not counted (D-V5L3RY3OGNJDL3DT). On both sides, the three runs counted are the first three valid ones, with none dropped: the base runs set the marks.
  - Each run's logs are copied out of deploy's folder before the next run starts, as the next deploy of the same unit and run empties it (L-F6CYOPBOJF6EGS23).
- **Interleaved with the base.** The runs alternate: base, slice, base, slice, base, slice.
  - task/terrain-spike found an 11 % frame p99 gap between batches taken apart, which was the machine and not the change, and L-TREXIWCPV5R5QWPQ found a frame thread's p99 moving by more than 0.1 ms between rounds.
- **Read from each run:**
  - `terrain-upload` p99 and max, and `terrain-cull` and `terrain-pages` p99 and max;
  - the frame's p99;
  - `gpu-terrain` p99 and the GPU's p99;
  - the others' share of the CPU;
  - the live pages and runs drawn.
- **Judged.** The unchanged code would pass the 3 ms mark alone in most sets of three runs: eight of terrain-spike's nine runs stayed under it. So the criterion adds a mark the base fails:
  - Each of the three slice runs keeps `terrain-upload`'s max under 3,000 µs.
  - Each slice run's `terrain-upload` max and `terrain-cull` p99 lie below the lowest of the base runs'. This shows the mechanism, and the room the backlog item asked for.
  - Each slice run's `gpu-terrain` p99 and frame p99 lie at or below the highest of the base runs' buckets.
  - If one of those lands a bucket above, the means decide, as L-TREXIWCPV5R5QWPQ asks for a sub-millisecond gap. The slice run's mean must lie within the base runs' range of means, or below it.
  - Three base means are a narrow range, and `gpu-terrain` sat in one bucket in all nine of terrain-spike's runs. So a slice mean just above that range is not yet a failure. One more interleaved pair is taken, the third build L-TREXIWCPV5R5QWPQ asks for, and its means decide.
  - The projection puts `terrain-cull` p99 near 0.9 ms. That figure is a guide, not a mark.
- **Where it is kept.** Consoles go in the unit's scratch folder, and the table goes in Evidence.
- **After the merge.** The terrain step's breach was also seen in the `scenarios` run. Main's daily run after the merge is the last confirmation, and its first standing run is cited in the slice's Evidence at finalize.

## Open for the owner

None of this slice's choices needs the owner:

- nothing visible changes;
- the 3 ms budget stays the owner's and is kept;
- static allocation is kept, with every new table sized from the session spec;
- no cornerstone moves.

The off-thread cull for the last frame's camera would be a visible change, but it is left, so it is not asked.

One thing for the owner to see rather than to decide: the owner called it a "block-of-chunks" cull. The design names the grouping a sector, because "block" is the voxel's word (D-WBK5FRXWG7ZVCJJW). The lead adds the word to that record when the slice harvests it.
