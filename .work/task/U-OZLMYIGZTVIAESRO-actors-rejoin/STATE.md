---
phase: execute
parent: U-GDMOOBYYAQMSTGHX
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - 'A window that leaves a server and joins one with more player slots, with fewer, or with other actor content plays on, draws that server''s kinds, and reads and writes within its arrays: a test for each, under the sanitizer'
  - The client's allowance counts the actors' memory of the session it joins, once
  - A rejoin to the same server remakes nothing
---

# task/actors-rejoin

## Purpose
A player who leaves a server and joins another in the same window sees its actors rightly, whatever its slots and content.

## Scope
In: the actors' renderer over a rejoin, its arrays, meshes and palette, the plan that counts them, and the window check of their bytes.
Out: how actors are drawn, and the renderer's own cost.

## Context & constraints
- Found by the review of task/renderer-allowance (2026-12-23, briefs/renderer-allowance-review-result.md on the shelf); main has both faults. A join with other content and equal slots keeps the first content's meshes, and can read past a palette row; a join with other slots quits the window.
- The renderer is made once, before the first session; the terrain store is made for each session and is the pattern to follow.
- Cut from task/renderer-allowance, so it merges after it.


## Next
A coder works on task/actors-rejoin; then its review, and its merge after task/renderer-allowance.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
