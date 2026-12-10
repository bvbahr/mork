---
phase: execute
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - the client mirrors the light slots to the GPU through a staging buffer, copying changed slots only, and its terrain and actor shaders combine carried lights with the sky and block light channel by channel, adding no vector varying to terrain's fragment stage (L-Q3SNOLQFDSZW5XB5)
  - the CPU never-darker test over fine and coarse faces and actors' bodies passes; by day a glowstick adds light only where brighter than the sky; actors in a cave are as dark as the cave
  - no heap across steady pumps while carriers move, nor across a load, a release and the workers' completions
  - shots by night with and without the glowstick, an actor in a cave among them, linked through dert; PLAN §3's perf line measured on the reference machine, interleaved with main (L-OKVYIDJNZLCOUX5O), the light jobs' worker share with carriers walking among it; CI green on both jobs
---

# task/glow-shade

## Purpose
Night task 3's drawing (slice/night PLAN §3): split from task/glow-draw U-RPLKHXZCGF4SVGVI at its criterion 2, as that unit stopped at the C API over the light slots. The client draws terrain and actors lit by the carried lights the core fills.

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

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
