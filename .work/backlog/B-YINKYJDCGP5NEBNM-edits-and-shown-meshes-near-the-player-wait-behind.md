---
created: 2026-12-14
---

# B-YINKYJDCGP5NEBNM Edits and shown meshes near the player wait behind streaming

## Why
Performance work. Edits, overlays, repair installs and the meshes of shown chunks share one FIFO worker queue (`core/src/workers.rs#Pool`) and the round-robin mesh list with the join's streaming. frame-build on the reference machine at af39b39c waited up to 2.25 s for a shown slot and left 20 of 45 builds unjudged, nearly all in fallback. A player building while the view still streams waits behind distant chunks. Whether this matters after the join is the settled frame-build run's question (slice predict-build); pull this item only if that run or play shows it.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
Proposed by U-QHM4TBWF5HEOY3EL: an urgent band in the worker pool, an urgent mesh list, and repair wants sent ahead of streaming wants. The review of that proposal found traps:
- capping queued streaming jobs makes `mesh_listed` stop on NoRoom;
- the `retry_entries` stack is LIFO, which inverts nearest-first;
- a client-side alternative paces un-emitted distant wants near `answers_in_flight`;
- D-AHGQ7ATNXARUGNTS's ring-safety argument rests on the FIFO order.
- Owner, 2026-12-15, sheet 2026-12-15-owner-gates (join-build-feel = no): judge it at rtt-100 in play; pull only if play shows a problem. Left unpicked until the owner's play says so (needs: owner).
- Ruling (2026-12-15, pending, sheet drive-calls/2026-12-15-horde-and-backlog.ask.json): stays pending until the owner tries building during loading on the impaired server; needs: owner kept.
- 2026-12-26: asked again with a server to try it on (gpc21, port 7796, 100 ms there and back): shelf sheet drive-calls/2026-12-26-open-questions/open-questions.ask.json, question build-while-loading.
- 2026-12-26, the owner (sheet drive-calls/2026-12-26-open-questions, build-while-loading = lags): it bothers, and "measure how big change it is". So the size of the change is worked out first and told to the owner, before anything is built. Building at will is a playtest tool (D-NVOJ2FN3W5UURZRF), so whether digging, doors or bashing beside a loading player wait the same way decides what it is worth.
- 2026-12-26, how big it is, read at 27c6de604, nothing built or measured. One task of middling size, in the client's core only; my estimate is 200 to 300 lines of code and about as many of tests. The server needs nothing: a tick's edits go out before the rest of what it tells (server/src/sim.rs, tell). The client waits three times: for a worker to build the chunk, for its turn in the mesh list, and for a worker to mesh it. The change: an urgent queue in core/src/workers.rs like the one flashlight shading has, with room kept for it; an urgent mesh list with mesh slots kept for it (core/src/replica.rs, mesh_listed); and marking what is urgent, an edit or a shown block near the player and the meshes beside it (request, try_start_overlay). D-AHGQ7ATNXARUGNTS now says the order of jobs is no part of the safety argument, so that trap above is gone.
- What it is worth in play: a wall the zombies break goes through the same queues as a placed block, so somebody who has just joined sees it stand too long. It is only the drawing that is late: the player's own step and aim read the edits heard, ahead of the chunk (Replica::collision, core/src/replica/collision.rs, and Replica::voxel, core/src/replica.rs). Once the view has loaded there is little in the queues.
- Before building: no run shows the wait. frame-build settles first (settle: true, tools/harness/src/run/frame_run.rs), so it needs a variant that builds while the view loads, measured before and after. workers.rs is mork-looks-2's until their round is in task/new-ground.
- held: the owner has the size now and says whether to build it; the lead recommends yes but without hurry, after the horde's night, as only the drawing is late and only while the view loads
- 2026-12-30: asked on the shelf's sheet drive-calls/2026-12-30-vehicles-and-light.ask.json, question nearby-first.
- Owner, 2026-12-30 (sheet vehicles-and-light, nearby-first = yes): build it, without hurry; first a test that shows the wait, then the change.
