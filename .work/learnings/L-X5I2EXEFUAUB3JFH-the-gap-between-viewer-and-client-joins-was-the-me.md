---
date: 2026-12-12
read_if:
  - you compare join_to_playable with the C client or with older viewer runs
refs:
  - server/tests/support/world.rs#Opening
  - client/src/visit.c#listen_step
---

# L-X5I2EXEFUAUB3JFH The gap between viewer and client joins was the meshing tail

## Observation
In the reference machine's world runs at 0f3553ba the near part of the view distance was drawn well before all wanted chunks were held. Finishing the distant meshes took about two seconds more after held, enough to explain the old viewer's apparent penalty beside the C client without blaming the crowd.

## Why it matters
The earlier viewer charged that tail to the join; the client did not. Matching both to held (D-CBCY4M2MH23FPM7A) corrected the comparison, not the speed. Neither the order of drawing the near part and held nor the size of the tail is guaranteed at another view distance or worker load.
