---
status: accepted
importance: structural
date: 2026-12-11
read_if:
  - you change what the debug text shows or its levels
refs:
  - core/src/content/client.rs#DebugTextContent
  - content/local/client.ts
  - client/src/window_main.c#draw_text
---

# D-A3HBOSADRIICXLOX The debug text's levels are a content cycle, the owner's four, and the log gives way to the table

## Context
The owner chose two layouts of the figures, compact lines for play and a table for a closer look, and then, from shots of the built levels, the steps a key goes through (sheets `drive-calls/2026-12-10-perf-hud` and `drive-calls/2026-12-10-debug-text`; slice/perf-hud, U-GEEC7FCEUHFLLWEH).

## Decision
The debug text's levels are a cycle in the client content. The base content's is the owner's four: the state lines with the compact figures, the state lines with the table, the compact figures alone, nothing. A run for play starts at the first, a scripted run at the state lines alone. While the table shows beside the state lines, the visit's log gives way; it stays in the client's output.

## Why
The levels are taste, so a player or a mod may choose others. The table stands beside the state lines because a closer look at a stutter wants what the world was doing, the in-game time included. With the log as well the text runs past a 720-line window, and the visit's result falls off. A scripted run's start keeps the shots compared by it unmoved.

## Consequences
Another set of levels is a one-line content change; the content refuses a cycle that repeats a level or lacks play's start. The figures do no work at a level that shows none (D-IQJ6MADYRW2U22CP's rows are kept regardless), as the owner made a condition of their draw cost (`drive-calls/2026-12-10-night-floor`, debug-text-cost).
