---
status: accepted
importance: structural
date: 2026-12-10
read_if:
  - you change how the player's facing reaches the eye, the body or the aim
  - the server sets a player's facing itself (teleport, respawn, prediction)
refs:
  - client/src/walk.h#Walk
  - client/src/walk.c#walk_step
---

# D-HR6SQVUPUB32GVK5 The eye faces the walk's own facing, seeded from the server on join and reset

## Context
Mouse look turned the eye through the server's echo of the facing, so every turn lagged a round trip and the view stepped (task/mouse-look, U-VSP7N4LSHMMMQW4I; overarching review 33, finding 1). The owner played it on the demo and judged the feel good (drive-calls/2026-12-10-mouse-look, dert shelf).

## Decision
The eye, the own body and the aim face the walk's local facing, which seeds from the server's facing at join and reseeds whenever the server resets placement (`view->player.resets`). The server stays the authority: it sets the facing from the input it receives.

## Why
The echoed facing lags a round trip on every turn, which a mouse makes plain. Blending toward the echo would still lag and smear. Even with predicted walking (`core/src/predict.rs`), the facing is set by the player alone, so keeping it local costs nothing in authority, and seeding on join and reset preserves facing across rejoins and server placements.

## Consequences
Any path where the server sets the facing itself increments `resets` so the walk takes the new facing (`client/src/walk.c#walk_step`, B-W4TQ5CVEYA62KRNH). Otherwise the eye and the server disagree until the next turn. A third-person camera turns from the same facing.
