---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The terrain cull tests sectors (cubes of chunks the core keeps the live pages grouped in, sized from the session's declared capacities) before pages, and examines only the pages of sectors the frustum may see; a unit test shows that live pages added in sectors behind the camera add none to the pages the cull examines; the reason is in the code
  - Three judged runs on the reference machine (`mise run deploy U-CK4FWCSFXCHETKT3 frame-unsynced`) of the tracer's merge commit, interleaved with three of its first parent (the base), each keep terrain's system.max (`terrain-upload` max) under 3 ms and, with its `terrain-cull` p99, below the lowest of the base runs'; and each run's `gpu-terrain` p99 and frame p99 lie at or below the highest bucket of the base runs' (a bucket above is judged by the means, DESIGN)
  - What the client draws is unchanged, the same terrain in the window scenarios' shots of the tracer's merge commit and its first parent, with a unit test that the sector cull lists exactly the runs the page-by-page cull lists, ring by ring, over a scripted view; a core test that the grouping holds every live page once in its chunk's sector; and the server tests' support checking that contract on the C API's real view
  - mise run check and mise run test pass
---

# slice/terrain-cull

## Purpose
The terrain step's spike over its 3 ms system.max is its cull walking every live page every frame; the owner keeps 3 ms and has a cull that rejects whole off-screen regions at once scoped as a slice of its own (terrain-cull sheet, cull: scope-cull, 2026-12-11).

## Scope
In: the core's live pages grouped by sector (a cube of chunks; "block" is the voxel's word) and handed to the client through `MorkTerrain`; the client's cull testing sectors, then each chunk once, then its pages; the tests that the new cull lists what the page-by-page one did; the cull's timing (`terrain-cull` inside the terrain step). DESIGN.md weighs the grouping's place, the cull off the frame thread and on the GPU, and says why it takes the first; PLAN.md holds the tasks.
Out: the 3 ms budget (the owner's, kept); the view distance (a visible change, the owner's); terrain's GPU cost (D-ZNEPML7YU2PGJMU4); renaming the `terrain-upload` timing (its own backlog item).

## Context & constraints
- Until this lands, a terrain step over 3 ms fails a scenario run and costs a confirmation run out of the daily cap: the owner accepted that over a temporary raise.
- task/terrain-spike's Evidence (in its last version, `dev-proc dig U-TXGDYQSKBDJBYEKG`) holds the measured case: `list_seen` is nearly all of the cull, up to 22,115 live pages in 12,256 chunks at the 128 m view's wide end, at most 6,411 seen; about 30 µs a thousand pages at the median frame, about 90 at the wide end; micro-optimising the loop did not move it, and testing each chunk once saves at most about 18 %.
- The core's live-page list is mostly grouped by chunk already (13,600 changes of chunk along 22,115 pages).
- Records to read: `$DP find "terrain cull chunk page renderer frame budget"`; D-CBCY4M2MH23FPM7A (the budget), D-PSG42SGCEEZ762OS (static allocation: any hierarchy is sized from declared capacities).

### Origin
Promoted from backlog: B-CTMK6BEQ2XTF4SEV Cull terrain by chunk, not by page

### Why
Culling runs on the main thread inside terrain-upload, a system held to 3 ms (D-CBCY4M2MH23FPM7A), and its cost grows with the view, so a longer view or more players only make it worse.

## Next

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: the terrain cull tests sectors of chunks that the core keeps the live pages grouped in, not a renderer mirror, an off-thread cull or a GPU cull. The record carries the why itself, since DESIGN.md goes at close: the grouping is changed only where the core shows and hides pages; a mirror in the client drifts (D-KFVSEX4SLQPSYIIH); off-thread moves the cost off the budget's figure; a GPU cull costs terrain's GPU share and the runs-drawn figure. The sector's edge of 4 chunks rests on the judged runs and on an unjudged build-host benchmark, whose figures the record states as such: at 20,081 live pages, edges of 2, 4 and 8 chunks examined 4,098, 5,694 and 9,374 pages in 2,263, 400 and 72 sectors, at 172, 180 and 238 µs against 398 page by page; 4 costs as 2 does with a sixth of the sectors; refs core/src/pages.rs, client/src/terrain_cull.c
- [x] decision (naming, the lead's on main, done at the design's merge): "sector" for a cube of chunks, added to D-WBK5FRXWG7ZVCJJW, as "block" is the voxel's
- [ ] learning: culling sectors of 4 chunks examined 28 % of the live pages on the build host, yet took 65 to 70 % of the page-by-page cull's time on the reference machine (task/cull-judged; 45 % on the build host, unjudged), so the pages examined are not the whole of the cost there; walking chains cost within 8 % of contiguous ranges on the build host.
- [ ] perf: done, the cull tests a sector of 4 chunks before its pages, and three judged frame-unsynced runs on the reference machine, interleaved with three of the base (task/cull-judged's Evidence), put terrain-cull p99 at 1,296..1,343 µs against the base's 1,904..2,079 and terrain-upload max at 1,509..1,995 against 2,188..3,199, two of the base's three over the 3 ms budget and none of the slice's; gpu-terrain p99 unchanged in its bucket, frame p99 down from 2,944..3,007 to 2,272..2,591; copying next_live whole costs terrain-pages p99 63..70 µs against 45..49 (B-5BSNA24YH4RO4SWN). Not done: DESIGN's Risk levers (each sector's pages as a contiguous range, the chunk positions beside the chain), not needed for the marks; a GPU cull (its backlog line below). Gap: the cull still grows with the pages of the sectors the frustum may see, about two thirds of the page-by-page cost at the base set's view, short of DESIGN's 0.9 ms guide; main's daily scenarios run after the merge is the last confirmation, to be cited at finalize
- [ ] backlog (perf): a GPU cull with an indirect draw, if a farther view distance makes the seen pages too dear on the CPU (DESIGN, C)
- [ ] backlog: B-NN2IDHGQDW4H4W6O's first note is done by task 1, and its second (the actors-first pass and the strict depth test) stays; the lead edits the item on main

## Log
- 2026-12-11 initialized from B-CTMK6BEQ2XTF4SEV on the owner's call (terrain-cull sheet, cull: scope-cull); terrain-spike's bound and judged-run criteria carried here
- 2026-12-11 DESIGN.md and PLAN.md: sectors of 4 chunks grouped in the core, culled in the client; criteria sharpened to the sectors' bound as a test, the runs interleaved with the base, and the grouping's own test; an unjudged build-host benchmark (the unit's scratch folder) settled the sector's edge; pi review 1 found the high corner's rounding, the base passing the old mark, the unbounded total walk and the untested seam, all fixed; its verify found a wrong cold figure and the seam test's reach overstated, both fixed
- 2026-12-11 phase initialize → execute
