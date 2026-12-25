---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-25
success_criteria:
  - 'Thirty-two straight hunters of zombie_1''s spacing round one player on open flat ground, the player standing and walking to and fro, keep the spacing the owner adopted for the pack: no pair nearer than 0.5 m on more than a tenth of its ticks once they have arrived. The same course fails on today''s reading of at most eight others in a fixed order.'
  - What a hunter reads stays bounded by content, and the pursuit of 256 keeps its tick p99 within 8 ms on the reference machine.
  - The pack's courses, the door's 8 s for the last of eight among them, still pass.
  - The pursuit of 256 is dumped before and after on the same commit but for this change, and the share of hunters with another within 0.25 m and the largest pile are recorded for each site.
---

# task/crowd-spacing

## Purpose
A horde has to look like a horde. In a crowd round a player dozens of zombies stand on one spot today and look like one, though the pack is meant to keep half a metre apart on open ground (D-RKBGQLEFAYO4LGIZ).

## Scope
In: what a spaced hunter reads of the others near it, its content number, the course that grades a crowd.
Out: hard collision between actors (call 9), the push's shape and weight unless the course shows the reading is not enough, spacing at a door (D-RKBGQLEFAYO4LGIZ).

## Context & constraints
- The likely cause, to be proved first: a hunter reads at most eight others (`separation_candidates`), its nine buckets always in the same order from the north-west and each from the same end. At its spacing a crowd has some 23 hunters in those nine cells of 0.75 m, so eight do not cover even a well-spaced one, and in a pile all read the same eight and are pushed the same way.
- The owner's spacing course runs eight hunters, so each reads all the others, and it cannot see this.
- Fixed order by actor id and cell, no allocation after start, and a bounded number of reads stay (D-276Z5EFVMZJ73CIW, D-PSG42SGCEEZ762OS).
- The number of zombies stopped by new walls in the pursuit of 256 depends on this, so the owner's question on it waits for this change.

## Next
The worker on task/crowd-spacing (from task/straight-walk 9a3ffd6a4) writes the course of thirty-two, shows it fails for the reason given in Context, and mends what a hunter reads. It merges after the straight walk.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Before the change, the pursuit of 256 at 9a3ffd6a4 (places dumped each tick on the build host): the largest pile of each of five runs is 50, 42, 35, 47 and 38 hunters within 0.25 m of one. In three of the runs, sampled every five seconds, 6 % to 81 % of a site's 64 hunters have another within 0.25 m.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
