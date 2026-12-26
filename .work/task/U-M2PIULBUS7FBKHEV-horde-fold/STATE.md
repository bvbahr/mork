---
phase: finalize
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
Closed with the owner's answers of 2026-12-26.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criteria 1 and 2, at 1eb86b9cd (the same code as d35832a76, which has main merged in): 13 tests in server/src/sim/herds/fold_tests.rs, each seen to fail with its rule taken out. The sum holds on every tick over out, in and out again; at every fold the horde it joins lies outside every player's reach for coming out.
- On a live server of the set demo-hordes the headless client walked out, back past the start and waited 68 s: 48 came out, 48 folded into their own horde, none stayed live.
- d35832a76: check 13 s, analysis 23 s, and the counted suite run on the measuring host 136 s of 158, other processes 3.0 %.
- Criterion on cost, on the reference machine at d35832a76, 2,000 ticks a case, 99th percentile: with a full table and nobody folding 0.039 ms and with nobody to look at 0.005 ms, of 0.1 allowed; on ticks on which the most fold that can 0.045 ms, and 0.053 ms where a line is replaced, of 0.2; the cases of coming out 0.087 to 0.130 ms, of 0.5.
- The owner, 2026-12-26 (sheet drive-calls/2026-12-26-open-questions on the shelf, horde-comes-and-goes = feels-right): left a horde, came back and it seemed the same one. The last criterion holds.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf: 0.039 of 0.1 ms when nobody folds and 0.053 of 0.2 on the ticks on which the most fold, on the reference machine; no gap left
