---
status: accepted
date: 2026-12-11
read_if:
  - you allocate in the client outside a load
  - you change the profile capture or its write path
refs:
  - core/src/metrics.rs
  - capi/src/ffi.rs#mork_core_write_profile
  - capi/src/state.rs#write_profile
---

# D-N7PZZQLOWDUEVKMN A player's profile capture formats and prunes on mork's own Rust heap, freed before the write returns

## Context
slice/perf-hud (U-GEEC7FCEUHFLLWEH) gives the player a profile file, written on a key and on quitting a play run. Writing it formats the profile's rows and prunes old profiles, work sized by what the profile holds. The client's memory is static (D-PSG42SGCEEZ762OS), with a load's transient work the one named exception before this (D-VJ4AJBXXRDPTBKNA).

## Decision
A profile capture, asked for by the player (the profile key), formats its rows and prunes old profiles on mork's own Rust heap, in the frame it is written in. That heap is transient, freed before `mork_core_write_profile` returns, and the row it falls in is marked (capture). The always-on path (the frame's row, the boundary, the recent figures) allocates nothing. It is a transient exception beside a load's (D-VJ4AJBXXRDPTBKNA) under D-PSG42SGCEEZ762OS.

## Why
A capture is rare (a key the player presses, or a play run's end), so its cost lands in one frame, and marking that row keeps it from being read as play. A pool sized for the largest profile would hold memory all session for a moment that may never come. Freed before the call returns, the capture leaves nothing for the static block to account for.

## Consequences
An allocation on the always-on path breaks D-PSG42SGCEEZ762OS, not this exception.
