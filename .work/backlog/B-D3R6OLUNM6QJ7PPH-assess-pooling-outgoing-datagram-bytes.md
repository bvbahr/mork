---
created: 2026-12-12
---

# B-D3R6OLUNM6QJ7PPH Assess pooling outgoing datagram bytes

## Why
Perf. The network runtime copies each outgoing datagram. The fixed sim outbox and Quinn's queue limits bound different resources; neither removes that copy.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
Measure the copy in `server/src/session.rs#serve` before changing it, and assess pooled Bytes only if the cost warrants it. A pool must keep storage valid for as long as Quinn retains references, without stalling the sim. Pooling is not needed to enforce the existing transport credit limits. Use `server/tests/allocation.rs` and B-HFQL4VYHNZAJF3MU for attribution.
