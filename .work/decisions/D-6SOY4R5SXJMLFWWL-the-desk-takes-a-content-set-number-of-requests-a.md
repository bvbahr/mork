---
status: accepted
date: 2026-12-05
read_if:
  - you change the edit desk or what an edit costs the tick
refs:
  - core/src/content/server.rs#ServerWorldContent
---

# D-6SOY4R5SXJMLFWWL The desk takes a content-set number of requests a tick, sized to the costliest edit

## Context
The desk let one tick take every waiting edit, and roof ticks reached 160 ms on rob1. An edit that first touches a chunk generates it on the sim thread, about 190 µs on rob1, the costliest edit there is.

## Decision
The desk takes at most `desk_requests_per_tick` requests a tick, a content value, first in first out; the rest wait for the next tick. The base set's cap is 24, sized so a tick of edits that each generate a fresh chunk stays under the 8 ms tick p99.

## Why
The tick budget holds whatever players do; a cap moves only where tick boundaries fall, so edit order, fairness and determinism are unchanged.

## Consequences
- Laying 4096 voxels takes 6.7 s on rob1 rather than 4.6 s at 32.
- The worst case is thin: 7.3 of 8 ms on rob1 when the cap was set, and up to 8.1 ms since on a loaded host (B-5MJ655G37MPYXPNP), so a slower host or costlier generation wants a lower cap. The cap is set again from a re-measurement on a quiet reference machine under the CPU tick clock (owner, 2026-12-08), not from a loaded host's number.
