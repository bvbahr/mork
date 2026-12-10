---
phase: initialize
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - the C API feeds each actors frame to the light slots (bodies from the habitus, eyes, item lights only through ItemsContent::wielded_light) and exposes mork_core_light_slots, mork_core_light_slots_taken, MorkLightSlots and each actor row's actor light, read back by a C API test with their bounds
  - the client mirrors the slots to the GPU through a staging buffer, copying changed slots only, and its terrain and actor shaders combine carried lights with the sky and block light channel by channel; the CPU never-darker test over fine and coarse faces and actors' bodies passes; by day a glowstick adds light only where brighter than the sky; actors in a cave are as dark as the cave
  - no heap across steady pumps while carriers move, nor across a load, a release and the workers' completions
  - shots by night with and without the glowstick, an actor in the cave among them, linked through dert; PLAN §3's perf line measured on the reference machine; CI green on both jobs
---

# task/glow-draw

## Purpose
Night task 3's second half (slice/night PLAN §3, split from task/glow U-5DWCWPASYBQVMSTS at its step 2): the light slots the core fills reach the client, which draws terrain and actors lit by carried lights.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
Waits for task/glow (the core half) to merge; start from main then. The owner's calls on own-light-lag and slotless-default are on drive-calls/2026-12-10-glow (dert shelf).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-10 initialized
