---
date: 2026-12-14
read_if:
  - retrying a refused or failed QUIC connect
  - a client waits on wait_idle after a connect
refs:
  - core/src/net/client.rs#join
  - core/src/net/client.rs#next_probe_retry_backoff
---

# L-6O73CHXF4XXRWPYQ A refused QUIC handshake keeps its endpoint busy for about 3 s, so each retry needs its own endpoint and a capped backoff

## Observation
A handshake the server refuses in its Initial packets never samples a round trip, so quinn closes it on the default initial RTT: about 3 s of draining that holds the endpoint. A later connection on that endpoint makes `wait_idle` wait out every refused attempt before it, and a fresh endpoint per attempt at a flat short interval piles up hundreds of draining sockets while a server stays full.

## Why it matters
Any retry of a refused connect (probe drains, reconnects, a future server browser) must open its own endpoint and back off with a cap, or a client stalls seconds or exhausts file handles. It stops being true if quinn learns to drop a refused connection without a drain period.
