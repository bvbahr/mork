---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - 'A player''s and a mob''s box walk, land and stand, and a player''s jumps, on facets and on cut or placed blocks without sticking, sinking in or passing through: in low tunnels, at the seam between facets and blocks, at cliff edges and under roofs of rock, on the trial''s rough field and on a calm one, shown by tests that each fail with the fault they name'
  - On gentle natural ground a single block is walked up wherever it stands and two are a wall, for a player and for a mob that slides along a wall; or the owner is asked again with what was found
  - What a body does on ground past the steepness limit, going up, going down, jumping and falling onto it, follows one stated rule
  - The server's step and prediction's replay of the same input agree, over edits as well
  - What a body's step costs on facets is measured against today's on the same machine, for one player and for 256 hunters, against a limit written down before the first run, and the choices that would make it cheaper are weighed
---

# task/facet-body

## Purpose
Show that a body's box can move on facets at all, before anything else of the faceted ground is built (D-BBQJOQ6UQIO44Q34).

## Scope
In:
- the shape a body meets: a voxel's part of the field where it is unmarked, a whole cube or nothing where it is marked (D-BBQJOQ6UQIO44Q34)
- walking, landing, standing, jumping and stepping up on it, for a player and for a mob in the full tier, and the questions beside the step: whether a body overlaps the ground, what it rests on, what bears it
- a rule for ground past the steepness limit, and a step that counts blocks
- what it costs, and what could make it cheaper
- what a mob in the reduced tier would read to stand on the same ground, as a design; its code is slice/faceted-ground's
Out:
- anything a player of main meets: main's step on main's voxels stays as it is, bit for bit
- the generator, drawing, rays, digging, the wire and the save (slice/faceted-ground)
- a car (milestone/vehicles)

## Context & constraints
- The step is one pure function every actor and prediction's replay share, and a replay on another host has to land where the server's step did: basic f32 arithmetic in a fixed order, no host trigonometry (core/src/movement.rs, D-PEN2IMC2LDAPWBO2, D-276Z5EFVMZJ73CIW).
- The trial's field and its rules for digging and placing are on task/look-ground (core/src/look_ground), in f64 and not to be merged. Its walk follows the height under one point, so it says nothing of a box.
- task/look-study's DESIGN.md, "The ground", holds the design and what the trial left open.
- slice/tiers and slice/bashing work in the same code on main, led by mork-lead-1. This is proved on a branch beside them.
- The owner, 2026-12-23: up to 50 degrees, players and zombies alike; a single block is walked up and two are a wall; "let's also measure and see if there are choices we can make to improve performance".


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
PLAN.md's step 1: the ground, the exact sweep, and what a sweep costs on the reference machine. **Only that is approved to be built.** Two reviews upheld it, and neither upheld the rules for standing, steep ground and the counted step. Those are hypotheses, each proven or changed in the step that builds it and reviewed there as code. None of them is written before the sweep's figure is in.

Step 4 will likely go back to the owner, as the prototype met single blocks on gentle ground that hold a body.

The ground and the sweep are built, their tests hold, and the choices that make a sweep cheaper are used up. **The worst sweep is 0.283 µs, over the bound of 0.19 and clear of the stop at 0.38.** So the parent decided, with the figures (PLAN.md, step 1): on to step 2. The code's review upheld the distances and found four faults beside them, which are fixed; the reviewer looks at the fixes before step 2 starts. The bench's second timing, one walk a turn, is under 1.3 ms on every ground, so the count the decision rests on is not disproved.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
No criterion is met: nothing of the step is built. What a throwaway prototype showed of the design stands in DESIGN.md beside each claim. Its source, results and the traces of its failures are on gpc21 in `/scratch/agent1/mork/facet-body/`, and go when this task closes.

The cost limits were committed (42f7f013) before the prototype first ran, and the bound for a sweep before any bench.

**What a sweep costs** on the reference machine (rob1, performance governor, quiet), `facet_sweep::bench`, p99 in µs with the gathering in it, against 0.19 and the stop at 0.38:

