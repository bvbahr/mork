---
created: 2026-12-15
needs: owner
---

# B-VLZ5LCHCK444K56M Should ordinary play keep its three client-only crowd mobs?

## Why
Ordinary play stands three client-only mobs around the player: the client content's `world.actors: 3` (`content/local/client.ts`), which the window client (`client/src/window_main.c`, through `actors_scene_init`) has the core stand as a scripted crowd (`mork_core_crowd_stand`, D-SMS3YQGY5HXLLELU). They are the client's own and the server knows nothing of them, while the server now spawns real mobs (the zombie slice), so a player may meet both kinds side by side and only one of them hunts.

## Done-when
- the owner has chosen keep, zero or benches-only, and `content/local/client.ts`'s `world.actors` matches

## Notes
The owner's call, not blocking anything: keep them (a cheap look at the actor path in any session), set `world.actors` to 0 so ordinary play shows only the server's mobs, or keep them for the benches and scenarios alone. The crowd bench sets its own count, so it is unaffected either way. Found finalizing task/zombie-mob-calls (U-ALCI4C4HAUBSCBFS).
