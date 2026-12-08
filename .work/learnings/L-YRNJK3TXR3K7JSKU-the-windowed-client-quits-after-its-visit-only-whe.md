---
date: 2026-12-08
read_if:
  - you script a windowed client run
  - a window UI scenario hangs to its timeout
refs:
  - client/src/window_main.c
  - scripts/window-ui.sh
---

# L-YRNJK3TXR3K7JSKU The windowed client quits after its visit only when given --shot

## Observation
The windowed client stays open after its visit is done unless it is given --shot, after which it saves the shot and quits. A scripted run that only joins and clicks, with no --shot and no quit click, hangs until its timeout kills it.

## Why it matters
The hang looks like a client stuck in its visit; a window UI scenario ends with a quit click or a --shot.
