---
phase: execute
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
Built on the branch task/crowd-at-rest (03509b8f2, on task/crowd-spacing's d751a2eac) and reviewed: one fault at medium, a hunter with a very low acceleration that never closes the last half metre (shelf, briefs/crowd-at-rest-review-result.md). The one fix round follows briefs/crowd-at-rest-fixes.md and changes nothing for the shipped zombie; then a check of the fixes only. The pursuit of 256 runs on 03509b8f2, on the reference machine for its time and here for its piles. Then the owner's look.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Before (raw figures measured on throwaway builds, five starts of the ring, 32 round a standing player). The share of ticks on which a hunter turns back on itself: 0.20 with the reading of eight on main, 0.64 to 0.88 with task/crowd-spacing. The mean speed: 0.99 and 0.53 m/s. The mean distance from its own mean place over 15 ticks: 4.7 to 4.9 cm and 1.1 to 1.2 cm. So the trembling is older than task/crowd-spacing, which makes it four times smaller and quicker. A pack of eight stands at exactly 0 in all three on both.
- The course on today's rule: the worst hunter is over 0.03 m/s on all of its ticks, at all five starts.
- Three variants for a hunter in reach, none kept. The mean of its pushes in place of their sum: red at five starts of five, though the mean speed falls from 0.5 to 0.2 m/s; all other courses pass. No push from 0.5 m on: red at three starts, and the pack round a wall and the straight pack through a door each lose a member. Both together: red at two starts, and the same two courses fail. All three make a walking player's crowd worse (the worst pair 0.14 to 0.31, where it is 0.06 to 0.13).
- What still moves, by the coder's trace of one start: hunters at the edge of the reach, pushed out and walking in again, and an outer ring at 1.8 to 2.0 m that wishes inward, is held by the push, and is told 0.05 to 0.23 m/s.
- The prototype at 40 starts of the ring, turns 0 to 0.975, on a throwaway probe (figures recomputed from its raw output). Standing: no hunter restless at any start (the worst on 0.007 of its ticks) and no pair too near at any; today's rule is restless at all 40 and leaves a pair too near at 3 (0.11, 0.41 and 0.12 of the ticks at turns 0.15, 0.3 and 0.825). Walking player, the mean of the 40 paired differences from today's rule: the worst pair's share 0.000 ± 0.006, the pairs over 0.10 fewer by 0.1 ± 0.2, so no worse. All 551 of the server's unit tests pass.
- The build at 03509b8f2 gives the prototype's figures at the same 40 starts. The course grades five of them, three of which leave a pair too near on today's rule, and is red at all five there and green on the new one. The pack's and the doors' courses pass unchanged, and two are added: a crowd whose player walks off and stops again, and one that follows routes. Check, analysis and the suite pass.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: the pack's way round a wall and through a door depends on those that have arrived making way for those behind, so a rule that lets them stand must keep that
- [ ] learning: a push that acts as a spring overshoots at 30 ticks a second once its weight times the neighbours answers for more than the gap, and a pack of eight is too small to show it
