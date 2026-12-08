---
created: 2026-12-04
---

# B-KW4EBVR2F5X5OMTY World::tick's wire buffer allocates every few ticks

## Why
The network runtime's heap is the server's one unbounded allocation (D-NQZOY45L24TQMRQ7), and a copy per datagram sent is churn B-7YKVF46JR7RUJEPJ's bound has to cover.

## Notes
perf. Found by the instruments task's allocation test.
- Narrowed by the reshape: the sim and generation threads allocate nothing, and each client has a fixed outbox; what is left is a Bytes::copy_from_slice per datagram on the network runtime (server/tests/allocation.rs counts it).
