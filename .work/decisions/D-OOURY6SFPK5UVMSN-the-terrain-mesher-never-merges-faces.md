---
status: accepted
date: 2026-12-26
read_if:
  - you change how the terrain mesher makes quads, or want fewer of them
  - single pixels of sky show on the terrain
refs:
  - core/src/world/mesh.rs
---

# D-OOURY6SFPK5UVMSN The terrain mesher never merges faces

## Context
Merging neighbouring faces into long quads left single pixels of sky on the terrain, which the owner saw in play. Where neighbours are split differently, a corner of one lies on the other's edge, and the rasteriser snaps the two apart.

## Decision
Every face is a quad of its own, near and far.

## Why
- It takes the cause away. Growing the quads a little hides the gap and brings overlaps, and splitting faces to match their neighbours is work in the mesher for what merging saves.
- It is cheap: on the reference machine 5 % more mesh pages, 7 % more runs drawn and 0.2 to 0.6 ms more of the terrain's GPU time at p99, in a frame of 14 ms (2026-12-16).
- No switch in content: it would keep the fault within reach.

## Consequences
It does not make the ground watertight. Where a nearer and a coarser level meet it changes nothing.
