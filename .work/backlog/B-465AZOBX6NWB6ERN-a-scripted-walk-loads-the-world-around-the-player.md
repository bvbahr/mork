---
created: 2026-12-21
---

# B-465AZOBX6NWB6ERN A scripted walk loads the world around the player, not the spawn

## Why
The headless client's visit never looks from the player: `visit_look_from` is called by the windowed client alone. A scripted walk that leaves the chunks around the spawn is then shown at the server's pose and stalls on every word from it, more than a thousand times a minute, which spoils every figure taken from a long headless walk.

## Done-when
- a headless walk that leaves the spawn's chunks predicts as it does near the spawn, with no stall, clean and impaired

## Notes
- client/src/visit.c `visit_look_from`, client/src/window_main.c (its one caller).
