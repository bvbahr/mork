---
created: 2026-12-08
---

# B-GWTHBR3L5NCAQPUG Show that the inbox's buffers are freed from one thread at a time

## Why
The inbox's free ring is documented as fed by the API thread (core/src/inbox.rs), but the client's reader also frees buffers from the runtime when it ends (core/src/net/client.rs, `end`). If both can push at once, the single-producer ring is raced and a buffer can be lost or freed twice; if they cannot, nothing says why.

## Notes
From the overarching review of 2026-12-08 (part 4). Show that `end` never overlaps the API thread's frees and say so at both, or hand the reader's buffers back through the API thread.
