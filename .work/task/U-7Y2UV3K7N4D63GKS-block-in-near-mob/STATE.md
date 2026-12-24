---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - A mob near a player with a block laid in its body stays where it is until the block is dug out, and then goes on, as a far one does
  - 'No mob is held by ground it only touches: the hunts, the pack courses and the replay give what they gave before'
---

# task/block-in-near-mob

## Purpose
A block laid in a zombie's body near a player holds it, as it holds a far one, so an admin's wall is not walked or fallen through.

## Scope
In: the server's step of a mob in the full tier.
Out: players. The question was put about zombies, and a player's step is predicted; how a player with a block laid in them moves stays as it is.

## Context & constraints
- The owner, 2026-12-23 (sheet drive-calls/2026-12-23-walk-and-bash, block-in-near-zombie = both-stuck): "Near ones get stuck too. The same rule everywhere, and the one you chose."
- A far mob asks `overlaps_solid` (server/src/sim/reduced.rs) and stays; its test is in sim/reduced/walking.rs. So this is built on task/spacing, which holds that work.
- A kind that flies through blocks is not held.

### Origin
Promoted from backlog: B-WZTPHG4NU3XVWWA3 A body near a player with a block laid in it walks or falls out of the block

### Why
A step stops a body only at the faces it newly enters, so one that already overlaps a solid voxel goes through it: the coder of slice/tiers saw a full-tier mob with a block laid in it fall some 3 m through it, and another walk out of it sideways. The owner was told on 2026-12-23 that a near zombie is stuck there today, and answered that a far one be stuck until dug out on that footing (sheet reduced-tier/far-zombies, block-in-body). So near and far mobs differ, and a mob can pass a wall that an admin builds over it.

### Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

### Notes
- core/src/movement.rs (`slide_stopped_by`, shared by players and mobs). Only the desk can lay a block in a body: a player's build is refused there.
- The owner's call: near ones stuck as far ones are, or far ones let out as near ones are. Players share the step, so a change there touches prediction.
- A mob already in a block as it goes from the full tier to the reduced one in the air falls on, as in the full tier.
- Seen by a probe at e1195fcf (task/tiers-walk) that was not kept.
- held: the owner says whether a block laid in a near body holds it
- Asked on the sheet drive-calls/2026-12-23-walk-and-bash (block-in-near-zombie).
- The owner, 2026-12-23 (block-in-near-zombie = both-stuck): near ones get stuck too, the same rule everywhere.


## Next
Merged on main. Its cost for each tick is read on the reference machine with the next scenario-world, task/straight-walk's P256; then this closes.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Built on task/block-in-near-mob (e9bee6b1, 815bc672, from task/spacing): the server's step holds a full-tier mob whose box overlaps a solid voxel, still and told standing as the far tier does. Five tests, each seen to fail on its fault; the suite (2195 passed, 22 skipped), check and analysis pass on 815bc672. The full-tier traces of the hunts and pack courses in the module tests equal those of 96c29568, but for one test that lays a platform in a mob on purpose. A fuzz of 1.57 million steps left no body overlapping. The check costs 0.14 to 0.21 ms a tick for 256 mobs by a timing on the loaded build host, so it is to be read on the reference machine.
- The review's two findings are fixed (d04d9432): a mob handed over in the air looks for a block laid on that tick, at 16 to 36 reads and only when edited about; one dug out over nothing falls from the same tick, with no step or jump. A test for each, seen to fail before its fix. check, analysis and the suite pass (2197 passed, 22 skipped). 601cba56 and f2d88c4d do not pass the suite on their own: the squash takes the tip.
- The fix round's one verification closes both findings with nothing new (briefs/block-in-near-mob-verify-result.md on the shelf).
- Brought up to today's main through task/spacing (304bcb9d): a kind that neither sees nor hunts is held too, which no test shows. check, analysis and the suite pass (2240 passed, 22 skipped).
- On main's code of be3339ed (side commit 3ed3e87b, the same tree but for the records): check, analysis and the suite pass (2254 passed, 22 skipped), and with task/far-slide on it the counted suite takes 147 s of 158.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
