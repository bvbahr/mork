---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - you add zombie bashing, block damage against actors' reach, or bash edges in navigation
refs:
  - server/src/sim/bashing.rs#bash_target
  - server/src/sim/bashing.rs#break_due
  - server/src/sim/damage.rs#Damage
---

# D-3SOHCVQ423MB7P2D Zombies bash blocks to destroy them for reach, built on block damage right after slice/tiers

## Context
Amends D-ZCXI4AUT53R6AEKI, which put bashing in navigation's first layer as a costed edge through terrain or buildings, bounded and measured in horde. The owner's answer to horde's call 8 (sheet drive-calls/2026-12-15-horde-and-backlog.ask.json): bashing moves to survival-loop, and "it's not about bashing _through_ blocks - it's about bashing blocks such that they are destroyed, and thus allows for reach".

Amended by D-4CAVBY52XNUR55NB (owner, 2026-12-23): bashing and the block damage it needs are built right after slice/tiers, no longer in survival-loop, and the horde's zombie bashes what blocks its straight way, with no route. What a bash does and buys stands.

## Decision
- A zombie bashes a block to destroy it. What bashing buys is reach: a route can require destroying a blocking solid before traversal, and the destroyed block opens the way to a player.
- Bashing is built, tuned and measured on block damage, right after slice/tiers. The walkability graph keeps room for the costed edge that weighs a bash, for a kind that routes.
- D-ZCXI4AUT53R6AEKI's "bashing through terrain or buildings" reads "bashing blocks until they are destroyed", and it is measured where it is built.

## Why
- A bash's cost and effect are block damage's numbers, so the two are built together; measuring bash edges before them would measure guesses.
- A destroyed block is an edit of the shared world, under the same rules for every actor (D-PEN2IMC2LDAPWBO2), so navigation replans around its result as it does any edit.

## Consequences
- A closed wall holds the horde's zombie for as long as its toughness lasts, and no longer for good.
- The damage is the server's alone and is not saved. What a client learns of it before the block breaks is a crack's stage, an indication under D-X64KZJS6PXJEYSZI.
