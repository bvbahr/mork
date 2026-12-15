---
date: 2026-12-15
read_if:
  - adding a way the server seats, places or faces a player
refs:
  - server/src/pilot.rs#restart
  - server/src/pilot.rs#seat
---

# L-NMAYYVAGMGYGFSH4 A pilot reset that zeroed the facing overwrote a restored character's yaw; what a transition keeps belongs in the one restart

## Observation
The server's pilot zeroed its facing when it was seated, and a returning character's restored yaw was overwritten by that zero at its first step, before any input arrived. No test saw it until one held a returning player still and read its facing.

## Why it matters
State a transition must keep belongs in the one restart that seats, places and faces a player, not in a reset that forgets everything; a new transition goes through that restart rather than beside it.
