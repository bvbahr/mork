---
phase: execute
parent: U-3UATDDE67HY2ODG7
owner:
  - BR
  - claude
created: 2026-12-26
success_criteria:
  - A player who walks away from a horde, stays away for a minute and comes back finds as many as they left, and folded and live members add up on every tick, by tests
  - No zombie folds while a player is within the distance at which others are told plus the fold margin, and none folds into a herd that would come out again on the spot, by tests at every fold
  - On the reference machine, with 64 herds, 8 players and 504 mobs, the looks and the pass together take at most 0.1 ms at the 99th percentile when nobody folds, and at most 0.2 ms on ticks on which the most fold that can
  - The owner has left a horde on the demo server, come back and found it
---

# task/horde-fold

## Purpose
Zombies that came out of a horde stay out for good, so the actor slots fill up and no further horde can be met. With this step those left behind go back into a horde, and whoever returns finds as many as they left.

## Scope
In: the slice's PLAN, step 2: the looks once a second, where a zombie folds, the report, the cost, and README's words on it.
Out: hordes that walk (step 3); a count of looks that outlives a restart.

## Context & constraints
- The slice's DESIGN.md is what the owner approved: "Folding", "Saving", "The same every time", "The tick", "Tests".
- Starts from task/horde-come-out (U-LBVJNB4KJ6E7O6NP) before that is on main; what its last mends change comes in by a merge.
- The two limits of cost were written before any run. That of the ticks on which mobs fold is new here, set from a full look of every line for each that folds.
- The pass runs on the simulation's thread and allocates nothing (D-PSG42SGCEEZ762OS).

## Next
Written (40ab0bf3f), reviewed before its first build (no fault in what it does; six small findings in tests, bench and a comment), mended (163fcc0cd) and joined with task/horde-come-out (d44069a83). Now its turn at the compiling place, before the turn easing since it is the game's: tests, each seen to fail without its rule, checks, then the reference machine, the merge, and the owner's look.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
