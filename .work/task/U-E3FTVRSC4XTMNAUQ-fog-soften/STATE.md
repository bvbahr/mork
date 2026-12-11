---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The last stretch of the fog blends to the sky regardless of sky light, and cave fog's darkening holds nearer in
  - Before and after horizon shots from the frame run's horizon view, and the owner's marked view, set side by side for the owner's look
  - The cost on the reference machine's terrain step stays inside its share, judged or argued from the shader change
  - Check and the suite pass
---

# task/fog-soften

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-RSW46TYFXK223ED2 Soften cave fog to the sky at the view's far end

### Why
The owner, on the terrain-cull sheet's fog-horizon question (2026-12-11): soften. Cave fog darkened by sky light (task/cave-fog, U-FCCEKJST2FFYWIZF) leaves partly sheltered terrain at the shipped fog's far end (80-128 m) a few levels darker than the sky, so it shows a high-contrast edge where the view ends instead of melting into the sky. The owner's words: "a soften here is needed because of the high contrast seen as marked in the screen cap".

### Notes
- The owner's marked screen cap: drive-calls/2026-12-11-terrain-cull/owner-marked.png on the shelf (a tree crown and far slivers standing out from the fog); the sheet's horizon-before/after/changed shots beside it, 930 pixels changed in the frame run's horizon shot.
- The sheet's option: let the last stretch of fog blend to the sky regardless of sky light. Cave fog's darkening stays as the owner picked it (darken) nearer in.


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
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
