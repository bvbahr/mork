---
status: accepted
date: 2026-12-10
read_if:
  - you change how the player's facing reaches the eye, the body or the aim
  - the server sets a player's facing itself (teleport, respawn, prediction)
refs:
  - client/src/walk.h#Walk
  - client/src/walk.c#walk_step
---

# D-HR6SQVUPUB32GVK5 The eye faces the walk's own facing, taken from the server at the join

## Context
Mouse look turned the eye through the server's echo of the facing, so every turn lagged a round trip and the view stepped (task/mouse-look, U-VSP7N4LSHMMMQW4I; overarching review 33, finding 1). The owner played it on the demo and judged the feel good (drive-calls/2026-12-10-mouse-look, dert shelf).

## Decision
The eye, the own body and the aim face the walk's local facing, which takes the server's facing once, at the join. The server stays the authority: it sets the facing from the input it receives. A server that sets the facing itself, a teleport or a respawn, must have the walk take it again; B-W4TQ5CVEYA62KRNH and B-WCS5BNFSZN6HY5B6 carry that.

## Why
TODO: why this option beat the alternatives, naming the alternatives.

## Consequences
TODO: what this makes easier, harder, or forbidden from now on.
