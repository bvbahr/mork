---
created: 2026-12-11
---

# B-NRAVTN2I7WM2HZQZ perf: one scenarios run of main at or after 840e3908 on the reference machine, to see the terrain step hold 3 ms where the breach was first seen

## Why
slice/terrain-cull's design named main's daily scenarios run after the sector cull's merge as its last confirmation, and the slice closed on its judged `frame-unsynced` deploys without it (overarching review 40, finding 4). The run that first showed the terrain step's breach has not been repeated since 840e3908, and with the slice's documents gone no other record says so.

## Notes
- It is the smallest existing run that answers this. D-DHZVLWI4XB3733HL's Why gains its figure when it is in.
- The daily timer and the anchor stay the owner's (review 35, finding 5).
