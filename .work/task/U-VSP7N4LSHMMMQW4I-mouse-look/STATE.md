---
phase: execute
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - In a play run the window client looks with the mouse under pointer lock, the OS cursor hidden while locked; a key or focus loss frees the pointer for the UI
  - Sensitivity (and invert, if any) is a content value in the client's controls, bounds-checked
  - The look applies through the same path the arrow keys use, with no per-frame allocation; a test covers the mouse-delta to look mapping
  - check, the suite and CI green; the owner judges the feel on the demo
---

# task/mouse-look

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-LUQI7LBVWEMFIXB5 Mouse look with pointer lock in the window client

### Why
The owner, in the LAN demo: looking is arrow keys only and the OS cursor stays visible; play wants mouse look.

### Notes
Pointer lock, a sensitivity setting; the owner judges the feel.


## Next
Owner asked for it soon (chat, 2026-12-10): starts in the next free coder slot, ahead of deploy-bundle-identity's fixes.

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
