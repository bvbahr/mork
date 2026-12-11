---
phase: finalize
parent: U-CK4FWCSFXCHETKT3
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The core keeps every live page in its chunk's sector (core/src/pages.rs), laid in the session block from mesh_pages and resident_chunks, and MorkTerrain hands out the sectors and next_live in place of the flat live list, its doc stating the contract
  - The client's cull tests each sector's box (its high corner from its last chunk) through frustum_may_see, then each chunk once, then its pages; terrain_upload checks the counts and the walk is bounded; the reason is in the code
  - unit-test's terrain_cull_test.c lists the same runs, ring by ring, as the page-by-page cull kept there as the oracle, over a scripted view, and shows pages added in sectors behind the camera add none to the pages examined; a pages.rs test holds the grouping's contract under churn; the server tests' support asserts it on the real view
  - 'The docs naming the live list follow the change, the records whose refs move are reported to the lead, and a perf: Harvest line accounts for the task'
  - mise run check and mise run test pass
---

# task/sector-cull

## Purpose
The tracer of slice/terrain-cull: the core keeps the live pages grouped in sectors of 4 chunks and the client culls sectors, then each chunk once, then its pages, so the cull no longer tests every live page each frame (the slice's DESIGN.md and PLAN.md, task 1).

## Scope
In: the parent's PLAN.md, task 1: the core's grouping, the C API's view, the client's cull and its tests, the docs that name the live list, an unjudged build-host look.
Out: the judged runs and the shots (task 2); the next levers in the parent's DESIGN, Risk.

## Context & constraints
The parent's DESIGN.md holds the why: the sector's box and its rounding, what the client checks, static allocation (D-PSG42SGCEEZ762OS). What is drawn must not change, and the oracle stays in the test, not the client.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
The grouping, the C API, the cull and its three tests are in; the unjudged build-host run is taken and the pi review's findings fixed, check and test pass; next the lead's merge and task 2's judged runs. No question waits on the owner.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Grouping: core/src/pages.rs keeps each live page in its sector's chain, the sectors dense in a Stack with a PosTable from key to place, all laid in the session block from mesh_pages and resident_chunks; `the_live_pages_stay_grouped_by_sector_through_churn` holds the contract over 4000 seeded steps across zero on every axis, reaching pages shown again before a take and sectors emptied (both counted and asserted).
- C API: MorkTerrain hands out sectors, sector_count, next_live and live_count in place of the flat list, its doc stating the contract; MORK_SECTOR_CHUNKS and MORK_NO_PAGE are asserted equal to the core's.
- Real view: server/tests/support's sky_light walks every sector's chain and asserts its pages lie in its box, its length is its count and the counts add to live_count; the roof test, which calls it each frame, passes.
- Client: client/src/terrain_cull.c tests each sector's box through frustum_may_see, high corner from its last chunk; terrain_cull_take refuses counts past the room or not adding up, and the walk stops at the sector's count, the live pages and any link past the pages. The camera's pure view functions moved to camera_view.c so unit-test links the cull without the core.
- Oracle: terrain_cull_test.c lists the same runs ring by ring as the page-by-page cull over a 35x13x35-chunk volume (about 19700 pages, 400 sectors) from a sector's corner at the origin, a sector's middle and 13 steps across chunk and sector borders, at 16 or 8 headings by 5 pitches; 1200 pages added in sectors behind the camera leave the pages examined and runs drawn unchanged. A mutation of the sector's high corner by one chunk fails 643 checks. A sweep of 20000 eyes, offsets to a float's precision and sectors up to 128 chunks away holds every chunk's box inside its sector's as rounded; the DESIGN's rounding bug (high corner as low plus the sector's edge) fails it on 26880 corners, where the oracle views alone missed it. terrain_cull_take refuses each of six broken views (sectors past the chunks held, counts not adding up, live or changed pages past the session's, a changed page past the pages, another session's) and copies nothing of them. The churn test also holds the sector table's places, and a second test fills the sectors to the chunks held and empties them. unit-test: 1461 checks, 0 failed.
- Gate: at 0893667b on a clean tree, `env -u MORK_OUT mise run check` passes (22 s of 60) and `mise run test` passes (96 s of 151, unjudged on the build host; unit-test 1461 checks, ui-test 572, 0 failed).
- Review: pi (claude-fable-5-2) on d0c59b84 found no correctness bug in the grouping or the cull; its risks (changed pages unchecked, signed overflow on a broken position, a hide under the wrong sector silent mid-chain), test gaps and cleanups are fixed in the following commit.
- Unjudged look (gpc21, software render under Xvfb, base set, 600 ticks, d0c59b84): the visit completes and terrain draws (11379 runs, 0 meshes without pages); terrain-cull p50 148, p99 238, max 271 µs; terrain-pages p50 62, p99 336, max 483 µs; terrain-upload p99 484, max 666 µs. No same-host base run: /scratch filled to its last 40 KB while main's was building, so the fall is task 2's to judge on deb19 against the DESIGN's base figures.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf (in the closing commit; the terrain-pages gap as B-5BSNA24YH4RO4SWN): done, the cull tests a sector before its pages, so pages in sectors behind or beside the frustum cost nothing (the oracle test shows it), and an unjudged build-host run shows the visit drawing with terrain-cull p99 238 µs in software; not done, the judged runs on deb19 against the base, the contiguous sector range and the other levers of the DESIGN's Risk; gap, terrain-pages now copies next_live whole each upload (p99 336, max 483 µs on the build host, where the DESIGN expected it under 160), until task 2's runs measure it on deb19
- [x] learning (L-L442GBFULEZ7UFD4): unit-test links no core library, so a client file it tests calls nothing of the core; the camera's pure view (camera_view.c) was split from its placing (camera.c), which uses the core's position arithmetic, for the cull to be tested there
- [x] done by the lead at the merge: for the lead, list_seen is gone; the records that ref client/src/terrain.c#list_seen move to client/src/terrain_cull.c#terrain_cull_list: D-U7L7SO3U36QOEKYE, D-ZNEPML7YU2PGJMU4, L-ABW7MWOMT4JOWVFK, L-GD2FKL5WRNUN7H5R (which keeps client/src/terrain.c#terrain_cull), L-HG74MGKXZUORH7OS, L-YI4MHUBTJH6IPEKV
- [x] noted on B-NN2IDHGQDW4H4W6O: for the lead, B-NN2IDHGQDW4H4W6O's first note is done (the ring ordering split out in terrain_cull.c's list_runs, and terrain_cull_test.c checks the rings never decrease); its second note, the actors-first pass and the strict depth test, stays

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 the grouping, the C API, the sector cull and its three tests in; check passes, unit-test 1458 checks, 0 failed
- 2026-12-11 unjudged frame-unsynced on the build host, in software: the visit completes; main's base run could not be built, /scratch being full
- 2026-12-11 pi review of d0c59b84: no correctness bug; risks, test gaps and cleanups fixed
- 2026-12-11 merged to main (branch CI 48812503295 on bdd1b93f; check and the suite at the merge, 89 s of 151); the six records citing list_seen re-pointed
- 2026-12-11 phase execute → finalize
