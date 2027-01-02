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
- The removal comes after step 2 of task/roof-shape (U-S22RWLGRTF6KGFMH; far chunks drawn from the near mesh's faces), as both change `core/src/world/mesh`; that step is on main (1abc2a63a). The looks' lead sees the design before any code.
- Saved worlds of the base set start anew, as they do with every change of the generator.
- The figures of the load scenario are not comparable across the change, so a first run on it becomes the new one to compare with.

## Next
The owner, 2027-01-02: the new ground is finished in Rust, and after it main gets only repairs, as the game is ported to Blood (milestone/blood). The brief for what merge 2b still lacks is `new-ground/merge-2b-rest.md` on the shelf.

Merge 2b is on task/load-on-facets (`a50885aed`), not reviewed, gated or merged. Three points are open before it: the horde's search is at 660 and 681 µs on the reference machine against 500 (`hordes.no_ground`); `crowd-d256-told-night-near-lit` fails there, as the client carries 0 of 254 told zombies on the new ground; and in 3 of 110 flights over a lossy line zombies that were known came back into view inside 88 m after three missed turns, in none of 36 on the old ground. What is measured and what is guessed about each is in `handoff/2027-01-01-core-to-agent1.md` on the shelf.

Merge 2b is the load scenario on `new-ground`, as section 6 of the design (`new-ground/base-on-facets.md` on the shelf) lists it, with `desk.spawns` judged and a failing desk spawn on the same tick as a return into walls, the whole tick within its 8 ms. It also shows what merge 2a's list saves: the burst's answers on the new ground, and the cost of the walk before and after on the reference machine. The builders ask by `stands_in_faceted` there, as the server does (astra on 2a). `server/tests/support/world.rs` is changed by task/shorter-scenario too: one after the other. Then pictures, demos and windows; the base set; the removal. Before merge 4 the owner answers four things on a sheet (`new-ground/changeover/changeover.ask.json` on the shelf, handed out 2026-12-31): a new game's start hour, where a new player stands, that worlds saved on the old ground can't be opened, and where a returning player stands whose own column has no clear place: in a column near by, as the new ground does, or at the saved place, as D-O6BDOCIVQ4Z5N5CU has it.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The design (`new-ground/base-on-facets.md` on the shelf, 2026-12-30), from two trials with the base set flipped: 51 of 3,634 tests failed on either view, and the whole load scenario ran to its end once its places were moved. Reviewed (`briefs/base-on-facets-design-review-astra.md`): eight findings, all taken; what the verification of the corrections left open is in the design too (`briefs/base-on-facets-verify-astra.md`).
- Merge 1, the guards, is on main (d12371a39, 2026-12-30): the old generator refuses a faceted world, content that is stepped and faceted is refused, tests of the old ground take the set `test`, the base map's places are named and held in content, and a picture of nothing fails. Reviewed by astra and verified at 902690bc2; the one commit after it stages the set `test` for the Windows package. CI 52821047250 passed on Linux and Windows; the suite took 144 of 158 s on deb19 with 3,652 tests; the eight picture runs that software drawing couldn't finish on the build host passed at full size on the reference machine.
- Merge 1b, the search for a place (branch task/spawn-search, 2026-12-31; design `new-ground/spawn-search.md` on the shelf, with the figures as built): the voxels are asked before the facets. deb19, main against the branch: a zombie's failing search 17.8 and 0.29 ms, a newcomer with all eight seats walled 250 and 2.47 (limit 4), who comes back into a stack 1,628 and 1.20 (limit 2), the dearest return found 3,211 and 1.98. The same places: 1,440 drawn searches with each of two seeds, none differs from the facets alone. The first build missed the limit for who comes back (3.83 ms), as the trial behind the design had left out the look at the column tops; each column's top is now kept for the length of a search. Reviewed by astra (`briefs/spawn-search-code-review-astra.md`): may merge, two gaps in the tests, closed after it. Not shown: the whole tick on the reference machine, which merge 2 measures.
- Merge 2a, the list of chunks with edits waiting (branch task/edit-list, 2026-12-31): a walk visits the chunks listed and not all held, in the same order; compared with the walk over all after each step of 120 drawn runs of 120 steps. The test's builders ask who stands in a place by each actor's own box. Reviewed by astra (`new-ground/edit-list-review-astra.md` on the shelf): may merge, one low finding, which merge 2b takes. Not shown yet: what it saves in a burst on the new ground, which merge 2b measures.
- Merge 2a is on main (5b09b597d, 2026-12-31): CI 52956823369 passed on Linux and Windows; the suite took 150 of 158 s on deb19; the whole load scenario passed on the reference machine (20261231T115939Z-scenarios): the tick 4.35 of 8 ms at p99, the bursts 495 of 500, 514 of 530 and 635 of 650 kbit/s, the dearest system 2.47 of 3 ms. 106 figures of 2,875 were worse than the anchor, 90 and 92 in the two runs before; the largest outside the spread of the six runs before is the sensing in p256's control, 1.08 ms at p99 against 0.76 to 0.85. The crowd stood otherwise in that run; the cause isn't proven, and no limit judges it.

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
