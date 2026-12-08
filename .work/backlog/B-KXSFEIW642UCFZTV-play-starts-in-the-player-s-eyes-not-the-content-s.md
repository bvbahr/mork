---
created: 2026-12-07
priority: '2'
---

# B-KXSFEIW642UCFZTV Play starts in the player's eyes and runs open-ended, not the content's bounded fly-through

## Why
The owner, in the LAN demo: a join starts in the camera fly-through until a walk key is pressed.

## Notes
- The window client also ends after visit.ticks unless --ticks is given, so play needs a flag; scenario runs keep their bounded visit through the flag (was B-56SO6JKGGJSHMOHA).
- Keep the fly-through behind a flag for scenarios and shots; B-POK4PYL5G3AJ7QF2 (free-fly camera) is related.
- task/keys-stop (89858e4) keeps the played window client in the world until the player quits, which does the first bullet once it merges. Left then: the join starts on the camera path until a walking key (client/src/window_main.c), and the fly-through goes behind a flag.
