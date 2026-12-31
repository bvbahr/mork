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
- The removal came after step 2 of task/roof-shape (U-S22RWLGRTF6KGFMH; far chunks drawn from the near mesh's faces), as both change `core/src/world/mesh`; that step is on main (1abc2a63a). The looks' lead sees the design before any code.
- Saved worlds of the base set start anew, as they do with every change of the generator.
- The figures of the load scenario are not comparable across the change, so a first run on it becomes the new one to compare with.

## Next
Six merges, one after the other, as section 7 of the design (`new-ground/base-on-facets.md` on the shelf) has them, and the spawn search as 1b between the first two. The guards and the spawn search are on main. Merge 2 is in two parts. 2a, now (branch task/edit-list): on faceted ground each rebase, own step and aim of a client walks all the chunks it holds while one edit waits anywhere, so clients fall behind where many build at once (`new-ground/edit-burst.md` on the shelf); a list of the chunks with edits waiting mends it. With it goes the scenario's builder, which asks who stands in a place by each actor's own box, and a shorter `the_search_answers_as_the_facets_alone_do`. 2b: the load scenario on `new-ground`. It also has `desk.spawns` judged, and a failing desk spawn on the same tick as a return into walls, the whole tick within its 8 ms. `server/tests/support/world.rs` is changed by task/shorter-scenario too: one after the other. Then pictures, demos and windows; the base set; the removal, whose wait for step 2 of task/roof-shape is over. Before merge 4 the owner is asked three things on a sheet: a new game's start hour, where a new player stands, and that worlds saved on the old ground can't be opened.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The design (`new-ground/base-on-facets.md` on the shelf, 2026-12-30), from two trials with the base set flipped: 51 of 3,634 tests failed on either view, and the whole load scenario ran to its end once its places were moved. Reviewed (`briefs/base-on-facets-design-review-astra.md`): eight findings, all taken; what the verification of the corrections left open is in the design too (`briefs/base-on-facets-verify-astra.md`).
- Merge 1, the guards, is on main (d12371a39, 2026-12-30): the old generator refuses a faceted world, content that is stepped and faceted is refused, tests of the old ground take the set `test`, the base map's places are named and held in content, and a picture of nothing fails. Reviewed by astra and verified at 902690bc2; the one commit after it stages the set `test` for the Windows package. CI 52821047250 passed on Linux and Windows; the suite took 144 of 158 s on deb19 with 3,652 tests; the eight picture runs that software drawing couldn't finish on the build host passed at full size on the reference machine.
- Merge 1b, the search for a place (branch task/spawn-search, 2026-12-31; design `new-ground/spawn-search.md` on the shelf, with the figures as built): the voxels are asked before the facets. deb19, main against the branch: a zombie's failing search 17.8 and 0.29 ms, a newcomer with all eight seats walled 250 and 2.47 (limit 4), who comes back into a stack 1,628 and 1.20 (limit 2), the dearest return found 3,211 and 1.98. The same places: 1,440 drawn searches with each of two seeds, none differs from the facets alone. The first build missed the limit for who comes back (3.83 ms), as the trial behind the design had left out the look at the column tops; each column's top is now kept for the length of a search. Reviewed by astra (`briefs/spawn-search-code-review-astra.md`): may merge, two gaps in the tests, closed after it. Not shown: the whole tick on the reference machine, which merge 2 measures.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: the suite on the measuring host takes about a third longer beside a benchmark that draws, of which the check of others' CPU shows little (9 % where 7 are allowed): the built-in graphics chip shares cache and memory with the processor. Look at its clock, and take `/run/lock/campaign-bench-agent1.lock` too
- [ ] learning: `suite-measure.sh` ends 4 when its output can't be written, as in a background task's log, though the suite itself passed: send it to a file
- [ ] backlog: the measuring host's check for a quiet host asks for the graphics chip's clock as well as the CPU
- [ ] learning: figures of a trial that changed behaviour don't carry over to a design that drops the change: the trial of the spawn search skipped the look at the column tops, and the build that kept it took 2.2 to 2.5 times as long
- [ ] backlog: the search for a place joins each row of voxel columns once for all places beside each other, if a body near 4 m wide is ever made: the widest one content may have takes 6.0 ms to come back
