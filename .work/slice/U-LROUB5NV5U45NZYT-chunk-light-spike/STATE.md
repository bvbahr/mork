---
phase: finalize
parent: U-SRAXZKE7Q7EQXJKP
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - Relight, remesh and streaming costs for 16 and 32 cubed chunks are measured on this machine and on turd1 by one bench task, and the chunk size is chosen and recorded
  - Skylight in cubic chunks stays correct after an edit above the client's interest volume, and the mechanism (replicated column data or another) is recorded
  - A sim light model in the core answers how lit a point is, for server perception, and rendering never shows a point darker than the sim says
  - Night is pitch black without light, moonlit blue under open sky, and one shadow-casting flashlight has its frame cost measured on turd1
  - The bench and its tests fit the lean-cycle budget and run from mise tasks
---

# slice/chunk-light-spike

## Purpose
Choose the chunk size and the lighting model together, by measurement: relight, remesh and streaming costs for 16 and 32 cubed chunks, skylight across cubic chunks including edits above the client's interest volume, a sim light model the server can use for perception, and one shadow-casting flashlight. Throwaway code on branch spike/chunk-light; only decisions and learnings return.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
Owner runs mise run setup and mise run frames on turd1 (X11/GL dev headers needed) and drops the TSV; then finalize: record the skylight and rendering decisions

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 1 (spike/chunk-light a51248a), this machine: edit remesh p50/p99 0.12/0.48 ms at 16 vs 0.74/2.7 ms at 32; light per streamed chunk 32 vs 182 us; interest pool at r=32 m 3.9 vs 5.1 MiB; relight after any single edit under 0.2 ms p99 on both; sim light_at 0.12 us, with a flashlight cone 0.83 us. Turd1 numbers pending (mise run bench writes a TSV that compares across hosts)
- Skylight: a versioned per-column height summary, edited only by the authority and applied by replicas, about 1 B per voxel column on the wire, a 5-6 B delta per change; a roof 640 voxels above a client's 3-cubed box darkens it and its removal restores light bit for bit (tested). 11 tests incl. random edits and random streaming order equal light from scratch; test run 4.3 s, clean build 2.4 s
- turd1 (chunk-light-turd1-20261204T045417.tsv in this folder): about 10-15 % slower than this machine, same shape. Edit remesh p50/p99 at 16: 0.12-0.14/0.5-0.8 ms, glowstick 0.6/1.2 ms, far roof 0.28/1.4 ms; at 32: 0.85-1.05/3.2-4.2 ms, glowstick 2.2/7.9 ms, far roof 2.5/7.3 ms. Relight under 0.11 ms p99 on both; sim light_at 0.15 us, with a flashlight 0.95 us
- Step 2 (spike/chunk-light b6805a8): sokol client draws all chunks in 1 draw (2 with the flashlight) from paged shared storage, camera-relative with integer chunk offsets. Day, moonlit-blue night, pitch-black caves, glowstick, and a shadow-mapped flashlight render. mise run check compares every pixel's light level with the sim's perceived light at the same point: 0 darker pixels in 7 scenes (62k-223k samples each), and the check catches injected faults (26,818 darker pixels without the flashlight's rounding, 21 at shadow edges without the lit-leaning filter). The roof 640 voxels up darkens the ground. GPU numbers here are software GL; turd1 frames pending. Test 26 s, clean build 8.1 s, one C file 1.5 s
- turd1 Iris Xe (Mesa 25.0.7), window run: gpu camera pass p50/p99 7.6/16.2 ms, shadow 0.44 ms, remesh 3.0 ms p50, cull 0.43 ms, ~480 chunks and ~0.98M quads drawn; wall pinned at 16.67 ms by the compositor's vsync, so wall and submit are not the work's.
- turd1 Iris Xe headless (frames-turd1-20261204T123402.tsv): wall p50/p99 1.47/7.0 ms; gpu camera 1.29/4.9 ms; shadow 0.12/0.17 ms; remesh 0/3.1 ms; cull 0.22/0.51 ms; ~570 chunks, 1.23M quads. The window run's GPU times (camera 7.6 ms) were inflated by the compositor, not the work.
- RTX 3080 Ti headless through EGL (llvmpipe before): gpu camera pass p50/p99 0.34/0.50 ms (158/327 ms), shadow 0.07/0.14 ms (5.6/18.6 ms); on a quiet host wall 0.55/7.7 ms, camera 0.09/0.11 ms; check 0 darker pixels in every scene; shots match llvmpipe's to rounding.
- rob1 reference (i7-6820HQ, Radeon HD 8890M radeonsi, headless; frames-rob1-20261204T125300.tsv, bench-rob1-20261204T125308.tsv): check 0 darker in all 7 scenes; wall p50/p99 7.3/8.8 ms; gpu camera 6.4/7.6 ms, shadow 1.1/1.2 ms; remesh 0.95/3.3 ms; cull 0.57/1.2 ms; ~570 chunks, 1.21M quads; tests 1.1 + 5.5 s.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: chunk edge 16 and the vertical range → D-BRJGP6EVDI7UABQI; skylight, sim light and never-darker → D-DN5S2O3ILYK6OQWP; paged single-draw terrain → D-ZS43UVPNS5JBWJAV
- [x] backlog: chunk unloading in core and GPU pools, and occlusion culling (a cave view still draws 455 chunks) → B-32BZUWP7VQ3M5PNZ
- [x] perf: done: relight, remesh and streaming at 16³ vs 32³ here and on turd1; frames headless on the RTX 3080 Ti, turd1's Iris Xe and rob1's Radeon (camera pass p50 0.09 / 1.29 / 6.4 ms). Not done: unloading, occlusion culling, coarser far meshes, worker remeshing. Gaps: rob1's camera pass 6.4 ms for 1.2M quads → B-32BZUWP7VQ3M5PNZ; remesh p99 ~3.3 ms on the main thread → B-H3LI5JQDJXQXSKY3; the earlier ~3 ms unexplained wall was host load (0.55 ms p50 on a quiet host), accepted; streaming work per frame varies with timing budgets, accepted for a spike.
- [x] backlog: frames reports should name their render path (headless EGL, window, Xvfb) in the header, as the actor spike's do → B-HCCBSYAHGOLNOGEA
- [x] learning (→ L-HIBYQSNT77ESV437): a display-less Linux host renders on its GPU through an EGL device display (EGL_EXT_platform_device) with a surfaceless core context; glvnd's libGL dispatches to it, so a sokol GL client swaps only its environment and swapchain, and Xvfb's llvmpipe is a fallback, not the way. Measurements run headless even with a display, since a compositor paces and inflates a window's GPU times.

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 phase execute → finalize
