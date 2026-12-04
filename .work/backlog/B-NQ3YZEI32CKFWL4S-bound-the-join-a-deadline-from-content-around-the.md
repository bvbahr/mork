---
created: 2026-12-04
---

# B-NQ3YZEI32CKFWL4S Bound the join: a deadline from content around the whole handshake, and a connection cap

## Why
TODO: the need or problem, and who has it.

## Notes
perf. The server waits on next_message with no deadline before Hello and before Join, and nothing caps connections; a client that never sends Join holds a QUIC connection, a task and its buffers until the idle timeout, indefinitely with keep-alives. D-NQZOY45L24TQMRQ7 bounds tokio's and quinn's heap from content (B-7YKVF46JR7RUJEPJ). With the server reshape (B-MUUEVTDCI6YLCOR6), also test that a declined join takes no slot, once slots are a table.
- The reshape added the declined-join slot test (server/tests/handshake.rs). Joins now also wait on a semaphore for a gate with no deadline, so waiting connections are uncapped too.
