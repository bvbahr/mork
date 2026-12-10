---
date: 2026-12-10
read_if:
  - you write a scenario with a stalled or misbehaving test peer
refs:
  - server/tests/scenarios/cache.rs#peer_runtime
---

# L-DMBVMOA7K6QLJUEC A test peer on a current-thread runtime sends only inside block_on

## Observation
What a peer on a current-thread tokio runtime writes in one block_on stays in quinn's buffers until the next, so a stalled-peer scenario on one stalled at the wrong step (the server saw no control stream, not a closed window) and passed without the fix.

## Why it matters
Stalled-peer scenarios run their peers on a multi-thread runtime of one worker, and are checked to fail without the fix they guard.
