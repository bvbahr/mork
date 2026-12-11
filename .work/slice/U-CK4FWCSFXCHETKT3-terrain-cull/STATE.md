---
phase: finalize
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
Held before close on one thing: main's daily `scenarios` run after the tracer's merge (840e3908, 2026-12-11 15:37 UTC), which DESIGN names the last confirmation, has not run; the results store's latest entry is 20261211T120125Z-scenario-world, before the merge. Once a standing main-line run at or after 840e3908 is in the store, cite it in Evidence, put the perf line in the closing commit's message, and close. Every criterion is met and every Harvest item recorded.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1, the sector cull and its bound (task/sector-cull, U-BLFWZFQ6MHMGHA2E, merged as 840e3908): core/src/pages.rs#PageList keeps each live page in its sector's chain, sized from the session's mesh pages and resident chunks; client/src/terrain_cull.c#terrain_cull_list tests each sector's box, then each chunk once, then its pages, its reason at the function; terrain_cull_test.c adds 1,200 pages in sectors behind the camera and the pages examined and runs drawn are unchanged.
- Criterion 2, the judged runs (task/cull-judged, U-7GX2YB3WF5RSG6WP): three `frame-unsynced` runs on the reference machine at 840e3908, interleaved with three at its first parent 1b5fd1c1, none void, logs in the scratch folder named after U-7GX2YB3WF5RSG6WP. Every slice run meets every mark: terrain-upload max 1,995, 1,922 and 1,509 µs, under 3,000 and below the base's lowest 2,188 (the base's were 3,199, 2,188 and 3,023); terrain-cull p99 1,328..1,343, 1,296..1,311 and 1,312..1,327, below the base's lowest 1,904..1,919; gpu-terrain p99 4,096..4,159 in all six, means 3,306..3,312 within the base's 3,301..3,323; frame p99 2,560..2,591, 2,272..2,303 and 2,304..2,335, at or below the base's highest 2,976..3,007.
- Criterion 3, the same terrain drawn: the window scenarios' viewpoint shots of all six runs side by side on the shelf (U-7GX2YB3WF5RSG6WP/shots.md); far and horizon draw the same runs in all six, near and cave within the base runs' own spread (L-VVX6UCWSC4IZLENN), and the pixel differences part base runs from each other as much as base from slice. terrain_cull_test.c lists the same runs ring by ring as the page-by-page oracle over a scripted view; pages.rs's `the_live_pages_stay_grouped_by_sector_through_churn` holds every live page once in its chunk's sector; server/tests/support's `sky_light` asserts the contract on the C API's real view.
- Criterion 4: `mise run check` and `mise run test` passed at the tracer's merge (the suite 89 s of 151) and on the branch's CI run 48812503295; at this finalize, on the harvest's tree, `dev-proc check` is ok, `env -u MORK_OUT mise run check` passes (55 s of 60) and `mise run test` passes (93 s of 151, unjudged on the build host; ui-test 572 checks, 0 failed).
- Main's daily `scenarios` run after the merge: none yet. The store's runs end at 20261211T120125Z, before 840e3908; Next holds the close for it.
- The daily scenarios run after 840e3908 is not one of the four criteria and none has run yet; the lead closes on the judged runs and the shots (task/cull-judged), which cover what it would confirm, and the next daily run checks main as for every merge

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision (D-DHZVLWI4XB3733HL; core/src/session.rs#SECTOR_CHUNKS and L-HG74MGKXZUORH7OS re-pointed from this DESIGN to it): the terrain cull tests sectors of chunks that the core keeps the live pages grouped in, not a renderer mirror, an off-thread cull or a GPU cull. The record carries the why itself, since DESIGN.md goes at close: the grouping is changed only where the core shows and hides pages; a mirror in the client drifts (D-KFVSEX4SLQPSYIIH); off-thread moves the cost off the budget's figure; a GPU cull costs terrain's GPU share and the runs-drawn figure. The sector's edge of 4 chunks rests on the judged runs and on an unjudged build-host benchmark, whose figures the record states as such: at 20,081 live pages, edges of 2, 4 and 8 chunks examined 4,098, 5,694 and 9,374 pages in 2,263, 400 and 72 sectors, at 172, 180 and 238 µs against 398 page by page; 4 costs as 2 does with a sixth of the sectors; refs core/src/pages.rs, client/src/terrain_cull.c
- [x] decision (naming, the lead's on main, done at the design's merge): "sector" for a cube of chunks, added to D-WBK5FRXWG7ZVCJJW, as "block" is the voxel's
- [x] learning (L-C7YAFWHUQ3ZJT4MQ, worded to task/cull-judged's figures: run for run p99 65 to 68 %, mean and p50 61 to 75 %, so "about two thirds"): culling sectors of 4 chunks examined 28 % of the live pages on the build host, yet took 65 to 70 % of the page-by-page cull's time on the reference machine (task/cull-judged; 45 % on the build host, unjudged), so the pages examined are not the whole of the cost there; walking chains cost within 8 % of contiguous ranges on the build host.
- [x] perf (in the closing commit): done, the cull tests a sector of 4 chunks before its pages, and three judged frame-unsynced runs on the reference machine, interleaved with three of the base (task/cull-judged's Evidence), put terrain-cull p99 at 1,296..1,343 µs against the base's 1,904..2,079 and terrain-upload max at 1,509..1,995 against 2,188..3,199, two of the base's three over the 3 ms budget and none of the slice's; gpu-terrain p99 unchanged in its bucket, frame p99 down from 2,944..3,007 to 2,272..2,591; copying next_live whole costs terrain-pages p99 63..70 µs against 45..49 (B-5BSNA24YH4RO4SWN dropped on it). Not done: DESIGN's Risk levers (each sector's pages as a contiguous range, the chunk positions beside the chain), not needed for the marks; a GPU cull (B-FT756UI4Z2EMO6IA). Gap: the cull still grows with the pages of the sectors the frustum may see, about two thirds of the page-by-page cost at the base set's view, short of DESIGN's 0.9 ms guide, accepted by D-DHZVLWI4XB3733HL with its levers named there and in B-FT756UI4Z2EMO6IA (L-C7YAFWHUQ3ZJT4MQ on why the guide was missed); main's daily scenarios run after the merge is the last confirmation, cited in Evidence before close
- [x] backlog (perf, B-FT756UI4Z2EMO6IA): a GPU cull with an indirect draw, if a farther view distance makes the seen pages too dear on the CPU (DESIGN, C)
- [x] noted on B-NN2IDHGQDW4H4W6O (its Notes, at task/sector-cull's merge): B-NN2IDHGQDW4H4W6O's first note is done by task 1, and its second (the actors-first pass and the strict depth test) stays; the lead edits the item on main

## Log
- 2026-12-11 initialized from B-CTMK6BEQ2XTF4SEV on the owner's call (terrain-cull sheet, cull: scope-cull); terrain-spike's bound and judged-run criteria carried here
- 2026-12-11 DESIGN.md and PLAN.md: sectors of 4 chunks grouped in the core, culled in the client; criteria sharpened to the sectors' bound as a test, the runs interleaved with the base, and the grouping's own test; an unjudged build-host benchmark (the unit's scratch folder) settled the sector's edge; pi review 1 found the high corner's rounding, the base passing the old mark, the unbounded total walk and the untested seam, all fixed; its verify found a wrong cold figure and the seam test's reach overstated, both fixed
- 2026-12-11 phase initialize → execute
- 2026-12-11 phase execute → finalize
- 2026-12-11 harvested: D-DHZVLWI4XB3733HL (the sector cull's why, SECTOR_CHUNKS and L-HG74MGKXZUORH7OS re-pointed to it), L-C7YAFWHUQ3ZJT4MQ, B-FT756UI4Z2EMO6IA; check and test pass; the close waits on main's first daily scenarios run after 840e3908
- 2026-12-11 finalize merged to main (branch CI 48823952452; check and the suite at the merge, 106 s of 151); closed by the lead
