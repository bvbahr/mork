---
created: 2026-12-08
---

# B-JJEYQYX6YGNPH5B3 Builds that ride an input the server does not apply: room for overdue ones, and lost ones counted

## Why
A client that falls behind and then catches up sends a burst of overdue inputs; one that carries a build keeps its place, but the player's queue has room for one overdue input, so the rest of the player's builds are rejected as by a full queue and the blocks they placed never appear. While `61a73bab` (`predict-build` sub-step 1) added `ServerStats::builds_stalled` and per-seat `BuildOutcome::Dropped` / `BuildOutcome::Refused` wire spans, a build on a refused input is still counted server-side only as `inputs_refused`, so builds lost this way hide among other refusals.

## Notes
An overdue input that carries a build keeps its place in the player's queue (`server/src/pilot.rs#receive`), but `input_room` (`server/src/sim.rs`) sizes the queue for one overdue input. A burst of overdue builds from a client that fell behind fills it and the rest are refused as for a full queue. Size the room for it, or say why refusing them is right. Merged from B-H7GOXVVDLYU2I7N4.
- `61a73bab` added `ServerStats::builds_stalled` (`server/src/stats.rs#ServerStats`, `server/src/sim.rs`) and per-seat `BuildOutcome::Dropped` / `BuildOutcome::Refused` wire spans (`server/src/pilot.rs`), leaving `input_room` sizing and a server-side `builds_refused` counter (`server/src/sim.rs#Sim::take_inputs` still increments only `inputs_refused` on `Received::Refused`). Count builds lost to a refused input apart on the server, beside the builds' Denied and Stalled counts.
