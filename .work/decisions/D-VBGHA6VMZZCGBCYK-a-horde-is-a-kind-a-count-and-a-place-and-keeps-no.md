---
status: accepted
importance: structural
date: 2026-12-26
read_if:
  - you add something a folded zombie should remember, such as its wounds or what it carries
  - you change what the server keeps of a horde
refs:
  - server/src/sim/herds.rs#Herd
---

# D-VBGHA6VMZZCGBCYK A horde is a kind, a count and a place, and keeps no record of any one member

## Context
Hundreds of zombies may be about where no player is. The table of live bodies holds a few hundred, and every body in it costs the tick (D-JVZKFAZKHJMQBQBJ).

## Decision
A horde is one line of a fixed table: a kind, how many are folded in it, and where it is and goes. No member has a record of its own while folded. The line lives as long as any of its zombies, folded or out, and what is out is counted from the bodies that name it.

## Why
A line for every zombie would keep each one's place in a crowd nobody has seen since it folded, so nobody could tell the difference, for forty times the lines. A horde that ended when its last member came out would lose its home and its way, and its zombies would have nowhere to fold back to.

## Consequences
- Folding loses what was a member's own: its exact place, what it hunted, and later its wounds or what it carries, unless a rule says otherwise. The kind is all that comes back.
- A horde holds one kind, so a mixed crowd is several hordes on one way.
