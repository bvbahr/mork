---
status: accepted
date: 2026-12-11
read_if:
  - you read or change the heap columns of the frame rows
refs:
  - capi/src/timings.rs#FrameRow
  - client/src/platform.c#resident_bytes
---

# D-3VDU7EYUH6OTQACC A row's live bytes are the frame's end, its resident bytes the last reading carried

## Context
A frame's row holds the heap's counts beside its timings (slice/perf-hud, U-GEEC7FCEUHFLLWEH). Allocations, frees and bytes are the frame's growth; live and resident bytes are levels, and the resident bytes are a system call the client makes at the text's cadence.

## Decision
A row's live bytes are the process's at the frame's end, and its resident bytes the last reading, carried in every row until the next; a row before the first reading, or after the timings are cleared until the next one, holds none.

## Why
A level differenced per frame says nothing a reader wants; the level itself shows a leak or a settle. Reading the resident set each frame would put a system call in every frame for a figure that moves slowly.

## Consequences
The resident bytes are read at every level of the debug text, hidden included, so a profile's rows hold them whatever the text showed; that read, and the row and boundary each frame, are what runs while the figures are hidden. A reader takes the resident bytes as a level that moves at the text's cadence, never as a frame's change; the resident set also shows what the counting allocator cannot see, C's malloc in the graphics driver and sokol.
