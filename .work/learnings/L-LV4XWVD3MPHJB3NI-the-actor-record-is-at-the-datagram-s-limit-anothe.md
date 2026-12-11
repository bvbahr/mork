---
date: 2026-12-10
read_if:
  - adding a field to the actor record, or changing MAX_ACTORS or the datagram size
refs:
  - core/src/protocol.rs#MAX_ACTORS
---

# L-LV4XWVD3MPHJB3NI The actor record is at the datagram's limit: another actor byte needs a decision, not a re-pin

## Observation
With task/action's last build and night's wielded item, the actor record fills the actors datagram so that MAX_ACTORS sits exactly at the floor its assert holds (eight players and the mobs around them). One more byte fails the build.

## Why it matters
The next actor field cannot be a re-pin: it needs a decision first, among a smaller field elsewhere, a second datagram, or a lower floor. Plans written before task/action (the night slice's) counted the record smaller.
The flags byte is now full (grounded, mode, incarnation: 1 + 2 + 5), since the movement mode took two of the incarnation's bits (D-WVI7RZ4E2DOVIKAN).
