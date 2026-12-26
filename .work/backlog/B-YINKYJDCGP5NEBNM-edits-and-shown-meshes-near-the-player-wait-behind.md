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
