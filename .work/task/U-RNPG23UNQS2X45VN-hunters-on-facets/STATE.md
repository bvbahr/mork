---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-27
success_criteria:
  - A hunter crosses a doorway with a low flat threshold without letting go of it at the mouth, and picks no door whose way along the wall its body does not fit through
  - A hunter held by a steep bank that it meets at a slant, or by a sliver whose block lies below its feet, finds that ground to strike
  - A content whose kind finds its way by the graph is refused by name on the new ground until the graph asks the facets
  - On the old ground no place, no strike and no choice of a door changes, and a full siege on the new ground stays within the actors' share on the reference machine
---

# task/hunters-on-facets

## Purpose
On the new ground a zombie that hunts gets through the doors its body fits through, tries no door it cannot reach, and strikes at what holds it back.

## Scope
In:
- how a hunter picks, holds and crosses a door on facets, and what it finds to strike there
- the refusal of kinds with navigation on this ground
Out:
- a doorway with a sill a whole block high: refused for the side step on the old ground too, so any change is the horde's
- a zombie that stands on a pit's rim and strikes from there, as on the old ground
- routes over facets

## Context & constraints
- The faults were left by the reviews of the new ground's first version (world-fixes-review.md, points 2, and merge-review.md, the first three, in new-ground on the shelf). They did not hold up the first play and are to be gone before the new ground goes to main.
- The rules of doors: D-DWQJH3EAM7R2VTTS. The horde's zombie does not route: D-4CAVBY52XNUR55NB.
- It works on a branch from task/building-plans and is merged into it by mork-looks-2, who holds that branch.

## Next
Mended (c1a876910), measured on the reference machine, and merged with the roof's step 1a (e4081cde1, 3084 tests pass). Two more ticked tests with slanted blocks are being added. Then the review by astra, whose points stand in hunters-on-facets.md among the shelf's briefs, and it goes into task/building-plans. The roof's step 1b isn't waited for; whichever of the two is merged second runs shaped_tests.rs with both in.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 2026-12-27, 493a9f118: check and analysis pass, 2353 tests of core and server. Ticked hunters walk through a door from the side and over a low threshold, and strike a bank and a sliver; each test fails without its rule. In a siege with nothing put back 35 hunters get through the bank and 29 through the sliver in 3000 ticks, 1 and 0 before; doors and walls are as before.
- 2026-12-27, reference machine, two valid runs each in turn (hunters-siege-rob1.txt on the shelf), 256 hunters at walls, doors and banks on made ground: the mobs' part of a tick 4.08 and 4.07 ms at the median and 4.75 and 4.84 at p99, against 3.39 and 3.41, 4.03 and 4.93 before; the whole tick may take 8.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
