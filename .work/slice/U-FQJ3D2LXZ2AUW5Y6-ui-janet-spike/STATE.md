---
phase: execute
parent: U-SRAXZKE7Q7EQXJKP
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - C + sokol + Dear ImGui (sokol's C bindings) + Janet amalgamation build from one mise task with -Wall -Wextra -Werror and ASan+UBSan, with output under /scratch/$USER/mork
  - A Janet script returns a data tree each frame that C walks into ImGui calls, and it expresses an inventory screen with a grid, nested containers, drag and drop, and tooltips; any thin imperative bindings needed are listed with the reason
  - The script reads only a read-only view model from C and acts only by emitting intents, which C logs
  - 'The safety recipe holds in the host: Janet allocates from a pool in a client-owned block; whitelist env, sandbox, watchdog interrupt, soft limit and VM reset kill and reload a runaway or memory-hungry mod with at most about one frame of hitch'
  - 'With about 200 items on turd1: script time under about 1 ms per frame, GC pauses under 1 ms with a heap of 4 MiB or less'
  - Editing the .janet file hot-reloads the screen
---

# slice/ui-janet-spike

## Purpose
Prove that Janet-authored UI on Dear ImGui is the right UI-mod approach: data trees first, safe in our host, cheap on turd1, pleasant to author. Throwaway code on branch spike/ui-janet; only decisions and learnings return.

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
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
