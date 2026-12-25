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
awaiting: owner
awaiting_since: 2026-12-25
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
Hold: The owner says whether a horde keeps apart well enough while they walk: `crowd-on-the-move`, drive-calls/2026-12-25-crowd-play/crowd-play.ask.json on the shelf. The rule merges after task/straight-walk either way.

The one fix round is spent, and the verification (shelf, briefs/crowd-spacing-fixes-review-result.md) leaves a medium open in the walking course: a hunter that stalls outside the crowd counts as arrived once the player walks up to it. So the work is split. The rule lands with the standing course alone (d751a2eac, pushed, gates passed). The walking course waits on the branch task/crowd-walking (10885dc45), and becomes a piece of its own, with its own review, once the owner has judged the walking crowd: it must see arrival at a place the player's walk does not bring nearer, and hold at every start it claims. This unit stays open until then.

Whether the walking half is good enough is the owner's to say, on the sheet where they play the horde with task/crowd-at-rest's rule: drive-calls/2026-12-25-crowd-play/crowd-play.ask.json, `crowd-on-the-move`. `good-enough` sets the walking course's limit at a quarter of the ticks and mends the course; `keep-apart-more` leaves the tenth and asks for a better rule, in a piece of its own. In 40 walks with that rule the worst pair is over the tenth in 14, at most 0.19, never more than two pairs of a walk (briefs/crowd-at-rest-eval40.txt on the shelf). Twice the push (`separation_weight` 8) keeps them apart but fails a pack beside a door. The rule itself merges after the straight walk either way.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Before the change, the pursuit of 256 at 9a3ffd6a4 (places dumped each tick on the build host): the largest pile of each of five runs is 50, 42, 35, 47 and 38 hunters within 0.25 m of one. In three of the runs, sampled every five seconds, 6 % to 81 % of a site's 64 hunters have another within 0.25 m.
- After it, three such runs at bfa965ab9 on the same host: the largest pile is 6, 10 and 7 hunters (the median over the ticks 3 to 4, before 19 to 28), and a group of four or more lasts at most 1.3 s (before 7 to 11 s). The mean share of a site's hunters with another within 0.25 m, by site, before and after: 27 to 46 % and 6 to 11 %; 62 to 73 % and 32 to 35 % (broken ground with ledges); 50 to 61 % and 11 to 13 %; 35 to 55 % and 7 to 11 %. Candidates read a tick rise from 1,844 to 1,916 to 3,428 to 3,696, and the tick's CPU does not change beyond this host's noise. The new walls stop 26, 22 and 29 hunters.
- The second criterion holds: the pursuit of 256 alone on the reference machine at 22a3b14f3 has a tick CPU p99 of 4,415 µs of 8,000 (4,095 at 9a3ffd6a4 without the change), p95 4,287, no missed tick, 0.1 % of the CPU to others; 3,370 candidates read a tick. No check failed; the new walls stopped 43 hunters (22, 0, 2, 19 by site) and buried 1.
- The review of 22a3b14f3 (shelf, briefs/crowd-spacing-review-result.md) finds the rule sound and two faults in the walking course: its player turns from 5 to -5 m/s in one tick, which no player can, and arrival is taken from the clock.
- 10885dc45 mends both, and all 32 are seen to arrive. The worst pair's share of ticks nearer than 0.5 m, of 0.10, with the ring as drawn and turned four other ways (0.1, 0.25, 0.5, 0.75). Standing: 0.439 to 0.674 on the old rule, 0.000 to 0.037 on the new. Walking: 0.146 to 0.179 on the old, and 0.073, 0.063, 0.133, 0.113 and 0.070 on the new. So the standing half of the first criterion is met, and the walking half at three starts of five; at the other two, one and three of the 496 pairs are over. The committed course uses the ring as drawn alone, and fails on the old rule in both halves. No two are within 0.25 m on the new rule. No stalled hunter flatters these figures: at all five starts all 32 come within 2.99 m of the leg's middle by the deadline, at most one at a time is farther than that afterwards (3.29 m at most), and the worst shares do not change when it is left out.
- d751a2eac holds the standing crowd alone: 0.000, and 0.445 on the old rule. Check, analysis and the suite pass (the suite's time was not judged on the loaded build host).
- A stronger push, thrown away after (`separation_weight`, five starts, the worst pair's share walking, of 0.10): at 4 0.063 to 0.133, at 6 0.037 to 0.126 (one start over), at 8 0.023 to 0.050. Standing it is at most 0.037 at any of them. At 6 all of the pack's courses pass, the last of eight in 5.4 s at the door where 4 takes 4.9. At 8 the course of the pack beside a door fails: neither hunter gets through within 400 ticks, and one ends 3.24 m off the door.
- A standing crowd trembles: at 4 a hunter turns back on itself on 64 to 88 % of its ticks, at 0.5 m/s, and less often at 6 and 8 but faster. It is older than this change, which makes it four times smaller and quicker (4.8 cm to 1.1 cm); task/crowd-at-rest (U-44BCDVHWPFPJAAUY), built on top, brings the crowd to rest.
- bfa965ab9: a hunter reads its own bucket first, from the one after it round, and at most 24 others in place of 8. On the first walking course (32b1da28d, the one the review faults; 0.103 there), more reading changes nothing; a push of weight 6 gives 0.100 and 8 gives 0.047, and changes how the zombie moves.
- At 40 starts of the ring in place of five (task/crowd-at-rest's probe, 2026-12-25), the standing crowd has a pair nearer than the minimum on more than 0.10 of the ticks at three: 0.11, 0.41 and 0.12 at turns 0.15, 0.3 and 0.825. The committed course stands at one start and does not see it. The rule of task/crowd-at-rest has none at any of the 40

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
