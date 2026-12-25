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
The one fix round mends the course (a player that walks as a player can, arrival observed), then the review looks at those fixes only. If the walking half is still over 0.10 on a real walk, the bound is the owner's: they judge it as they play the crowd, with the figures beside it. It merges after the straight walk.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Before the change, the pursuit of 256 at 9a3ffd6a4 (places dumped each tick on the build host): the largest pile of each of five runs is 50, 42, 35, 47 and 38 hunters within 0.25 m of one. In three of the runs, sampled every five seconds, 6 % to 81 % of a site's 64 hunters have another within 0.25 m.
- After it, three such runs at bfa965ab9 on the same host: the largest pile is 6, 10 and 7 hunters (the median over the ticks 3 to 4, before 19 to 28), and a group of four or more lasts at most 1.3 s (before 7 to 11 s). The mean share of a site's hunters with another within 0.25 m, by site, before and after: 27 to 46 % and 6 to 11 %; 62 to 73 % and 32 to 35 % (broken ground with ledges); 50 to 61 % and 11 to 13 %; 35 to 55 % and 7 to 11 %. Candidates read a tick rise from 1,844 to 1,916 to 3,428 to 3,696, and the tick's CPU does not change beyond this host's noise. The new walls stop 26, 22 and 29 hunters.
- The second criterion holds: the pursuit of 256 alone on the reference machine at 22a3b14f3 has a tick CPU p99 of 4,415 µs of 8,000 (4,095 at 9a3ffd6a4 without the change), p95 4,287, no missed tick, 0.1 % of the CPU to others; 3,370 candidates read a tick. No check failed; the new walls stopped 43 hunters (22, 0, 2, 19 by site) and buried 1.
- The review of 22a3b14f3 (shelf, briefs/crowd-spacing-review-result.md) finds the rule sound and two faults in the walking course: its player turns from 5 to -5 m/s in one tick, which no player can, and arrival is taken from the clock. The walking figures below are of that course.
- bfa965ab9: a hunter reads its own bucket first, from the one after it round, and at most 24 others in place of 8. The suite passes on it. Thirty-two round a player on flat ground (32b1da28d), the worst pair's share of ticks nearer than 0.5 m, of 0.10: standing 0.445 before and 0.000 after; walking 0.143 before and 0.103 after, so the walking half of the first criterion is NOT met. With the ring turned four other ways it is 0.080 to 0.110. More reading changes nothing there; a push of weight 6 gives 0.100 and 8 gives 0.047, and changes how the zombie moves.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: a hunter that reads fewer others than stand around it lets a crowd fall onto one spot, since all in a pile read the same ones and are pushed the same way; a course of eight cannot see it
- [ ] backlog: at ledges a third of a crowd still stands within 0.25 m of another after the change (site 1 of the pursuit of 256)
- [ ] learning: a course that writes the player's place instead of walking it grades a pursuit no player can cause
