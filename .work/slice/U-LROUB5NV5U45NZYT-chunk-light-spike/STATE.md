---
phase: execute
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
Step 2: sokol client rendering (camera-relative chunk meshes, block and sky light, moonlit night, shadow-mapped flashlight, per-stage frame times); owner runs mise run bench on turd1

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 1 (spike/chunk-light a51248a), this machine: edit remesh p50/p99 0.12/0.48 ms at 16 vs 0.74/2.7 ms at 32; light per streamed chunk 32 vs 182 us; interest pool at r=32 m 3.9 vs 5.1 MiB; relight after any single edit under 0.2 ms p99 on both; sim light_at 0.12 us, with a flashlight cone 0.83 us. Turd1 numbers pending (mise run bench writes a TSV that compares across hosts)
- Skylight: a versioned per-column height summary, edited only by the authority and applied by replicas, about 1 B per voxel column on the wire, a 5-6 B delta per change; a roof 640 voxels above a client's 3-cubed box darkens it and its removal restores light bit for bit (tested). 11 tests incl. random edits and random streaming order equal light from scratch; test run 4.3 s, clean build 2.4 s
- turd1 (chunk-light-turd1-20261204T045417.tsv in this folder): about 10-15 % slower than this machine, same shape. Edit remesh p50/p99 at 16: 0.12-0.14/0.5-0.8 ms, glowstick 0.6/1.2 ms, far roof 0.28/1.4 ms; at 32: 0.85-1.05/3.2-4.2 ms, glowstick 2.2/7.9 ms, far roof 2.5/7.3 ms. Relight under 0.11 ms p99 on both; sim light_at 0.15 us, with a flashlight 0.95 us
- Client on this machine's RTX 3080 Ti, headless through EGL (llvmpipe before): gpu camera pass p50/p99 0.34/0.50 ms (158/327 ms), shadow pass 0.07/0.14 ms (5.6/18.6 ms), frame wall 3.8/21 ms (181/386 ms) under a host load average near 80, 0.55/7.7 ms with camera 0.09/0.11 ms and shadow 0.02 ms on a quieter host; turd1's window run was compositor-paced at 16.67 ms, so non-interactive runs go headless wherever a hardware GPU exists; check 0 darker pixels in every scene, shots match llvmpipe's to rounding

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: a display-less Linux host renders on its GPU through an EGL device display (EGL_EXT_platform_device) with a surfaceless core context; glvnd's libGL dispatches to it, so a sokol GL client needs only its environment and swapchain swapped, and Xvfb's llvmpipe is a fallback, not the way
- [ ] decision: chunk edge 16, once turd1 confirms; skylight as an authority-owned column height summary; vertical range -1024..1024 voxels

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
