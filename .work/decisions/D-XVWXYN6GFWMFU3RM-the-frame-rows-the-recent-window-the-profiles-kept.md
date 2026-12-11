---
status: accepted
date: 2026-12-11
read_if:
  - you change the profiling or debug text values of the client content
refs:
  - core/src/content/client.rs#MorkProfiling
  - core/src/content/client.rs#DebugTextContent
  - content/local/client.libsonnet
---

# D-XVWXYN6GFWMFU3RM The frame rows, the recent window, the profiles kept and the text's cadence are client content

## Context
The frame rows, the recent window and the profiles folder have sizes a tester wants different (slice/perf-hud, U-GEEC7FCEUHFLLWEH).

## Decision
The client's content holds the profiling group (the rows kept, the recent window's length, the profiles a player's folder keeps) and the debug text's cadence and start levels, each bounded by the core's content types. The text's cadence is at most the recent window.

## Why
Code is logic and content is moddable, so no figure of the ring or the folder is a literal. The cadence bound keeps the resident change the text shows spanning a reading, so it is never read as no change.

## Consequences
The rows kept are part of the process block the client lends (D-PSG42SGCEEZ762OS), so raising them grows the footprint the block states; the core's bounds keep it under a declared most.
