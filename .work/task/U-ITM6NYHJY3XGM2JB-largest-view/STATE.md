---
phase: finalize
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
Merged bd5db79b; close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criteria 1 to 3: 046b2124 on the build host, 2026-12-22: check and analysis pass, the full suite passes (1936, 22 skipped, its time not judged); eight faults put in one at a time were each seen to fail a test. The code review ended with nothing open. The measured baselines were not measured again.
- Criterion 4: `mise run deploy U-ITM6NYHJY3XGM2JB frame-unsynced trial-view-shipped` at 69a3f89f, on the reference machine, 2026-12-22, others 0.7 % of the CPU (at most 7 counts), at 128 by 96 m:
  - session block 353,511,168 bytes (the design's table: 354 MB); resident 502 MB once it is frozen;
  - terrain store 148.8 MB on the GPU, worked out, though the client's join log prints it: 60,792 pages (`ClientTuning::mesh_pages` at the finest coarse option offered) of 816 bytes, three times over with the staging buffers;
  - join: joined 147 ms after connecting, the first chunk at 255 ms, meshed near the player at 3.75 s, playable at 5.89 s. The stall of the block's init has no mark of its own, so the design's 78 to 187 ms stays an estimate;
  - 136.4 frames a second over 20 s with sync off; GPU p99 6.85 ms, terrain 5.25 ms, frame CPU p99 2.5 ms; 27,225 chunks held, 28,229 pages in use.
- The owner, 2026-12-22 (sheet view-and-gates): view-words = keep; what-the-server-hears = needs-only: a decline tells the server what the world needs and which limit it passed, nothing of the player's computer.
- task/view-told c1539be4, 122c88ee, 3e527a9b: the server is told the need and the limit's name, for the view distance and for the content; every text a decline sends was audited; check, analysis and the suite (2008) pass.
- astra's review of 3e527a9b: MERGE, one low finding let go (the handshake test's digits could turn up in a random fingerprint, about 1 in 300,000).
- Merged bd5db79b (counted 1 of 3 since the review at 04bb9a2e): branch CI 51247799077 and main's 51250384781 green. With it the text of snap_m says that a teleport is placed too.

## Harvest
- [x] backlog: `client/src/light_check.c` empties the GL error queue without a bound (only under `--check-light`)
- [x] backlog: `glow-cave-day` did not settle on main in one run with software rendering
- [x] backlog: the commit hook does not type check the UI, so a Luau type error is first seen by the suite
- [x] backlog: 160 by 96 and 184 by 96 m were never run on the reference machine, nor what a leave costs a server's tick at 184 by 96
- [x] backlog: nothing times how long the session block's init stalls the join (the store's bytes are in the client's join log)
- [x] backlog: `window-ui` gained two client visits (a short memory, a refused store) that no counted run has timed, as the measuring host's governor voids one (review 75, finding 3)
