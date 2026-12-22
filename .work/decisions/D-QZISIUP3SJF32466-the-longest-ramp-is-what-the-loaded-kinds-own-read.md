---
status: accepted
importance: structural
date: 2026-12-21
read_if:
  - changing a ramp's length, an actor's reach or speeds, or what a step holds of the ground around an actor
refs:
  - core/src/world/slope/reach.rs#run_allowed
  - core/src/content/actors/validate.rs#ramp_cap
  - core/src/movement.rs#held_to_speeds
---

# D-QZISIUP3SJF32466 The longest ramp is what the loaded kinds' own reads leave of a step's neighbourhood

## Context
A slope is worked out from blocks some cells away, so every read of the ground reaches further once it can meet one. A player's step holds a fixed ring of chunks, and widening it costs every server and client; a mob's waits for less, and takes the longest run into it (D-7ZSMOGYIDFXYGOEJ).

## Decision
The cap on a ramp's length follows the loaded content: the least that any kind's movement, jump probes or aim leaves of the ring at the server's tick rate. Content that asks for more is refused at load. Sight binds no cap, and a velocity restored from a save is held to what the loaded kind can reach.

## Why
A fixed cap would either forbid lengths that slower or shorter-armed kinds allow, or be wrong for a mod with a faster one. Movement and aim must never decide on ground they do not hold, since the server and a prediction would then disagree. Sight already treats ground not held as opaque, so a slope it cannot work out only hides something. A restored speed above the kind's own would outrun reads that were counted without it.

## Consequences
A kind with a longer reach or a higher speed shortens every ramp the content may have, down to none. Each consumer that starts to meet slopes adds its own read to the count.
