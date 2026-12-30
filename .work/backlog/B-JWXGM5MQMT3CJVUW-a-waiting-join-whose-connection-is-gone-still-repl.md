---
created: 2026-12-29
---

# B-JWXGM5MQMT3CJVUW A waiting join whose connection is gone still replaces an older one

## Why
Of a player's waiting joins the one that claimed its gate last waits on (task/last-knock). The server doesn't look whether a waiting join's connection still lives, so a newer copy of the game that crashed while it waited still ends the older copy's join, and the player has to join once more by hand. Rare: it takes two copies that wait at once, and the newer one gone.

## Done-when
- A waiting join whose connection is gone replaces no other join, or the cost is accepted with its reason

## Notes
TODO
