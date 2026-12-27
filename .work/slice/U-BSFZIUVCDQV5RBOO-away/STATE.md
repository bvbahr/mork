---
phase: initialize
parent: U-HLJBDN6AJI7YF3GW
owner:
  - BR
  - claude
created: 2026-12-27
success_criteria:
  - A table of cases, written from the words of the owner's answer by somebody other than who builds it, comes out as it says, for a person who takes and for a player who does
  - A player who leaves and rejoins at every step of a tick has one body, and the same one if it was out
  - After a restart the character is where it was, with what it had, before anybody has joined
  - 'A player builds at, over and around one who is away: it does not move, with a body or without'
  - While a job, a debt and a rent run out nothing leaves the locked room or the character
  - At the return the player is told what was taken off the character, and not by whom
  - Absent characters take no seat, and no horde comes out, hunts or stays for one
  - A shut door of a locked room opens for who has the right or is inside, and for nobody else; persons run by rules without the right stop before any that is not broken; and who gets in through an open or a broken one can take nothing that is left alone
awaiting: owner
awaiting_since: 2026-12-28
---

# slice/away

## Purpose
A character stays in the world while its player is away: safe in a locked room, open to theft elsewhere, and never
killed. What the owner answered on 2026-12-26. Where the answer leaves something open, DESIGN.md marks what is ours.

## Scope
In:
- the actor that stays, and a few bodies for many
- rooms that are let, claims, locks, and doors that turn
- the one question whether something is left alone
- needs and thefts, worked out and told at the return

Out:
- blows, lowest health and hunters that hunt a sleeper (slice 12)
- a business that runs on while its owner is away: asked when there is one to lose

## Context & constraints
- After slices one-day, goods, word-of-mouth and trade-and-jobs, and after milestone/horde. Rooms from drawings need
  slice/spots, doors the leaves of slice/buildings. With rooms by hand it doesn't wait for the new ground.
- The owner answered on 2026-12-27: needs stand still while the player is away (`away_to` is none in this game), and
  strangers can get into a locked room but take nothing.
- With it the owner wrote that the character is removed when its player isn't connected. That is against the answer of
  2026-12-26, on which this design rests, so the owner is asked which holds.

## Next
Hold: the owner says whether the character stays, is removed, or is removed a while after a fight (sheet leaving.ask.json on the shelf)

Waits for the owner: whether the character stays, is removed, or is removed a while after a fight (the shelf's
`leaving.ask.json`). If it is removed, the actor that stays, its bodies and the thefts off it go, and claims, locks and
doors stand.

Designed and reviewed (2026-12-27): fifteen findings and two after them, all taken. The last look left two sentences,
which are mended. CASES.md has the table of cases, written by somebody who hadn't seen the design. Built once
milestone/horde is finished, in DESIGN.md's steps: actor-stays needs one-day and goods, the rest what each step names.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
