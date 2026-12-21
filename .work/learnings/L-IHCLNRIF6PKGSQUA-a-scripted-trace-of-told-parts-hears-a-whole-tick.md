---
date: 2026-12-21
read_if:
  - you write a loss or reordering test of the actors' wire
refs:
  - capi/src/remotes/tests.rs#Trace
  - server/src/told.rs
---

# L-IHCLNRIF6PKGSQUA A scripted trace of told parts hears a whole tick before it reconciles, and loses whole packets, or it proves schedules that cannot happen

## Observation
The client's pump takes every datagram there is and reconciles once. A helper that reconciled after each part hid a bug where an actor expired and was told again within one pump, and one that dropped a single record of a packet passed a schedule the sender never makes, since a record rides with the others of its part.

## Why it matters
The expiry horizon is derived from a loss trace, so a trace the wire cannot produce gives it false support.
