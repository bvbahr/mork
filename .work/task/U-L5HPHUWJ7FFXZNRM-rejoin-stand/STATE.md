---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-16
success_criteria:
  - a character whose box overlaps solid voxels at its join is placed standing on its column (`core/src/movement.rs#stand`), whatever the grant, and re-enters walking
  - a server scenario's phase leaves a player in noclip inside a wall, rejoins it, and sees it standing on its column with its box clear
  - A character whose box overlaps solid voxels at its join is placed standing on its column (core/src/movement.rs#stand), whatever the grant, and re-enters walking
  - A server scenario phase leaves a player in noclip inside a wall, rejoins it, and sees it standing on its column with its box clear
---

# task/rejoin-stand

## Purpose
A character that rejoins inside blocks stands on its column instead of being held fast

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-W362CNPYXLJNOCTV A character that rejoins inside blocks stands on its column instead of being held fast

### Why
A character re-enters walking at every join (D-O6BDOCIVQ4Z5N5CU), where it was left. One left inside blocks, in noclip or built over while away, comes back walking held fast: the walk's box test finds a solid face in every direction. Noclip makes this easy to reach. Entering it in `fly_through` would break D-O6BDOCIVQ4Z5N5CU's one known mode at every join and outrun a grant withdrawn meanwhile.

### Done-when
- a character whose box overlaps solid voxels at its join is placed standing on its column (`core/src/movement.rs#stand`), whatever the grant, and re-enters walking
- a server scenario's phase leaves a player in noclip inside a wall, rejoins it, and sees it standing on its column with its box clear

### Notes
- Recommended (task/devtools-noclip, U-ORDM2HGJFZNFVCKL, owner item 2): stand it on its column at the join with `movement::stand`, keeping one known mode at every join. The owner's call (needs: owner): a lift moves the player where they did not ask to go, which the same owner judges for leaving noclip in play (D-U27KAWA2SGFCIHHV).
- Ruling (2026-12-15, stand, sheet drive-calls/2026-12-15-horde-and-backlog.ask.json): yes, a character joining inside solid blocks is stood on its column's highest clear standing place and re-enters walking; needs: owner released.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Placement: `admit` in `server/src/sim.rs` places a returning character through `actors::rejoin_state`, which keeps the left state unless its box overlaps solid voxels (`movement::overlaps_solid`, the walk's own box test), and then stands it on its column with `spawn_state_at` (`movement::stand`, search 0), keeping its yaw; it is at rest and walking as every join is. The search counts ground the whole column down (`Ground::Whole`), where a new spawn keeps the seed-top cutoff (`Ground::Seed`). A column with no place to stand leaves it as left.
- Module test `actors::tests::a_character_left_inside_blocks_rejoins_standing_on_its_column`: a clear one is unchanged, one inside a slab stands on the slab's top, clear, upright, facing as it did, and one in a column of rock from the world's bottom to its top is held as left.
- Module test `actors::tests::a_character_left_in_a_roof_over_excavated_ground_stands_on_the_floor_dug_out`: a roof at the world's top over ground dug out below the seed's top; a new spawn finds none there, the rejoin stands on the dug-out floor.
- Scenario phase `rejoin_inside_the_wall_and_stand_on_its_column` in `server/tests/scenarios/walk.rs` (no new server, so no `servers.txt` entry): the player flies into the wall in noclip, leaves, rejoins and is told walking, grounded, on the wall's top in its column with its box clear; it walks off to the near floor. With the placement stubbed out the phase fails at the player's y inside the wall.
- Merged as d346d8ce after astra's review and re-review (merge); merged suite passed (162 s of 151, host loaded, unjudged). D-O6BDOCIVQ4Z5N5CU's Consequences amended.

## Harvest
- [x] decision: D-O6BDOCIVQ4Z5N5CU's consequence (a player left in noclip inside blocks returns held fast) no longer holds; finalize amends it or records the stand at the join
- [x] perf: the join reads the box's voxels once and scans the column only when they overlap; a whole-column search through deep rock descends about a voxel a step, bounded by the world's height and made at a join only, so no gap
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-16 initialized
- 2026-12-16 phase initialize → execute
- 2026-12-16 a join inside solid blocks stands the character on its column (`rejoin_state`), with a module test and a scenario phase
- 2026-12-16 phase execute → finalize
