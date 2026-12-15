---
status: accepted
date: 2026-12-15
read_if:
  - you add zombie bashing, block damage against actors' reach, or bash edges in navigation
refs:
---

# D-3SOHCVQ423MB7P2D Zombies bash blocks to destroy them for reach, built in survival-loop on its block damage

## Context
Amends D-ZCXI4AUT53R6AEKI, which put bashing in navigation's first layer as a costed edge through terrain or buildings, bounded and measured in horde. The owner's answer to horde's call 8 (sheet drive-calls/2026-12-15-horde-and-backlog.ask.json): bashing moves to survival-loop, and "it's not about bashing _through_ blocks - it's about bashing blocks such that they are destroyed, and thus allows for reach".

## Decision
- A zombie bashes a block to destroy it. What bashing buys is reach: the way to a player that the destroyed block opens, not a passage through solid volume.
- Bashing is built, tuned and measured in survival-loop, on its block damage. Horde builds none of it; its walkability graph keeps room for the costed edge that weighs a bash.
- D-ZCXI4AUT53R6AEKI's "bashing through terrain or buildings" reads "bashing blocks until they are destroyed", and its "measured in the horde milestone" reads "measured in survival-loop".

## Why
- A bash's cost and effect are block damage's numbers, which survival-loop owns; measuring bash edges before them would measure guesses.
- A destroyed block is an edit of the shared world, under the same rules for every actor (D-PEN2IMC2LDAPWBO2), so navigation replans around its result as it does any edit, and needs no route through solid matter.

## Consequences
- Horde's pursuers reach a player only by walking; a player behind blocks is safe from them until survival-loop.
