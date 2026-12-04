---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - The composer runs in the shared core (D-BRIC4XEFD4VCJ7SO, D-RU4GBQ3TL5VLVQQ4) with rigs and clips in the content block and live actor tables in the session block (D-VJ4AJBXXRDPTBKNA), allocating nothing after the fill
  - Conformance against the pinned skelly-assets fixtures holds in the suite and in CI; the fixtures are built by the pipeline from the pinned reference (L-FGWD3Z5VANC4GUEC), and skelly's commit is pinned and its preparation checked early (B-3TZH7QINFNQMNZCG)
  - The windowed client draws composed humanoids as instanced rigid bones from a palette texture
  - A stamped rob1 deploy measures the composer's CPU time and the frame's GPU time with many humanoids against D-CBCY4M2MH23FPM7A
  - spike/actors is deleted once its port is merged, or the owner's spikes answer says to keep it
---

# slice/composer

## Purpose
Actors are composed and posed in the real core and drawn by the client, so slice 6's players are actors from the start

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-E4CTA5RAP3AJ5DP3 Actor core allocation against static allocation

### Why
The actor spike's core allocates its tables itself at create and load, not in a block the client owns, which departs from D-PSG42SGCEEZ762OS and D-WAITJHUJJGGWCIPM.

### Notes
Reconcile when the real core API is designed: size from the content announcement, rigs and clips in the content block, live actor tables in the session block (D-VJ4AJBXXRDPTBKNA), freeze after.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Merged as 4d20d76 (13a3db6..02a8d16); check and test pass on main, the suite 23 s of 120 s; the Windows build compiles. The composer lives in core/src/actors, its rigs in the content block keyed by content identity and its table in the session block; a counting-allocator test sees no allocation over spawn, pump and despawn and no net heap growth across a content load. Conformance against the pinned skelly-assets fixtures: worst error about 3e-12 against 1e-11, built by node from the pinned reference in the suite and in CI (cached). rob1, stamp 02a8d1684f: frame with 3 actors GPU p99 1.76 ms (upload included), gpu-actors 0.111 ms; crowd 300 unsynced gpu-actors 5.10 ms plus gpu-upload 0.12 ms against 4 ms, pump 2.94 ms against 3 ms, frame CPU 3.62 ms against 8 ms. spike/actors deleted, its records repointed at the core. Three Opus reviews, the last says merge.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: a voxel is 0.5 m, a chunk 8 m → D-IBHNQ4KHH6FS5FEP
- [x] decision: the session footprint asks the core holding the content; a content block answers only its own identity → amended D-VJ4AJBXXRDPTBKNA
- [x] decision: throughput runs go unsynced and prove it → amended D-NBONQOCRU2UWE2FN
- [x] decision: the content block holds only actor kinds until 5b — slice 5b's plan already says it builds the block; nothing to record
- [x] learning: measuring with the filling code gives exact sizes → L-26YTUI47V4LIT7B4
- [x] learning: an upload before the pass catches the vsync wait on radeonsi → amended L-BPTSVAKYFEEHHH7C
- [x] backlog: pump walks kinds × capacity → B-3NBAIFL3WAMWLEHR
- [x] backlog: no actors on D3D11 → B-6AIAUXWVSCGRCF5S
- [x] backlog: the windowed frame and crowd are not in the suite → B-ZMJ5UBTQ43G7MLIE
- [x] backlog: measured at 1920x1041, not the 720p world target → B-AZKRGORUVKFAE62N
- [x] backlog: actor GPU share unsummed, Draw description, 144 Hz margin → B-4S7BPIT7YQGKGRBW
- [x] backlog: test content copies; OtherContent's message → B-JL7IMI3R6XCKTFPP
- [x] process: running scripts outside mise exec left a stray build/ — the scripts now read MORK_BUILD through env.sh; nothing to change
- [x] perf: done — no allocation after the fill, the vsync wait kept out of every span, the upload timed inside the frame. Not done — no optimisation of the composer or the draw. Gaps — actors' GPU 5.22 ms against 4 ms at 300 (B-H4A3HQP4RZLBSDJG, horde's), pump 2.94 of 3 ms (B-3FGUTOQCAHMLI2S6, B-3NBAIFL3WAMWLEHR), measured above 720p (B-AZKRGORUVKFAE62N); shared-world draws three actors, at 0.11 ms.

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 phase execute → finalize
