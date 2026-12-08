---
created: 2026-12-08
---

# B-HDOSFV24TISTWNTZ MIN_OUTBOX counts the column digests and leaves room for an edit

## Why
MIN_OUTBOX (core/src/content/server.rs) is 4, documented as "a tick sends its tick, its actors and its digests, and an edit another", but tell (server/src/sim.rs) sends up to four a tick on its own: the tick, actors, digests and column digests. A floor of 4 leaves no room for the edit it promises, so content at the floor drops a client's datagrams on a tick with an edit.

## Notes
From the second overarching review of 2026-12-08 (part 4, A3). Name column digests in MIN_OUTBOX's doc, the floor's test message and tell's doc, and raise the floor to 5.
