---
created: 2026-12-04
needs: owner
---

# B-VRP67MFGP7V6DLPL Darken fog in caves

## Why
Far cave walls glow sky blue, against the darkness the game rests on (D-DN5S2O3ILYK6OQWP: black without light). The owner judges the look.

## Notes
Unlit fog is black since task/day (client/src/sky.h's fade, used by terrain.c), so dark cave walls no longer glow. Left: lit cave surfaces still fade toward the sky colour; whether lit fog should depend on sky exposure (the spike darkened fog by sky light) is the owner's look call.
- Asked on drive-calls/2026-12-11-open-calls (dert shelf), question cave-fog; shots-first recommended.
