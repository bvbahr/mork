---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - On the demo server a horde breaks through a closed brick wall to a player behind it, and you see the swings and the blocks go
  - 'A zombie bashes only when sliding brings nothing and a block is in its way. Any such block can be its target: terrain, built blocks and the top of a ladder'
  - A hit that is not above a block's threshold never damages it, however many there are
  - With 256 zombies at walls the server's tick holds 8 ms, and the busiest player's download 500 kbit/s, both on the reference machine at the performance setting
  - Broken blocks survive a restart, and no edit is lost
  - The same inputs give the same damage and the same breaks
---

# slice/bashing

## Purpose
A wall between a player and the horde breaks block by block, and the zombies come through (D-4CAVBY52XNUR55NB). Without it any closed wall stops the straight walk for good.

## Scope
In: when a zombie hits, which block, toughness in content, the damage table and breaking; above and below a player's last known place; the swing a client sees; then cracks.
Out: zombies hurting players, noise from bashing (only players make noise, D-TDBHLMSH64FG3TOK), repair, drops and rubble, collapse, bashing by zombies far from players, any change to players' digging.

## Context & constraints
- After slice/tiers: it stands on that slice's straight walk, its states and its obstruction. DESIGN.md is the design, reviewed twice by astra.
- The owner, 2026-12-18 (sheet pack-door): "we should also add that mobs bash terrain/built blocks. Any built block is a valid bash target (see deadvox for inspiration) - that is, a threshold above which a mob's attack does damage".
- The owner, 2026-12-23 (sheet drive-calls/2026-12-23-walk-and-bash): the answers at the end of DESIGN.md. The criteria are that sheet's, with "use performance, not powersave".
- The fourth criterion is the doubtful one: an early trial with an edit in every tick took 9.9 ms, on powersave. It is measured before the first breaking zombie merges, and the owner is asked if it does not fit.
- Block damage comes here from survival-loop.

## Next
Step 1 of PLAN.md is being built on task/bash-toughness: toughness in content, and the damage table as a module nothing calls yet. It needs nothing of the straight walk. Step 2 does, and waits for it (slice/tiers).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
