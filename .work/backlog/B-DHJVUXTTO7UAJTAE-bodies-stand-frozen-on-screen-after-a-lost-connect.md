---
created: 2026-12-22
---

# B-DHJVUXTTO7UAJTAE Bodies stand frozen on screen after a lost connection and during a rejoin

## Why
When the connection is lost, or while a rejoin runs, the client stops easing the other actors and goes on drawing them, so players and zombies stand frozen where they last were. Read in the code (`update_actors` stops, `actors_scene_draw` goes on), not seen in a run.

## Done-when
- What the player sees of others while there is no session is the owner's choice (kept, faded or gone), and the client does it in both cases

## Notes
TODO
