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
- The owner answered on 2026-12-28: whoever leaves is gone at once, also out of a fight, and it is looked at again if it
  turns out a problem. The oldest of 40 mobs' bodies goes when another falls, even while a player is near.

## Next
Step 1, health-and-end, once milestone/horde is finished and what it builds on is there (DESIGN.md, "Steps"). The
engine's lead read DESIGN.md on 2026-12-28 and holds nothing against step 1. Their changes are worked in. Persons among
the looks stay open until step 6 measures them, and they see the diffs of steps 2, 3 and 6 before a merge.
- DESIGN.md had one review, one fix round and one check, which left ten points open, four of them high. All ten were
  changed after it. The engine's lead settled one, the lost warning, and wants a measurement for a grip that breaks off a
  jump. The other eight were checked on 2026-12-31, see below.
- On 2026-12-30 the owner's last two answers were worked in: "Somebody who leaves" is one case instead of three, and the
  front of the actors' table with its joins that wait moved here from slice/away, into step 1. Both were
  reviewed that day: 13 points for the two slices, one fix round, one check. The check left six small ones, and the
  engine's lead one more, that ground and slot are waited for side by side. Those seven were checked on 2026-12-31.
- On 2026-12-31 lying by choice and "How a fallen body lies" came in from slice/prone. A third review looked at them and
  at the fifteen changes: 14 points, six of them high. The six about the rest of the page are worked in. The eight about
  the fallen body were settled with the engine's lead, and that section is written anew. The check after it found all of
  the 14 mended or nearly so, and nine points left, four of them high: a form an edit goes through, cold ground that is
  never read while somebody aims, blows against a deadline, and persons' demands that nobody counted. All nine were
  changed after it. *Nobody has checked those nine:* whoever briefs a step has its share of them checked first.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
