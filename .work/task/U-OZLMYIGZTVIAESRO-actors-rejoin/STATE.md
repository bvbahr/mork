---
phase: finalize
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
- Merged; harvested and closed.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- task/actors-rejoin 6b7a2fd0 (on task/renderer-allowance de199686): the renderer records the slots and the content identity it was made for, and is made again at the visit's actors hold when either differs. Before: other content of the same slots drew the old meshes and, with a narrower palette, read past the heap's end in actors_cull_box (ASan); another slot count quit the client. actors_scene_test.c runs the real scene and renderer over a fake core and GPU, each test failing with its fault put in. check, analysis and the suite pass, the ASan unit tests too. No window run rejoins with other content or slots, and the time a first join gains by making the renderer before it opens is not measured.
- The review's three are fixed (e4b20b25, 2cb96ebf, 1266d91a, bf262069): refused storage fails the hold, the renderer is kept only for the same load of content and slot count, the ledger is clean after the window. Each fault put back fails its test; check, analysis, the suite and the ASan unit tests pass at bf262069. A driver that refuses storage is tried only against the fake GPU.
- Verified: merge, all three closed (shelf briefs/actors-rejoin-verify-result.md).
- Merged as c2faf872 (branch 6a508000; CI 51285353843 green on linux, windows and windows-run; the named suite passed on the same tree). A frame does no more than before: the renderer is made only when a join changes the content or the slots, and what that join costs was not timed.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: a renderer can be unit-tested under ASan by linking it against stand-in sg_* functions that track live resources, which reaches GPU leaks and a failure at each make
- [x] learning: under sokol's GL a resource's VALID state says nothing of whether the driver gave it storage; whoever allocates for a session clears and reads GL's errors round it
