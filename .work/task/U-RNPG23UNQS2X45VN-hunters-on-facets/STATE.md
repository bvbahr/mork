---
phase: finalize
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
-

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 2026-12-27, 493a9f118: check and analysis pass, 2353 tests of core and server. Ticked hunters walk through a door from the side and over a low threshold, and strike a bank and a sliver; each test fails without its rule. In a siege with nothing put back 35 hunters get through the bank and 29 through the sliver in 3000 ticks, 1 and 0 before; doors and walls are as before.
- 2026-12-27, reference machine, two valid runs each in turn (hunters-siege-rob1.txt on the shelf), 256 hunters at walls, doors and banks on made ground: the mobs' part of a tick 4.08 and 4.07 ms at the median and 4.75 and 4.84 at p99, against 3.39 and 3.41, 4.03 and 4.93 before; the whole tick may take 8.
- 2026-12-27, 4ac556e4e: check and analysis pass, 2389 tests of core and server. Of 48 hunters a scene, 40, 48, 40, 40, 35 and 28 get through walls, doors and banks in 3000 ticks; 29 at the sliver before the fix round.
- 2891b7259, 2026-12-27, merged with the far zombies' turns and the slanted roofs: 2446 tests of core and server, check and analysis pass.
- The fourth criterion, 2026-12-30, on main at d8aeb9d69. **The old ground: met, but for one later rule.** The floor's hunters ran on the old ground, on deb19, with the code from before this work (cb75fda32) and with main's, both with the same old zombie. With main's code looking for a door on every tick, all 16 worlds of straight hunters are the same to the last digit, and so is the world of the routed ones. As main is, a hunter that looked in vain looks again on the third tick (D-DZZWMVBHMRZHNK2Z, a later unit's rule, for both grounds): 1 of the 16 is the same, and the means move from 45.25 to 45.26 hunters at a player, 12.85 to 12.89 blocked and 0.65 to 0.70 stuck in the open. Routed hunters stay the same with that rule too. **The siege: met.** 256 hunters at steep ground in a wood, the dearest siege measured, take 7.03 and 7.09 ms at p99 of the tick's 8 on the reference machine (new-ground/timing/siege-wood-logs/mended on the shelf), and the load scenario's worst tick is 4.35 at p99.
- Criteria 1 to 3 stand as shown above; the third by `a_kind_with_navigation_is_refused_by_name_on_faceted_ground` in server/src/server.rs. On main since d8aeb9d69, with the new ground.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog (recorded with the other small leftovers of zombies on the new ground): a hunter that slides along a wall right after a jump is judged by its wish until it gets on, so it may swing at the wall too soon
- [x] backlog (recorded with the other small leftovers of zombies on the new ground): the core's `Walker::clears` says yes to a jump on any leaning face
