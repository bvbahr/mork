---
status: accepted
date: 2026-12-11
read_if:
  - you change when a profile is written or what the recent figures count
refs:
  - capi/src/timings.rs#Timings::mark_capture
  - capi/src/timings.rs#FrameRing::walk_window
---

# D-5QPEDHF3UKEQ3AYX The frame a profile is written in is marked, and the recent figures pass it over

## Context
Writing a profile stalls the frame it is written in (slice/perf-hud, U-GEEC7FCEUHFLLWEH; D-N7PZZQLOWDUEVKMN).

## Decision
The key's profile is written as the frame after the asking one begins, and that frame's row is marked the capture's. The debug text's recent figures pass a marked frame over, its time included, and the harness's reader passes a key's capture over.

## Why
So the frame rate and the worst frame shown are the game's, not the stall of measuring it, and a profile holds the asking frame whole.

## Consequences
A quit's profile is written after its last frame, so the reader takes that row by the profile's cause (D-LW2OXSGM5EGUZVDO).
