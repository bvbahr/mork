---
created: 2026-12-07
priority: '2'
---

# B-KXSFEIW642UCFZTV Play starts in the player's eyes, not on the camera path

## Why
The owner, in the LAN demo: a join starts in the camera fly-through until a walk key is pressed.

## Notes
- Open-ended play is on main (task/keys-stop: client/src/visit.c, client/src/window_main.c#for_play). Left: start play in the player's eyes, and keep the fly-through behind a scenario or shot flag.
- B-POK4PYL5G3AJ7QF2 (free-fly camera) is related.
