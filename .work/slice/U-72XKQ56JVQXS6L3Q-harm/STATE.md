---
phase: initialize
parent: U-HLJBDN6AJI7YF3GW
owner:
  - BR
  - claude
created: 2026-12-28
success_criteria:
  - A person and a player with the same wounds go the same way under the same blows
  - An end does in one tick all that the milestone's table says of what there is by then, with every table full, and the book balances after it
  - Somebody who is down can be got up by whoever has the means, dies when the time is over, and dies of a further blow
  - A mob that reaches a player is seen to reach, holds if they don't get clear, is pushed off when alone, and several together pin; tried in a doorway, over a slow link and with the horde inside its budget
  - A demand is made by a key at whoever is aimed at, never by aiming alone; a person answers by content's rule and says why, and a player chooses
  - The same fight, seen and unseen, ends alike within bounds set before
---

# slice/harm

## Purpose
A blow has a consequence for whoever it hits, player or not: a wound, giving up, going down, death, and what is left
behind.

## Scope
In:
- aiming and hitting with a gun and at arm's length, for players and persons, over a slow link too
- wounds, how they heal, being down, being got up, death, the body and what it holds
- the demand, and giving in, for persons by rule and for players by choice
- mobs that reach, hold and wound a player or a person
- fights nobody sees

Out:
- mounds of the dead that others climb (milestone/survival-loop)
- vehicles (slice 13) and law beyond what a deed already is

## Context & constraints
- PLAN.md's section 12 of the milestone has the whole list of what must hold.
- The owner's answers of 2026-12-27 are in the milestone's STATE.md and bind: aim, wound, heals, demand, the player
  decides, hold, down.
- It shares its rule of death with milestone/survival-loop (B-W4TQ5CVEYA62KRNH), and brings contact between mobs and
  players forward from there (B-YHDP2UFC2B7ZGML2).
- What aiming at a moving body over a slow link needs is decided here: no record covers it.
- The engine's lead reviews what touches movement, actors and hordes, and sees the design before any code.
- What becomes of somebody who leaves while down or in a fight waits for the owner (slice/away).


## Next
The engine's lead reads DESIGN.md before any code: the grip in the shared step, the header's 4 bytes and the last idle
bits, a reaching mob told on every tick, planted mobs, bodies in mobs' slots, and what a tick may let in. No step begins
before milestone/horde is finished.
- DESIGN.md had one review, one fix round and one check of the fixes. The check left ten points open, four of them high.
  All ten were then changed as it proposed or more simply, and *nobody has checked those changes*: the account of one who
  died, a late act's picture, a grip that breaks off a jump, a lost warning, demands when either goes down, how many
  answers wait, blows between one with and one without a body, a mob's count, the two floors' tests, lines in a tick.
  Whoever briefs step 1, 2, 3, 5 or 6 has its share of them checked first.
- Two things are with the owner: what becomes of somebody who leaves, and whether the oldest mob's body may go while a
  player is near. The design works with every answer to the first; the second changes one number and what fills up.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
