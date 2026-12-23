---
created: 2026-12-23
needs: owner
---

# B-WZTPHG4NU3XVWWA3 A body near a player with a block laid in it walks or falls out of the block

## Why
A step stops a body only at the faces it newly enters, so one that already overlaps a solid voxel goes through it: the coder of slice/tiers saw a full-tier mob with a block laid in it fall some 3 m through it, and another walk out of it sideways. The owner was told on 2026-12-23 that a near zombie is stuck there today, and answered that a far one be stuck until dug out on that footing (sheet reduced-tier/far-zombies, block-in-body). So near and far mobs differ, and a mob can pass a wall that an admin builds over it.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- core/src/movement.rs (`slide_stopped_by`, shared by players and mobs). Only the desk can lay a block in a body: a player's build is refused there.
- The owner's call: near ones stuck as far ones are, or far ones let out as near ones are. Players share the step, so a change there touches prediction.
- A mob already in a block as it goes from the full tier to the reduced one in the air falls on, as in the full tier.
- Seen by a probe at e1195fcf (task/tiers-walk) that was not kept.
- held: the owner says whether a block laid in a near body holds it
- Asked on the sheet drive-calls/2026-12-23-walk-and-bash (block-in-near-zombie).
