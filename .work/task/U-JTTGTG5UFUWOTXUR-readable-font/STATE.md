---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - Every text the client draws (the window overlay and the UI) is Intel One Mono, at a size the owner can read; one font and one way of drawing text
  - The font is pinned and fetched the way the repo already brings third-party files in, with its licence shipped beside it, and nothing binary is committed unless a decision allows it
  - CI green on the branch, with the drawn scenarios' shots updated and looked at
  - The owner confirms it reads well in play
---

# task/readable-font

## Purpose
The owner cannot read the client's text: the window's overlay is sokol debugtext's 8x8 KC85/3 bitmap font (client/src/window_main.c) and the UI is Dear ImGui's default bitmap font. Owner, 2026-12-09: use Intel One Mono (https://github.com/intel/intel-one-mono, SIL OFL 1.1) instead.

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
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
