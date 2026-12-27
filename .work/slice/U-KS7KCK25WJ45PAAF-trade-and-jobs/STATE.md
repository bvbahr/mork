---
phase: initialize
parent: U-HLJBDN6AJI7YF3GW
owner:
  - BR
  - claude
created: 2026-12-27
success_criteria:
  - 'Two who take one job on the same tick: one has it, and the other is told that somebody was faster'
  - 'With a restart and a rejoin at every stage of a job, its fee is paid exactly once or given back exactly once, in
    every ending, with the tables full and everybody at their limit'
  - 'No order of deals with one trader makes money from nothing, and content that would allow it is refused at load'
  - 'An allowance that two traders share stops at its limit and begins anew at its time, over a restart too'
  - 'Whatever falls due does so once at its moment, by ticks, by hours and in one step. A debt that cannot be paid
    changes what the debtor does, and a sold one is owed to the buyer once, at the new terms'
  - 'A firm deals by whoever has its post and by nobody else, from the next tick on, and without a keeper nothing of
    it is lost'
  - 'In a pair of runs a shelf is emptied: a job for it appears in that one only, and it is full again in time'
  - 'A client that has opened nothing has received nothing about jobs, prices or debts'
  - 'A player''s character is hungry and eats by the same function as a person, and an unmet need does what content
    says'
  - 'A scripted player gets from nothing to a set sum through a client''s own intents, with a rejoin and a restart on
    the way'
  - 'The owner has seen rung 4'
---

# slice/trade-and-jobs

## Purpose
Persons and players trade, owe each other and work for each other, by one set of functions. A lack makes a job, somebody
takes it, and it is paid once.

## Scope
In:
- firms, posts and their keepers
- offers with prices by the stock, allowances, tabs
- loans, accounts and standing debts, their moments, sales
- jobs about goods, a debt, a person and a thing, and goods entrusted for one
- the trade, accounts and board screens, and what one has in hand
- needs of players' characters, and a price for an answer

Out:
- ends of persons, health, what hunger does to a blow (slice 12)
- what a need does while the player is away (slice 10)
- works: making and repairing (slice 15); taking up other work, following, rounds of stakes (slice 17)
- trade between two players on a screen

## Context & constraints
- Built on slices goods, reasons, word-of-mouth and use-and-ask, and only after milestone/horde is finished. It doesn't
  wait for the new ground.
- The milestone's DESIGN.md has settled what a debt, a job, a firm and a settlement are. DESIGN.md here says how.
- Slice/use-and-ask's four checks and its one refusal hold for everything a player asks for here.

## Next
Designed and reviewed (2026-12-27): twelve findings and four after them, all taken, and the last look found it sound.
Built once milestone/horde is finished and slices goods, reasons, word-of-mouth and use-and-ask are on main. DESIGN.md's
steps come in their order; needs-of-characters needs only goods and reasons.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
