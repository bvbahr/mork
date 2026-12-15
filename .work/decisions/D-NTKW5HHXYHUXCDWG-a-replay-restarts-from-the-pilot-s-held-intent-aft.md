---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - adding a field to the actors header or the input
  - the server places, relocates or respawns a player
  - changing what the pilot does with no input
refs:
  - core/src/held.rs#Held
  - core/src/protocol.rs#HeldIntent
  - server/src/pilot.rs#relocate
  - server/src/sim.rs#place
---

# D-NTKW5HHXYHUXCDWG A replay restarts from the pilot's held intent after the step and a placement generation, not acknowledgement age, incarnation or distance

## Context
A replay starts from the server's post-step state of the own actor and steps the inputs not yet applied. To give the server's result it must also know what the pilot does on the ticks no input covers, and when the server has put the player somewhere new (a join, a relocation, a respawn), so that inputs made for the old place are not replayed onto the new one.

## Decision
- Each actors frame carries the pilot's held intent after the step (two axes, jump, descend, and the steps left before it turns neutral); one rule, `Held`, is what both the pilot and the replay do with no input.
- Each actors frame carries a placement generation, every input echoes the generation it was made for, and the server drops an input of an older one whole; one restart transition seats, places and faces a player.

## Why
- A stalled server keeps one pose through many ticks, so the age of the last acknowledgement does not tell how often the pilot held or went quiet, and a held jump cannot be read back from velocity.
- The actor's incarnation tells a new actor in an old slot, not the same actor moved; it has five bits (D-WVI7RZ4E2DOVIKAN) and changes on no relocation.
- A distance threshold misses a turn in place and takes a loss or a ledge for a teleport.
- The eight bytes per datagram this costs fit the ceiling exactly (a full snapshot is 1150 of 1150 bytes); per actor they would not.

## Consequences
- The datagram has no slack left; the next field per frame or per actor needs its own decision against L-LV4XWVD3MPHJB3NI.
- A session that has used every generation ends rather than reusing one.
