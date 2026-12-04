---
created: 2026-12-04
---

# B-7YKVF46JR7RUJEPJ Bound tokio's and quinn's heap from content

## Why
TODO: the need or problem, and who has it.

## Notes
perf. Before slice 13: the listener refuses past the player capacity, stream windows and datagram buffers come from content, and pooled Bytes are tried; measure per B-HFQL4VYHNZAJF3MU. The named exceptions of D-NQZOY45L24TQMRQ7 are unbounded today.