| commit | rough | rough, edited | calm | calm, edited |
|---|---|---|---|---|
| 695561a6, as first built | 0.347 | 0.603 | 0.370 | 0.662 |
| be9c96e6, six choices kept (DESIGN.md's table) | 0.213 | 0.285 | 0.216 | 0.295 |
| 0210a6a3, a seventh: a gathered cell keeps its ground's planes | 0.200 | 0.268 | 0.206 | 0.279 |
| 826799f5, the code review's fixes | 0.204 | 0.270 | 0.211 | 0.283 |

At 826799f5 a pass of 256 turns of one gathering and one walk of 13 sweeps, p99 in ms, against 1.3: rough 0.821, rough edited 1.072, calm 0.837, calm edited 1.108.

The gathering alone is some 0.03 µs of each. No choice changed an answer: 645,120 sweeps for each of three seeds agree with a plain reference, and each choice's own fault fails that comparison.

**After the code's review** (8b10b023) a tetrahedron that is only touched is no longer told as the face met. Over 645,120 sweeps for each of the seeds 23, 1, 2 and 3 no distance differs from the old rule's, and 504 faces do. Timed on the reference machine since, the sweep is 1 to 2 % dearer.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: a box meets facets by exact sweeps in whole numbers, one axis at a time, on a grid of 2⁻²⁰ m, and there is no skin (once PLAN.md's step 1 holds)
- [ ] decision: a step up on natural ground counts naturally filled voxels built above or dug below it, not height, for a kind whose step_height is a voxel or more; changes D-4DJW22T654YXHX4K (once step 4 holds)
- [ ] decision: a body is borne where the way it would slide is no steeper than the limit, so a gentle gully between steep sides is ground; one question of place and ground, with no speed or tick in it, for standing, jumping and promotion alike (once step 2 holds)
- [ ] decision: a walk rises no faster than the limit, with at most 1/8 m more over any stretch, and what is steeper is a wall to who walks and a slide to who falls, with no jump from it (once step 2 holds)
- [ ] decision: natural ground met from outside of it, through what was dug away in front, is told as a cut, and what was not gathered is a face of its own, so that a caller can tell "nothing there" from "not known" (once PLAN.md's step 1 holds)
- [ ] learning: code for the rare case slows the common one even when it never runs, by where the compiler puts it: a mask for marked cells made untouched ground 7 % slower until the voxels' walk was a function of its own
- [ ] learning: a test that makes its state anew for every case cannot see what lingers in state that is used again; cells whose kept planes were not remade passed ten tests until the comparison gathered into the same ones again and again
- [ ] learning: a bench of the server by hand needs MORK_CONTENT, and in a fresh worktree on a loaded host the builds alone can use up a ten-minute limit on the suite
- [ ] learning: a linear depth in a cell cut into six tetrahedra along its diagonal is greatest, on a box clipped to one of them, at a point made of the box's own bounds, so the overlap is exact in whole numbers
- [ ] learning: a body that walks downhill has to be put down after each axis' leg; put down once a tick, it hangs a hair above the ground in the second leg and does not know what it stands on
- [ ] learning: what a sweep returns names the cell it met, which at a cell's border is not the voxel that was dug; ask a floor's level of the voxels under the feet
- [ ] learning: the highest ground under a box rises no faster than the steepest facet under it, so where all of it bears and nothing is cut the limit's own tangent is always lift enough; the converse fails, as a walk within it may have crossed a narrow steep facet
- [ ] learning: a table of walks counts nothing until success is read from what the feet touch; "at the right height" passed bodies that stood beside the block. Nor does it count approaches until contact is read from the step's own sweep and not from a probe after it
- [ ] learning: a fault put in together with another proves only the test that caught it; the fall onto one voxel stayed green with its own, as the body still overlapped the voxel where it ended
- [ ] backlog: prediction's `crowded` goes by a kind's highest speed, which leaves falls out; on facets a fall goes sideways by up to half its speed (slice/faceted-ground)
- [ ] backlog: a placed block makes the ground under it whole, which can rise into somebody's feet; the judge has to ask of every voxel an act makes whole (slice/faceted-ground)
- [ ] backlog: prediction's table keeps one voxel for each build, and an act on facets marks up to seven, to be laid over all together or not at all (slice/faceted-ground)
- [ ] backlog: the easing of a step (D-BWD3ZZNLOFHRNKOO) takes a rise above a step for a teleport; the counted step rises up to two voxels (slice/faceted-ground)
