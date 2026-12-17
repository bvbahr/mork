---
created: 2026-12-08
priority: '2'
---

# B-QQYOWTSUQFIPT4P3 A session that does not fit joins at the largest view distance that fits

## Why
D-VJ4AJBXXRDPTBKNA and D-CBCY4M2MH23FPM7A promise that a client whose memory budget cannot hold the server's view distance joins at the largest view distance that fits and tells the player, instead of being declined or running out of memory. Nothing does it: the announcement carries no per-client caps (core/src/announcement.rs), and the session footprint reads client content (capi/src/settings.rs).

## Notes
Merged from B-DELP6VLULURXXGPF, B-T6EVE7P5MPFQKW63 and B-QDNYNV6LQGXUH6S6 (owner, 2026-12-08: one item under shared-world, picked after avatar). One chain: the announcement carries the server's per-client caps (view distance, actors) and content identity; the session footprint is sized from the held content block and a view distance within the announced cap; the client sums its blocks' footprints against its budget (a share of system memory, never below the reference machine's) and asks for the largest view distance that fits before it gives up, and tells the player.
- Placed in shared-world's PLAN.md as slice largest-view, the slice after avatar (owner, overarching-2 sheet: plan-avatar = add).
- Deferred when shared-world closed without it (owner, 2026-12-16, sheet drive-calls/2026-12-15-horde-and-backlog, sw-unrun-slices = close-defer).
- Pulled into slice/view-and-join (U-GDMOOBYYAQMSTGHX), the owner, 2026-12-17; opened as a task there when it starts.
