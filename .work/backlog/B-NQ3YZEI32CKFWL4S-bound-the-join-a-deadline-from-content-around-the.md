---
created: 2026-12-04
---

# B-NQ3YZEI32CKFWL4S Bound the join: a deadline from content around the whole handshake, and a connection cap

## Why
A connection that never sends Hello, or never sends Join after the announcement, holds a task and quinn's buffers with no deadline, indefinitely under keep-alives, so a client can hold server memory outside the block (D-NQZOY45L24TQMRQ7).

## Notes
perf. The server waits on next_message with no deadline before Hello and before Join (server/src/session.rs). The wait for a gate already has one, join_patience_ms (identity), and the declined-join slot test exists (server/tests/handshake.rs). The connection cap is B-7YKVF46JR7RUJEPJ's listener refusal. Put a deadline from content around Hello and Join.
