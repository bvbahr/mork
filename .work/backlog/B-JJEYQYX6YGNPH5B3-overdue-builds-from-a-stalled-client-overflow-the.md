---
created: 2026-12-08
---

# B-JJEYQYX6YGNPH5B3 Overdue builds from a stalled client overflow the input queue

## Why
A client that stalls and then catches up sends a burst of overdue inputs; one that carries a build keeps its place, but the player's queue has room for one overdue input, so the rest of the player's builds are rejected as by a full queue and the blocks they placed never appear.

## Notes
An overdue input that carries a build keeps its place in the player's queue (`server/src/pilot.rs#receive`), but `input_room` (`server/src/sim.rs`) sizes the queue for one overdue input. A burst of overdue builds from a stalled client fills it and the rest are refused as for a full queue. Size the room for it, or say why refusing them is right.
