---
date: 2026-12-12
read_if:
  - a test depends on a link conditioner dropping a datagram
refs:
  - server/tests/world.rs#clients_agree_on_every_chunk_after_edits_on_a_lossy_link
  - test-support/src/wall.rs#HangGuard
---

# L-OJPOCCNQOQVTWHVY A lossy link does not guarantee a particular repair

## Observation
The same short edit script exercised refetches in repeated local runs and none in CI. A loss rate does not promise that any particular edit will be lost.

## Why it matters
A test of repair needs the outcome, not a fixed number of chances. Reusing bounded inputs until the outcome appears avoids both a lucky pass without coverage and exhaustion of the fixture. A hang guard exposes missing progress; agreement still matters on every attempt.
