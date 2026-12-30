---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-30
success_criteria:
  - The base set, and the demos and measured sets made from it, have the new ground, and a player who starts the game as it ships stands on it
  - 'Nothing on main derives a slope from neighbouring blocks: the ramps'' cap, each material''s ramp length and what only such slopes use in the quad are gone, with the decisions that hold them; the slants of roofs and the light checks of natural ground share the rest and keep it'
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
Six merges, one after the other, as section 7 of the design (`new-ground/base-on-facets.md` on the shelf) has them: guards; the search for a spawn; the load scenario on `new-ground`; pictures, demos and windows; the base set; the removal, which waits for step 2 of task/roof-shape. Now: merge 1 (`briefs/base-on-facets-merge1-coder.md`). Then merge 1b: a spawn that finds no place costs 57 to 69 ms of a tick on facets, on main today where a set has the new ground; its search gets a limit a tick and goes on in the next. Merge 2 begins with a finding of the trial: clients fall behind where many edit at once (the cause is open: profile it on both grounds). Before merge 4 the owner is asked three things on a sheet: a new game's start hour, where a new player stands, and that worlds saved on the old ground can't be opened.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The design (`new-ground/base-on-facets.md` on the shelf, 2026-12-30), from two trials with the base set flipped: 51 of 3,634 tests failed on either view, and the whole load scenario ran to its end once its places were moved. Reviewed (`briefs/base-on-facets-design-review-astra.md`): eight findings, all taken; what the verification of the corrections left open is in the design too (`briefs/base-on-facets-verify-astra.md`).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
