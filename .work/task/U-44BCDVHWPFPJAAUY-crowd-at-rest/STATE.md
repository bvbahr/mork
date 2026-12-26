---
phase: finalize
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-25
success_criteria:
  - 'Thirty-two straight hunters of zombie_1''s spacing round one player who stands on open flat ground come to rest as a pack of eight does: from 5 s after the crowd''s arrival deadline, for 10 s, no hunter is told a speed at which its walk shows by more than a tenth (a tenth of its walk clip''s idle blend speed) on more than a tenth of its ticks. The course fails on task/crowd-spacing''s rule.'
  - 'The spacing the owner adopted still holds: the standing crowd''s worst pair at most 0.10, and all of the pack''s courses, the last of eight through a door within 8 s and the pack beside a door among them, pass unchanged.'
  - The pursuit of 256 has no larger piles than with task/crowd-spacing (largest 10 hunters, and each site's share within 0.25 m no more than its runs there spread), and its tick p99 stays within 8 ms on the reference machine.
  - The owner stands in the horde and sees it stand still.
---

# task/crowd-at-rest

## Purpose
A horde that has reached a standing player trembles on the spot and walks in place, where a pack of eight stands still.

## Scope
In: how a push moves a hunter that has no way of its own left to go, and the course that grades a crowd at rest.
Out: what a hunter reads (task/crowd-spacing), the walking crowd's bound (the owner's, there), hard collision between actors (call 9), the client's easing (task/steady-walkers), the strikes a hunter in reach will make (slice/bashing).

## Context & constraints
- A hunter in reach wishes for nothing, so the push alone moves it. The push acts as a spring with neither damping nor a dead band, and at 30 ticks a second it overshoots: each neighbour answers for some 0.53 of a gap in a tick (weight 4 × 3.0 m/s ÷ 30 ÷ 0.75 m), the other of the pair the same, and a crowd's hunter has several neighbours.
- The client shows more than the 2 cm steps: an actor told once in 15 ticks is carried on at its last velocity for up to 0.25 s, and a zombie's walk shows fully from 0.3 m/s (skelly's `idleBlendSpeed`).
- One rounding rule and order for all, no allocation after start (D-276Z5EFVMZJ73CIW, D-PSG42SGCEEZ762OS). The door's rule stays (D-RKBGQLEFAYO4LGIZ).

## Next
On main as 4df195f02, together with task/crowd-spacing. It closes.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Before (raw figures measured on throwaway builds, five starts of the ring, 32 round a standing player). The share of ticks on which a hunter turns back on itself: 0.20 with the reading of eight on main, 0.64 to 0.88 with task/crowd-spacing. The mean speed: 0.99 and 0.53 m/s. The mean distance from its own mean place over 15 ticks: 4.7 to 4.9 cm and 1.1 to 1.2 cm. So the trembling is older than task/crowd-spacing, which makes it four times smaller and quicker. A pack of eight stands at exactly 0 in all three on both.
- The course on today's rule: the worst hunter is over 0.03 m/s on all of its ticks, at all five starts.
- Three variants for a hunter in reach, none kept. The mean of its pushes in place of their sum: red at five starts of five, though the mean speed falls from 0.5 to 0.2 m/s; all other courses pass. No push from 0.5 m on: red at three starts, and the pack round a wall and the straight pack through a door each lose a member. Both together: red at two starts, and the same two courses fail. All three make a walking player's crowd worse (the worst pair 0.14 to 0.31, where it is 0.06 to 0.13).
- What still moves, by the coder's trace of one start: hunters at the edge of the reach, pushed out and walking in again, and an outer ring at 1.8 to 2.0 m that wishes inward, is held by the push, and is told 0.05 to 0.23 m/s.
- The prototype at 40 starts of the ring, turns 0 to 0.975, on a throwaway probe (figures recomputed from its raw output). Standing: no hunter restless at any start (the worst on 0.007 of its ticks) and no pair too near at any; today's rule is restless at all 40 and leaves a pair too near at 3 (0.11, 0.41 and 0.12 of the ticks at turns 0.15, 0.3 and 0.825). Walking player, the mean of the 40 paired differences from today's rule: the worst pair's share 0.000 ± 0.006, the pairs over 0.10 fewer by 0.1 ± 0.2, so no worse. All 551 of the server's unit tests pass.
- The build at 03509b8f2 gives the prototype's figures at the same 40 starts. The course grades five of them, three of which leave a pair too near on today's rule, and is red at all five there and green on the new one. The pack's and the doors' courses pass unchanged, and two are added: a crowd whose player walks off and stops again, and one that follows routes. Check, analysis and the suite pass.
- The review's fixes at e3992e42e change nothing for the shipped zombie: the 40 starts, standing and walking, give the same 80 rows digit for digit. Check, analysis and the suite pass.
- The pursuit of 256 at 03509b8f2 on the reference machine: tick p99 4.5 ms of 8 (4.4 before), no missed tick; one tick of a thousand took 8.3 ms with every stage longer. Its one failed check is the count of hunters the new walls stop, 30 where it wants 32, which waits on the owner's walls sheet.
- Its piles, three runs here with every hunter's place dumped, against three with task/crowd-spacing's rule. The largest 8, 9 and 7 (before 6, 10 and 7), so that part holds. A site's share within 0.25 m: site 3 at 23, 18 and 12 % (before 11, 8 and 7 %), over its spread, and site 1 at 36, 37 and 35 % (32, 35 and 32 %), slightly over; sites 0 and 2 within. Pairs that stay within 0.25 m for 3 s and more add up to 171, 90 and 62 pair-seconds (6, 0 and 0), nearly all in two pockets at site 3, where three hunters stood at one exact point for the whole 38 s.
- The mended rule as a prototype, five pursuits of 256 against five with task/crowd-spacing's rule (recounted from the raw places). Pairs together for 3 s and more: 0 pair-seconds in all five (6, 0, 0, 0 and 0 before). The longest single spell was 2.97 s, so the count was made at 2 s too: 6 pair-seconds a run (19 before). Largest pile 8 (10). A site's share, the mean of the five and the old rule's range: 8.3 % in 5.8 to 11.1, 28.2 % below 30.8 to 35.1, 12.1 % in 9.6 to 12.9, 9.7 % in 4.4 to 10.6. At the last, site 3, the mean is up by 2.3 ± 1.1 points, at the edge of what five runs can tell; over all four sites the share is what it was.
- How the third criterion's shares are compared was set after the first of these figures were in: the mean of the new runs against the old runs' range. The planner's brief had asked for the highest run against the highest, which a rule that changes nothing fails at one site or another nine times in ten.
- The prototype at the 40 starts: standing, no hunter restless (the worst on 0.007 of its ticks) and no pair too near; walking, the worst pair's share +0.002 ± 0.007 and the pairs over 0.10 fewer by 0.1 ± 0.1. The new pocket course is red on 03509b8f2 (29 pair-seconds in each of its two pockets) and green on the old rule and the mended one.
- The build of the mend, efdf7cbbe: the 40 starts, standing and walking, give the prototype's 80 rows digit for digit. Of the course's two pockets one tells the rules apart: a pair together for all of its 6 s before, 0.2 s at the longest after; the other is green on both. A mob in a slot used again no longer starts from the last one's move. Check, analysis and the suite pass (2,328 Rust tests).
- Its review ended in MERGE (briefs/crowd-at-rest-walls-review-result.md and -verify-result.md). It had one finding at medium, withdrawn: on open ground, holding each axis can turn a hunter outside what lies between its wish and its push. So does task/crowd-spacing's rule, and more: over 20,000 drawn cases by more than 10 degrees in 12.8 %, with the mend in 8 to 11 % (briefs/crowd-at-rest-turns.txt).

