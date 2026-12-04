---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - The windowed client draws the terrain the visit wants, from paged shared GPU storage in one camera-relative draw (D-ZS43UVPNS5JBWJAV) under its own gpu-terrain span
  - Each chunk is lit and meshed by one core worker job reading its resident neighbours, into fixed session-block slots with paged mesh output (D-AHGQ7ATNXARUGNTS, B-O4KTBHGBSXQ62DL2); the design is recorded as a decision with its rob1 cost per chunk
  - Skylight starts from the seed's column tops, block light from per-block content values keyed by today's block names; the core carries the sim light model and a never-darker check runs in the suite (D-DN5S2O3ILYK6OQWP)
  - No main-thread system passes 3 ms p99 while chunks arrive; an edit from an in-process server test remeshes within a stated number of frames
  - The world draws to a 1280x720 target scaled to the screen, UI at native resolution (B-AZKRGORUVKFAE62N); sky, fog, camera paths and view radius come from content
  - 'Terrain joins the frame scenario: stamped rob1 runs fly the content views at the largest radius today''s slots hold and report terrain''s GPU p99 against 7 ms; a gap is backlog marked perf'
  - Near, far and cave shots on rob1 for the owner; spike/chunk-light is deleted, its records pointing at the core or by commit (D-D2ZAXHAV2YK3ZHCX)
---

# slice/terrain

## Purpose
Clients draw the streamed world on rob1 within terrain's share of the frame, so a player can see where they walk and dig

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-H3LI5JQDJXQXSKY3 Remesh off the main thread

### Why
Remeshing streamed chunks runs on the main thread: p99 3.1–3.4 ms per frame on turd1 and rob1 when new chunks arrive, which shows as frame spikes.

### Notes
perf. Move remeshing to workers writing into client-owned memory (relates to B-PLICD25XCQC7W5OI); keep edit remeshes prompt.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Branch tip 4a05496, merged with check and test passing on main (suite 47 s of 120 s; test 3 of 3 on the branch). Quiet rob1, VERDE, synced frame at the shipped 6 chunks (fog 32-48 m), clean complete stamp: gpu-terrain p99 4.29-4.35 ms against 7, gpu total 6.46-6.53 ms, main-thread frame p99 1.36 ms, terrain-upload 0.55 ms, draw 0.41 ms, pump 0.19 ms, refresh gate passed; load 0.24/0.48. frame-far, unsynced, 9 chunks: gpu-terrain 9.47 ms, the gap to slice 7. crowd 300 actors: gpu-terrain 4.35, actors pump p99 3.52 ms over 3. Before frustum culling 9 chunks read 28.9 ms. Client pump allocation test: 0 allocations meshing 27 chunks, an edit and remeshes (17 on the old code). Smoke flies the views after the session ends and fails if a shot's terrain was culled for another camera; shown to catch the regression. Remesh after edit 3 frames against REMESH_FRAMES 4. Shots: scratchpad U-HWPHXRB3UE2XVDIJ/ and verify/. Two Opus reviews and a verification review; all findings fixed or recorded.

## Harvest
- [x] decision: one worker job lights and meshes a chunk into fixed pages the GPU mirrors → D-F63WDL4UOI764WSK
- [x] decision: mork-core optimised in every profile → D-UMDLUXUBCEDIXSMV
- [x] decision: content variants name only what they change → D-VAPE6NASTUK2KL6Y
- [x] decision: the shipped view is 6 chunks until slice 7 — the owner's call, on the terrain-split sheet (shipped-view)
- [x] learning: terrain cost on rob1 is vertex invocations; culling pays it → L-GD2FKL5WRNUN7H5R
- [x] learning: completions per pump tie intake to frame rate → L-EOVEURXNV3KQTXUJ
- [x] learning: a chunk averages 2.7 pages at r=9 — folded into the cull-by-chunk backlog
- [x] backlog: the 9-chunk view, cull by chunk, staging size, mesh retry, worker scratch, GPU never-darker check, crowd camera, profile-coupled test bound, cave fog, view centred on the eye, free-fly camera → recorded; actors pump at 300 noted on B-3NBAIFL3WAMWLEHR
- [x] backlog: frame reports name their render path — done by the stamp; B-HCCBSYAHGOLNOGEA dropped
- [x] process: the coder's diagnosis (empty slots) read the cost wrongly; the reviewer's scratch mesh of the real seed found it. A cost diagnosis gets a measurement of the claimed cause before it shapes the plan
- [x] perf: done — frustum culling (29 → 9.5 ms at 9 chunks), the 6-chunk view at 4.35 ms of 7 holding 60 Hz on rob1, a client pump that allocates nothing while meshing, under test; every main-thread system under 3 ms in the frame run. Not done — the full view, real-quad or indexed draws, occlusion. Gaps — the 9-chunk/128 m view, cull per chunk, staging size, worker scratch, actors pump at 300 (B-3NBAIFL3WAMWLEHR), all recorded as backlog.
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 rescoped to 6a terrain-draw after the coder's reading: interest (6a2), the sky summary (6a3), the full view (7) and the flashlight (10) split off
- 2026-12-04 phase execute → finalize
