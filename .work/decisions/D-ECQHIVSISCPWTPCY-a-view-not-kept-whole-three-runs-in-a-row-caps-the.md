---
status: accepted
date: 2026-12-11
read_if:
  - changing how the view trial reads a void rung run
  - changing the limits walk's stop rule or its caps
refs:
  - tools/harness/src/trial/walk.rs#attempt
  - tools/harness/src/trial/logs.rs#unwhole
  - tools/harness/src/trial/rung.rs#void_outcome
---

# D-ECQHIVSISCPWTPCY A view not kept whole three runs in a row caps the view trial

## Context
The view trial's rung run is void when its measured window closes with the view not whole (the frame judge), so a view too far for the machine to keep whole would end the trial void after three runs, not as a limit. The join cap already reads the analogous case, a window that never opened, as a limit.

## Decision
A view rung run void only because its window closed with the view not whole, on a host its own gate found quiet, is run again as any void; the third such in a row at a rung caps the view trial, `capped-whole`.

## Why
Three, not one: the reading rests on one sample at the window's close, of a cause no run has shown, with no budget behind it. On one run, a rerun that would heal could become a limit that stops the ascent or overrides a settled budget limit; three in a row keeps the Stop rule of the limits design and still ends the trial as a limit, so it says where the machine's view ends. `capped-join` keeps its single run: its window waited the longest wait, 60 s of the view not filling, and a join past it breaks the 5 s join budget anyway. A window also short of its frames stays void, as too few frames is not the view's alone.

## Consequences
Until a run's client and server status reach the driver, `capped-whole` can read a client or server that failed with the view not whole as the machine's view limit (B-NDUF6IGMNBTIMFDF, not pursued); three in a row makes it less likely, not impossible. A cap at the lower boundary rung during Confirm comes out unsettled, as for every cap kind (B-WE6BMSOP6SZZ4XLC, not pursued).
