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
The eye, the own body and the aim face the walk's local facing, which takes the server's facing once, at the join. The server stays the authority: it sets the facing from the input it receives.

## Why
The echoed facing lags a round trip on every turn, which a mouse makes plain. Blending toward the echo would still lag and smear. Full client prediction with reconciliation is the general answer, but it is its own work (B-WCS5BNFSZN6HY5B6). The facing is the one thing the player sets alone, so a local facing costs nothing in authority. Without the seed at the join, a rejoin would reset where the player faced.

## Consequences
Any path where the server sets the facing itself must have the walk take it again: a teleport, a respawn, or prediction's corrections (B-W4TQ5CVEYA62KRNH, B-WCS5BNFSZN6HY5B6). Otherwise the eye and the server disagree until the next turn. A third-person camera turns from the same facing.
