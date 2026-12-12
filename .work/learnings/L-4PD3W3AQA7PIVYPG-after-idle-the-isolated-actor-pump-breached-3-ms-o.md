---
date: 2026-12-12
read_if:
  - investigating actors-pump spikes or comparing pump bench paces
refs:
  - server/tests/world.rs#counted
---

# L-4PD3W3AQA7PIVYPG After idle the isolated actor pump breached 3 ms on extra cycles per instruction

## Observation
After 5 ms idle on the reference machine, the isolated pump sometimes took twice its median at 192 and 256 actors: zero to five breaches of 3 ms per 20,000 pumps. At 8b8614d4e5 all six breaches in the first counted run cost more cycles per instruction at nearly normal effective GHz, with little change in instructions. The repeat had none. Back to back, slow pumps mainly cost more CPU time per cycle.

## Why it matters
Idle pacing changes the tail as well as the median (L-G7PS3MIVRPPJ5CTQ). The six samples fit stalls better than extra work or a clock drop, but user cycles per charged CPU time are not a clock reading. Neither crowd window with scheduler counts breached 3 ms. The bench establishes neither the cause of the extra cycles nor that they explain the crowd's worst frames (B-Y2USTBOURUFGQ3NX).
