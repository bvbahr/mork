---
created: 2026-12-08
---

# B-JJEYQYX6YGNPH5B3 Builds that ride an input the server does not apply: room for overdue ones, and lost ones counted

## Why
A client that falls behind and then catches up sends a burst of overdue inputs; one that carries a build keeps its place, but the player's queue has room for one overdue input, so the rest of the player's builds are rejected as by a full queue and the blocks they placed never appear. A build on a refused input is counted only as inputs_refused, so builds lost this way hide among other refusals.

## Notes
An overdue input that carries a build keeps its place in the player's queue (`server/src/pilot.rs#receive`), but `input_room` (`server/src/sim.rs`) sizes the queue for one overdue input. A burst of overdue builds from a client that fell behind fills it and the rest are refused as for a full queue. Size the room for it, or say why refusing them is right. Merged from B-H7GOXVVDLYU2I7N4.
- A refused input (server/src/pilot.rs, Received::Refused) counts inputs_refused (server/src/stats.rs) whatever it carried, and a build on it is lost uncounted. Count builds lost to a refused input apart, beside the builds' Denied counts.
