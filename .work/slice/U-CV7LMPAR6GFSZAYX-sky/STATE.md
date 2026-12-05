---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - The server keeps versioned column heights per column as the skylight authority (D-DN5S2O3ILYK6OQWP), updated by edits on the sim thread within the tick budget, allocating nothing after freeze
  - Clients receive summaries and deltas of those heights under the protocol's versioned-state rules (D-X64KZJS6PXJEYSZI), and the replica relights and remeshes only the chunks a change touches, on workers
  - A scenario test shows a roof built above the interest volume darkening the client below it, and removing it lighting it again
  - mise run test passes in budget; the wire cost of summaries and deltas and the tick and relight cost of an edit are measured on rob1
---

# slice/sky

## Purpose
Skylight has one authority: the server's column heights, so a roof built anywhere darkens every client the same way and no client derives light the server disagrees with

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Authority: SkyStore keeps edited column tops as differences from the seed, versioned per chunk column, preallocated and counted in the block; updated in Sim::edit. The allocation test runs placing and removing an opaque block under the counter with no allocation after freeze.
- Replication: summaries and per-height deltas in version order; 12 replica unit tests (order, gap, stale, bad hash, same version other hash, refusal, vertical and sideways relight reach, moved range). Roof scenario on rob1: 8192 deltas, no refetch on a clean link; 47 refetches at 20% loss, converged.
- Scenario: a 4096-voxel roof in the chunk above the followed volume darkens the client below and its removal restores the light exactly, clean and lossy.
- rob1 (load 0.18, log in the scratchpad U-CV7LMPAR6GFSZAYX-world4.log): world 14 of 14; roof tick p99 2.6-2.7 ms, 0 missed; fresh-chunk edit tick p99 7.3 ms at 24 a tick; an edit costs 51-190 us (10-21 us over main); one edit relights 27 chunks for about 25 ms of worker time; steady 87/88 kbit/s against main's 89/86.
- Reviews: three Opus rounds; the last's high (an overflow aborting the world binary) and mediums fixed at 8c61122. Merged suite 95 s of 120.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: column heights as versioned state, refused column as open sky → D-IS7LJOMNXTXGBNBB; D-X64KZJS6PXJEYSZI notes the exception
- [x] decision: the desk's per-tick cap → D-6SOY4R5SXJMLFWWL
- [x] learning: the desk's wake-all → L-V7VXVJ6B552HKA7J
- [x] learning: a suite passes on its exit status → L-VQGD6IHT2TCLBW5R
- [x] backlog: wake only the answered editor → B-U2WTGVEDMFAGFFVG
- [x] backlog: delta batching, relight reach, cap margin → B-JSYFN2YQEJG2PN7A
- [x] commit: protocol 7 and C API 8; the chunk-at-the-surface in tests is chunk y=-1
- [x] perf: done: top_below costs what is edited, not height; desk cap 24 sized to the fresh-chunk worst case (7.3 of 8 ms p99 on rob1); own column-digest rate; relight within MAX_LIGHT; column and mesh jobs timed; edit 51-190 us, steady rate equal to main. Not done: batching deltas. Gaps: the cap's thin margin, relight growing with the view, the suite now at 95 of 120 s; all in B-JSYFN2YQEJG2PN7A, marked performance work

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-05 phase execute → finalize
