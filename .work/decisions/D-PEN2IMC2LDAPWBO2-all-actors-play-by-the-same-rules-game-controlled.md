---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you add a rule, damage or hit handling that differs for players
  - you touch lag compensation, griefing or friendly fire
refs:
  - server/src/actors.rs
  - core/src/movement.rs
---

# D-PEN2IMC2LDAPWBO2 All actors play by the same rules, game-controlled or player-controlled; player-versus-player is allowed

## Context
Whether mork is co-op or PvP decides lag compensation for hits, how hard interest culling must hide actors, and what griefing tools "everything breakable" gives.

## Decision
All actors play by the same rules, whether controlled by the game or by a player. There is no special case for players. Co-op is the expected play, and players hurting each other is allowed because of that rule.

## Why
One rule set for every actor keeps the game simple: nothing needs a player-only or enemy-only path.

## Consequences
- The server resolves a hit on any actor the same way, so lag compensation for hits is a concern for every attacker that has a client; it is decided in a later milestone.
- Griefing has no special protection beyond the rules all actors share.
