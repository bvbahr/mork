---
date: 2026-12-23
read_if:
  - you compare two builds' frame times on the reference machine
refs:
  - client/src/visit.c
---

# L-EAYQPGZKJMTUCDQH One build's terrain p99 spreads by about 1 ms between runs, so three runs a side name no cause

## Observation
In frame-eyes one build gave a gpu-terrain p99 of 5.1 to 6.1 ms over five runs. Two rounds of three paired runs seemed to show the slopes' shader costing half a millisecond; ten runs in turn, judged by medians under a rule fixed first, showed it did not.

## Why it matters
A rise of 5 to 10 % in a p99 cannot be shown, nor its cause picked, from two or three runs a side. Run the builds in turn, five each, and fix the rule before looking.
