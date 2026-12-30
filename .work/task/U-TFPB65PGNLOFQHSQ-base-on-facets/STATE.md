---
phase: initialize
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-30
success_criteria:
  - The base set, and the demos and measured sets made from it, have the new ground, and a player who starts the game as it ships stands on it
  - 'Nothing on main derives a slope from neighbouring blocks: the ramps'' cap, each material''s ramp length and the old slope''s place in the quad are gone, with the decisions that hold them'
  - Every check that ran on the old ground runs on the new, or its reason to go is written down
  - The whole load scenario on the reference machine holds its budgets on it
---

# task/base-on-facets

## Purpose
The new ground becomes the game's. It is on main since 2026-12-30 as a content set of its own, `new-ground`; whoever starts the base game still gets the old blocks and derived slopes. Review 101 found that no unit held the change over (101:4).

## Scope
In:
- the base set takes the map, the plants and the ground of `content/sets/new-ground.ts`, and the sets made from it follow: some 40 of 111 name it
- tests, demos and measured parts that lean on the old ground's shape are moved over or given laid ground
- after the last set has changed over, the slopes derived from neighbouring blocks go, with D-QZISIUP3SJF32466 and D-BS55ZLRSLFWP4UP5
Out:
- houses' finished look and the light, which come together afterwards (D-T6FSI57Y5MLYEZMS)
- the numbers of what the ground looks like: the owner has judged them

## Context & constraints
- Main stays playable at each step, and each step is a merge of its own: sets first, removal last.
- The removal waits until step 2 of task/roof-shape (U-S22RWLGRTF6KGFMH; far chunks drawn from the near mesh's faces) is on main, as both change `core/src/world/mesh`. The looks' lead sees the design before any code.
- Saved worlds of the base set start anew, as they do with every change of the generator.
- The figures of the load scenario are not comparable across the change, so a first run on it becomes the new one to compare with.

## Next
The design is being written (brief `briefs/base-on-facets-planner.md`, to be `new-ground/base-on-facets.md`, both on the shelf), from a trial that makes the base set the new ground and sees what breaks. Then a review of it, the looks' lead's word on it, and the first merge: the sets.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