- The pursuit of 256 at efdf7cbbe on the reference machine: tick p99 4.35 ms of 8, no missed tick. Its one failed check is again the count of hunters the new walls stop, 22 where it wants 32, on the owner's walls sheet.
- Its piles, three runs here with every place dumped, held to the bounds set for the prototype. Largest pile 8 in each (at most 10). A site's share within 0.25 m, the mean of the three and the old rule's range: 4.2 % in 5.8 to 11.1, 26.9 % in 30.8 to 35.1, 6.7 % in 9.6 to 12.9, 8.0 % in 4.4 to 10.6, so none over. One pair stayed together for 3.13 s, 3 pair-seconds in all three runs where the bound wished for none; the old rule had one of 6 in five runs, and 03509b8f2 171, 90 and 62. So criterion 3 holds, and the pockets are gone.
- In the place laid for the owner's look, 48 round a player who stands, runs five metres and stands again, twice: with the rule all have settled within 18 s each time, and with task/crowd-spacing's 47 or 48 are restless after 20 s (briefs/crowd-play-stands-new.txt and -before.txt on the shelf).
- Criterion 4 holds, 2026-12-25: the owner stood in the horde at :7792 (efdf7cbbe) and answered `crowd-look` with `looks-right` (the shelf's drive-calls/2026-12-25-crowd-play).
- f852cf733, both units' change on the code of task/horde-table, 2026-12-26: the counted suite run takes 137 s of 158 (governor performance), check and analysis pass. The pursuit of 256 on the reference machine: tick p99 4,415 µs of 8,000 (main 4,159), no missed tick, no load over its time, all 4,096 edits done, no check failed. The review of the merged branch ended in MERGE (the shelf's briefs/crowd-main-verify-result.md).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: the pack's way round a wall and through a door depends on those that have arrived making way for those behind, so a rule that lets them stand must keep that (L-AWA5SCEDVPEFX23K)
- [x] learning: a push that acts as a spring overshoots at 30 ticks a second once its weight times the neighbours answers for more than the gap, and a pack of eight is too small to show it (L-4GY3E24AXSQUKAF7)
- [x] learning: a rule that damps by the velocity after collision holds a hunter at a wall for good, since the wall sets that velocity to none on every tick; a course on flat open ground cannot show it (L-7SJI7TLLNZWF5R6Z)
- [x] learning: to judge several noisy figures at once, compare means with a range or an error, set before the runs; the highest of five against the highest of five fails an unchanged rule half the time for each figure (L-U6R3LNERC2PDEZ2F)
