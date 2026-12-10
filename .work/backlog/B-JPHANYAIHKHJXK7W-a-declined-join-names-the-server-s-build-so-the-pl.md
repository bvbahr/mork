---
created: 2026-12-10
---

# B-JPHANYAIHKHJXK7W A declined join names the server's build, so the player knows which commit to play

## Why
TODO: the need or problem, and who has it.

## Notes
The owner joined the demo server (main, 6737cff7) with a client built from task/hand on 2026-12-10 and was declined: "This server speaks another network protocol than your game does", with the two protocol digests. The announcement carries the server's build (core/src/announcement.rs, the stamp naming its commit), but neither the decline line nor its detail shows it, so the player cannot tell what to check out. Show the server's build in the decline (and so to a script such as the owner's join script, which could then offer to switch to it).
