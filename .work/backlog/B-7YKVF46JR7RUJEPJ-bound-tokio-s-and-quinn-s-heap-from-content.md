---
created: 2026-12-04
---

# B-7YKVF46JR7RUJEPJ Bound tokio's and quinn's heap from content

## Why
D-NQZOY45L24TQMRQ7 lets tokio's and quinn's heap be the one allocation outside the server block, bounded from content. It is unbounded today, so connections and traffic can grow the server's memory past anything the block states, and a hostile client chooses how far.

## Notes
perf. Before slice 13: the listener rejects connections past the player capacity, stream windows and datagram buffers come from content, and pooled Bytes are tried; measure per B-HFQL4VYHNZAJF3MU. This is also the budget for that third-party heap.
- Quinn's receive path allocates about twice per datagram received, client and server (server/tests/allocation.rs; was B-QT3VLXEBVDOZI5X5): part of what the bound covers.
- The network runtime copies each datagram it sends (a Bytes::copy_from_slice, counted by server/tests/allocation.rs); the sim and generation threads allocate nothing and each client's outbox is fixed. Merged from B-KW4EBVR2F5X5OMTY.
- The connection cap, the listener rejecting connections past the player capacity, came here from the join-deadline item, whose deadline D-KYR4DJWGXA6T6D4N delivered.
