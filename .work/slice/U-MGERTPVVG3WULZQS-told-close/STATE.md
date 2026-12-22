---
phase: initialize
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - In widen's six-window fight on the reference machine, run on the same build with the change and without it, fewer close pursuers are misplaced; the owner's aim is at most 1 in 20, and what is reached is stated against it
  - In the same fight the share of frames in which the other player is misplaced is lower with players first, and what it costs the close pursuers is stated
  - A tick's bytes, the 500 kbit/s a player may be sent at 256 actors, and every told actor heard at least each 0.5 s hold as before, by module tests and the world scenario
  - The change stays only if the fight shows it helps; if not it is taken out, and the owner is told
---

# slice/told-close

## Purpose
On a slow link, the zombies hunting a player up close and the players beside them are shown nearer to where they are: close hunters past the 16 told every tick are told more often, and players are told before zombies (the owner, 2026-12-22, sheet told-close).

## Scope
In:
- close hunters past the 16 told every tick are told in a shorter turn than once in 15 ticks, from the bytes a tick has to spare
- the players near a player are ranked before its zombies

Out:
- telling 20 every tick, dropping the easing, and any prediction (D-RCY6ZJRXVPRCO5TQ)
- a larger downlink

## Context & constraints
- The owner's answers, 2026-12-22 (sheet told-close, both as recommended): `often-when-close`, "for example every 3rd tick instead of every 15th, within today's limit on data ... unproven: we would run the same fight again and keep it only if it helps", and `players-first`.
- Today (widen's windows, its STATE.md at the commit before its close): 11.0 to 13.1 % of close pursuers misplaced, 1.0 to 1.7 % of those told every tick and 39 to 45 % of those told in turn; the other player in 69 to 74 % of the frames. 16 to 21 hunters were close to each player.
- The packer's figures there: today a tick's fullest is 836 bytes of 1536 with 49 others, 1016 with 127 and 1366 with 255; every other told each 5 ticks does not fit at 255.
- The told wire is D-PLHL4VJV6T22U665, structural: "spare bytes buy no refresh" (`server/src/told.rs`) is what this changes, so it is amended with the change.
- The ranking puts hunters first and the nearest of them first already (`server/src/actors.rs#Interest`).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Design first (DESIGN.md): how the shorter turn is scheduled within a tick's bytes and what it gives way to in a big crowd; then its review, then the code.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] process: widen's window and tap (server/tests/world/widen.rs and its rule) are this unit's acceptance; they go when it closes, unless it says otherwise
