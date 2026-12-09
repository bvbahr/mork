---
date: 2026-12-09
read_if:
  - you change how shared content is read or loaded at start
  - you weigh the cost of the one load
refs:
  - core/src/content/shared.rs#SharedContent
---

# L-VBYPOHYOLHBIRE2H Reading the shared content through one payload left the client's start-up content marks unchanged

## Observation
Reading the shared content through one payload (task/one-load, `SharedContent`) left the client's start-up content
marks unchanged within spread on the reference machine: content-footprint 13.2-14.6 ms before (main 0017d4b8),
13.1-13.7 ms after (f672ac58); content-load 10.2-10.4 ms before, 10.3-10.5 ms after; two interleaved frame runs a
side (`mise run deploy U-YKWVDXJ6W24RJJEQ frame`). The server's start was not measured: the frame run prints no mark
for it.

## Why it matters
Building the payload (each shared file read and length-prefixed) and parsing every shared file in the one load,
dolls.json included, costs nothing measurable at start, so later steps (the content block, the cache) need not
avoid the one load for speed. The server's start time has no mark yet; a claim about it needs one first.
