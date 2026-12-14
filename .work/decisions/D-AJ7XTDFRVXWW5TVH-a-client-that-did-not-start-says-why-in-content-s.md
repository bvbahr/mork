---
status: accepted
importance: structural
date: 2026-12-08
read_if:
  - you add a way the client can fail to start
  - you change the not-started screen or the client's exit status
refs:
  - content/local/start_failures.ts
  - core/src/content/start_failures.rs#StartFailureContent
  - client/src/window_main.c#main
  - capi/src/settings.rs#MorkStartFailure
---

# D-AJ7XTDFRVXWW5TVH A client that did not start says why in content's words and exits nonzero

## Context
The windowed client can fail before any session: the player's key unusable, no memory for its blocks, an error for its config, the core not started. It showed the core's own English and, once the player pressed Quit, exited 0 like a played visit.

## Decision
- The words the player sees for each start failure are content (start_failures.json, one entry per cause), as the join's declined reasons are; the core's detailed words go to the client's log. The result code is shown only where it is all the player can pass on.
- A client that did not start exits nonzero after Quit (1, as the headless client does), so a script or launcher can tell it from a visit that held (owner, 2026-12-08).

## Why
Player-facing text is content so it can be worded, translated and modded without a rebuild, and one place holds it. A quit from a failure that exits 0 hides the failure from every script that launched the game.

## Consequences
A new start failure adds a content entry and its C API code together. Finer key failures are B-A2YWMX5VSPGOS5YM's.
