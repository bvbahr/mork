---
created: 2026-12-08
---

# B-UFHUBB5Q6G5HGA45 One word for wanting a chunk, and held apart from resident

## Why
One relation has five words: the client wants, the server keeps a Subscription and Follows, content caps max_subscriptions, stats say chunks_followed, server prose asks, and the client lets go where the wire says Unwant. The client's chunks_resident sits beside columns_held while the server's Residency is a different mechanism, and held also means a stalled step or build. A reader cannot tell one peer's chunks from the other's, or a holding from a stall.

## Notes
From the overarching review of 2026-12-08 (part 3, N5 and N6). Suggested: the client wants and the server follows (Subscription and max_subscriptions follow suit); the client's chunks are held and the sim's are its reach (settled below); steps_held and builds_held become stalled. "Interest" stays the actors' range, so server/tests/interest.rs, which tests the view distance, is renamed. slice/fit, which rewrote the replica, and the owner's calls on view and the held volume (task/naming-calls) are on main.
- The words already called, and the verb rule, are D-WBK5FRXWG7ZVCJJW; a word this item settles is added there (overarching review 3, R3-A1).
- Settled (owner, overarching-3 sheet, sim-hold-word = reach; D-WBK5FRXWG7ZVCJJW): the chunks the sim keeps around a player are the sim's reach, as `ServerWorldContent::sim_reach_chunks` has it, not "resident" and not "the sim's hold". The naming coder renames "the sim's hold" in server/src/residency.rs, server/src/sim.rs, core/src/world/coords.rs, core/src/world/table.rs and server/tests/world.rs. With "the sim's hold" gone, a hold is only the stalled step; this item's suggestion that steps_held and builds_held become stalled still parts them from the client's held volume. "Residency" stays the module's name for the mechanism (server/src/residency.rs), not a word for the chunks.
