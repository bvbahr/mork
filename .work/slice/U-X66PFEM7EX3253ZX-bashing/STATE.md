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
Step 2 of PLAN.md, in work on task/bash-zombies, stacked on the unmerged straight walk (slice/tiers), after which it merges. The behaviour is built and reviewed by itself (shelf briefs/bash-zombies-review-result.md and briefs/bash-zombies-verify-result.md); the rule for which block is hit was then changed by the lead (DESIGN.md section 2, 5c45e025) and is reviewed again together with the run B256. B256 held in three unjudged runs with the wall DESIGN.md now describes, but with a hunter that lacks the shipped zombie's push between neighbours, so those figures count for nothing. That review (shelf briefs/bash-siege-review-result.md) left five points open, all in the run and two tests, none in the rule; they are in their one fix round, then a verification. B256 is then judged on the reference machine before the merge. With the owner: whether a zombie may hit the wall beside an open door (question wall-beside-a-door on the shelf's drive-calls/2026-12-24-door/door.ask.json, figures in briefs/door-wall-figures.txt and briefs/door-nearing-figures.txt); the answer is built here.

## Evidence
- Step 1, 2026-12-24 (task/bash-toughness 819c53ef): every block states its toughness or `null`, and the damage table is a module only its tests call. For criterion 3, a thousand hits at a block's threshold leave it whole. Check, analysis and the suite (2,291) passed. Reviewed by astra (shelf `briefs/bash-toughness-review-result.md`): the table is sound; one medium point, that `"toughness": [80, 4]` loads by position. It was merged with that open: the load reads its other entries so too, and the fix belongs there. The type check refuses it in this repo's content only, not in a set nobody type-checks.
- Step 2's behaviour, 2026-12-24 (task/bash-zombies 8a1dbe50, not merged): check, analysis and the suite pass (gpc21, time not judged). A zombie hits once an interval, only while blocked and hardly moving; only blocks its body needs go; its hits follow the remembered place and not a hidden player. Each of its tests was seen to fail with its rule broken (gpc21:/scratch/agent1/mork-lead-1/bash/faults.md).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
