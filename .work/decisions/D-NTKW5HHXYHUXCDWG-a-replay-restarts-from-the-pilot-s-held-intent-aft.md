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
  - core/src/protocol.rs#ACTORS_HEADER_BYTES
  - server/src/pilot.rs#relocate
  - server/src/sim.rs#place
---

# D-NTKW5HHXYHUXCDWG A replay restarts from the pilot's held intent after the step and a placement generation, not acknowledgement age, incarnation or distance

## Context
A replay starts from the server's post-step state of the own actor and steps the inputs not yet applied. To give the server's result it must also know what the pilot does on the ticks no input covers, and when the server has put the player somewhere new (a join, a relocation, a respawn), so that inputs made for the old place are not replayed onto the new one.

## Decision
- Each tick's part zero (the actors header) carries the pilot's held intent after the step (two axes, jump, descend, and the steps left before it turns neutral); one rule, `Held`, is what both the pilot and the replay do with no input.
- Part zero also carries a placement generation, every input echoes the generation it was made for, and the server drops an input of an older one whole; one restart transition seats, places and faces a player.

## Why
- A stalled server keeps one pose through many ticks, so the age of the last acknowledgement does not tell how often the pilot held or went quiet, and a held jump cannot be read back from velocity.
- The actor's incarnation tells a new actor in an old slot, not the same actor moved; it has a few bits (D-WVI7RZ4E2DOVIKAN) and changes on no relocation.
- A distance threshold misses a turn in place and takes a loss or a ledge for a teleport.
- The eight bytes this costs ride part zero's header alone, once a tick, where per actor they would cost every part's capacity and the told budget.

## Consequences
- A key held to grab is held intent and goes on through ticks without an input; the grab it fires is not, and acts on its own input's tick only (D-OEGZ4WQCFBBA256A). What a stall dropped is told in the header too, so that the replay drops the same.
- The header also carries the own body's exact place and speed since slice/ladder. A replay from the grid's rounded place disagreed with the server where a climb decides its stops.
- Part zero's capacity is what its header leaves; since the told wire (D-PLHL4VJV6T22U665) a later field is judged against the current protocol bounds (L-LV4XWVD3MPHJB3NI), not a single datagram's floor, and a field more in the header costs part zero alone.
- A session that has used every generation ends rather than reusing one.
