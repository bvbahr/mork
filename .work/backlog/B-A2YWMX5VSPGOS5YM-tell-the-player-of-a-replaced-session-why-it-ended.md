---
created: 2026-12-08
---

# B-A2YWMX5VSPGOS5YM Tell the player of a replaced session why it ended

## Why
When a player joins a server again from another client, the replaced client's screen shows the generic connection-ended text; only its log says that another client took the character over (client/src/visit.c, MorkConnState_Replaced).

## Notes
Give the replaced state a stage and words in content, as the join's declines have.
