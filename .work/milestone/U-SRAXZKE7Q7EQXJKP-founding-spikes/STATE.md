---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - A C + sokol client linking the Rust shared core through cbindgen talks to a Rust server over QUIC on loopback, builds from mise tasks on Linux and cross-builds for Windows; the findings are recorded as a decision
  - The stack spike also checks that worldgen output hashes identically on the Linux and Windows builds
  - The stack spike also proves the memory phases, namely a process block at start, a per-session block sized after the server announces content and capacities, freeze, disconnect, and rejoin with different capacities
  - Chunk size (16³ or 32³) is chosen from relight, remesh and streaming costs measured on turd1, and recorded
  - Skylight in cubic chunks (column height map plus capped flood) and one shadow-casting flashlight have frame costs measured on turd1, and the lighting model is recorded; the skylight check covers an edit above the client's interest volume (the column height map as replicated data, or another answer the spike finds)
  - 300 composed actors are drawn on turd1, with frame time and core compose time recorded, because the numbers are wanted from the start even though pathfinding and actions are what will be costly
  - A Dear ImGui inventory screen driven by embedded Janet, following the embedding recipe (pooled allocator, audited whitelist environment, sandbox, watchdog, soft limit and VM reset), is judged by the owner; its GC pauses and allocator behaviour are measured on turd1 and recorded
---

# milestone/founding-spikes

## Purpose
Settle the founding choices that need measurement before real code: the C/Rust stack seam, chunk size with lighting, and the UI approach. Spike code is thrown away; only decisions and learnings are kept.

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
- Stack spike: first criterion met (D-25NNWIRHCCKJBMSL, D-2ALCNHCOIESHETD5) except the real-Windows run, which waits for CI (owner ruling, B-62X67LUUJ2HQHUJN)
- Criteria check at finalize: (1) stack met, real Windows waits for CI by the owner's ruling (B-62X67LUUJ2HQHUJN); (2) worldgen digest identical on Linux and on Windows under wine (stack step 1); (3) memory phases process/handshake/session/frozen with zero core allocations after freeze, and rejoin with other capacities (stack step 2); (4) 16³ chosen from relight, remesh and streaming measured here and on turd1 (D-BRJGP6EVDI7UABQI); (5) skylight with the column summary, the edit above the interest volume, and the shadow-casting flashlight measured on turd1 and rob1 (D-DN5S2O3ILYK6OQWP, D-ZS43UVPNS5JBWJAV); (6) 300 composed actors drawn on turd1 (window run) and headless on rob1, frame and compose times recorded (D-BRIC4XEFD4VCJ7SO); (7) inventory screen judged by the owner, GC and allocator measured headless on rob1 (D-LA45IPBMOXEW5VSL). Where criteria say turd1, rob1 took its place as the reference (D-RT4GMB2MWNBOLGCO); turd1 supplied the chunk-light numbers and the actors' window run.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog (→ B-ILFRAXOYHAXA7BER, for the owner to file): report upstream to Janet the UBSan undefined shifts at src/core/vm.c:866-878, reachable from plain source as (blshift 1 100); and JANET_NO_THREADS being a dead flag

## Log
- 2026-12-04 initialized
- 2026-12-04 owner (BR): UI mods are Janet, not Luau ("i'm leaning janet"), confirmed once the probe showed a sandbox and memory limit are feasible
- 2026-12-04 owner (BR) accepted the review's spike changes: Linux-vs-Windows worldgen hash, memory phases, the skylight edit above the interest volume, 300 composed actors, and dropping cascaded sun shadows
- 2026-12-04 UI spike narrowed to Janet only, after the embedding probe (report: janet-embed.md beside this file; probe in /scratch/agent2/mork/janet-probe/)
- 2026-12-04 stack spike closed with D-25NNWIRHCCKJBMSL and D-2ALCNHCOIESHETD5 and amendments to D-EXHBTKQYWWCHTYMC and D-WAITJHUJJGGWCIPM; its first criterion is met except the real-Windows run, which waits for CI (owner ruling)
- 2026-12-04 owner (BR) ruled on review-1 finding 9: integer chunk coordinates plus a local offset, camera-relative rendering, horizontally unbounded and vertically bounded; the 300-actor spike draws humanoids only, in skelly's units and facing
- 2026-12-04 owner (BR) kept the live composer port (over baked GLBs first); actor-spike slice started
- 2026-12-04 phase initialize → execute
- 2026-12-04 chunk-light and actor spikes delivered: 16³ chunks, light model and terrain drawing recorded (D-DN5S2O3ILYK6OQWP, D-ZS43UVPNS5JBWJAV), composer and crowd draw recorded (D-BRIC4XEFD4VCJ7SO); code kept under spike/; rob1 is the reference machine; perf gaps in backlog, budgets after the owner settles the reference.
- 2026-12-04 phase execute → finalize
