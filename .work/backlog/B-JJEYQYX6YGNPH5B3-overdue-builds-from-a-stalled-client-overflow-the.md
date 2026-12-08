---
created: 2026-12-08
---

# B-JJEYQYX6YGNPH5B3 Overdue builds from a stalled client overflow the input queue

## Why
TODO: the need or problem, and who has it.

## Notes
An overdue input that carries a build keeps its place in the player's queue (`server/src/pilot.rs#receive`), but `input_room` (`server/src/sim.rs`) sizes the queue for one overdue input. A burst of overdue builds from a stalled client fills it and the rest are refused as for a full queue. Size the room for it, or say why refusing them is right.
