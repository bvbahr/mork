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
The coder works on branch task/crowd-at-rest, from task/crowd-spacing's d751a2eac: the course first, red on that rule, then the smallest change to the rule that turns it green. Then a review, the pursuit of 256 on the reference machine, and the owner's look.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Before (raw figures measured on throwaway builds, five starts of the ring, 32 round a standing player). The share of ticks on which a hunter turns back on itself: 0.20 with the reading of eight on main, 0.64 to 0.88 with task/crowd-spacing. The mean speed: 0.99 and 0.53 m/s. The mean distance from its own mean place over 15 ticks: 4.7 to 4.9 cm and 1.1 to 1.2 cm. So the trembling is older than task/crowd-spacing, which makes it four times smaller and quicker. A pack of eight stands at exactly 0 in all three on both.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
