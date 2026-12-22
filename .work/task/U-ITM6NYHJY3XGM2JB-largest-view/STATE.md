---
phase: execute
parent: U-GDMOOBYYAQMSTGHX
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - 'A client whose memory budget (the larger of 2 GiB and 1/8 of system memory), whose GPU''s buffer limit or whose server''s view distance is short of the player''s view distance joins at the largest offered view distance that fits, and is refused no chunk it asks for: module tests bind each of the three, and a world scenario phase holds the server''s'
  - The player is told what shortened the view, memory, GPU and server each in its own content line, and a session nothing fits is declined with its cause and its amount in the server's log
  - Every block is sized from the session's planned view distance, and the measured view's sessions, stores and baselines stay what they were
  - trial-view-shipped runs on the reference machine, its session block, terrain store and join stated in Evidence
---

# task/largest-view

## Purpose
A player joins any server they can play on, at the largest view their memory, their GPU and the server allow, and is told when that is less than they asked for.

## Scope
In: the design's Task 4 (the parent's DESIGN.md, Problem and Approach, "Task 4: largest-view"): the announced view distance, the offers and their load checks, the session planned within the bounds, the budget and its ledger, the fog ending at the view distance in use, the terrain store made per session, the notices and the decline.
Out: picking a view distance, coarse steps or the fog's start (task/view-settings), and ranking actors by the session's view distance (task/interest-view).

## Context & constraints
- The design is reviewed and the owner's rulings are in the parent's Log (2026-12-18): the offers, the budget's share and floor, and the server's view distance as the largest offer.
- Its session sizes were checked against the layout of 2026-12-22 and corrected there; the join stall beside them is an estimate until trial-view-shipped runs.
- The wire changes, so an older client is declined by a newer server and the other way about.

### Origin
Promoted from backlog: B-QQYOWTSUQFIPT4P3 A session that does not fit joins at the largest view distance that fits

### Why
D-VJ4AJBXXRDPTBKNA and D-CBCY4M2MH23FPM7A promise that a client whose memory budget cannot hold the server's view distance joins at the largest view distance that fits and tells the player, instead of being declined or running out of memory. Nothing does it: the announcement carries no per-client caps (core/src/announcement.rs), and the session footprint reads client content (capi/src/settings.rs).

### Notes
Merged from B-DELP6VLULURXXGPF, B-T6EVE7P5MPFQKW63 and B-QDNYNV6LQGXUH6S6 (owner, 2026-12-08: one item under shared-world, picked after avatar). One chain: the announcement carries the server's per-client caps (view distance, actors) and content identity; the session footprint is sized from the held content block and a view distance within the announced cap; the client sums its blocks' footprints against its budget (a share of system memory, never below the reference machine's) and asks for the largest view distance that fits before it gives up, and tells the player.
- Placed in shared-world's PLAN.md as slice largest-view, the slice after avatar (owner, overarching-2 sheet: plan-avatar = add).
- Deferred when shared-world closed without it (owner, 2026-12-16, sheet drive-calls/2026-12-15-horde-and-backlog, sw-unrun-slices = close-defer).
- Pulled into slice/view-and-join (U-GDMOOBYYAQMSTGHX), the owner, 2026-12-17; opened as a task there when it starts.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
The client's half (the plan through the C API, the decline, the budget, the fog, the store, the notices) on the core's half, which is on task/largest-view and read; then the code review, the gates and trial-view-shipped on the reference machine.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
