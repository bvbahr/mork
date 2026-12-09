---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you store, send, save or compute with world positions
  - you touch the camera, rendering transforms or world extents
  - you size integers for chunk coordinates on the wire or in the save
refs:
  - core/src/actors/position.rs
---

# D-NSOU4ADVCOQXUYOB Positions are integer chunk coordinates plus a local offset; the world is bounded vertically only

## Context
Review 1 (finding 9) found the position type and world extents unstated, while the sim allows floats, physics was cited in f64, and the protocol sends positions quantised relative to the chunk. The representation spreads into every system, the C API, the save and the wire, so it is cheap to fix only now.

## Decision
- In core types, on the wire and in the save, a position is an integer chunk coordinate plus an f32 offset inside that chunk. Block positions are integers.
- Rendering is camera-relative: the client converts to f32 relative to the camera, never to absolute world floats.
- Horizontally the world is effectively unbounded: chunk coordinates are wide enough that no one walks to an edge.
- Vertically the world has a fixed range, chosen with the chunk-size spike.

## Why
- Precision is the same everywhere in the world. Absolute f32 loses millimetres about 10 km out, which shows as jitter and seams; f64 hides the problem but doubles memory and bandwidth and still needs a camera-relative f32 path for the GPU.
- Chunks and blocks are already integers, and the wire already sends chunk-relative positions, so this matches what exists rather than adding a conversion.
- A vertical bound keeps skylight and worldgen finite: there is always a known top, so "nothing above here" is a fact, not a search.
- Exploration is a draw of the game, so the horizontal extent should never be felt.

## Consequences
- Arithmetic across chunk borders goes through core helpers; no system adds raw offsets across chunks.
- Physics, navigation and the composer work in chunk-local or actor-local frames.
