---
date: 2026-12-08
read_if:
  - a test asserts no session ended lost
  - you write a scenario with a test_peers client
refs:
  - core/src/net/test_peers.rs#InputWriter
  - server/src/session.rs#serve
---

# L-DWIWCXT426VUQH5J A test peer dropped without a goodbye ends its session as lost

## Observation
Dropping a test_peers client (InputWriter, Stalled) closes its connection without a Bye, and the server counts a connection that ends without one as a lost session. A test that drops its client and then reads the server's stats races that close: it failed 1 run in 200 on CI's kind of load, and every time with a short pause before the read.

## Why it matters
Read the stats a "no session lost" assert checks while the client is still held, or end the client with a goodbye first.
