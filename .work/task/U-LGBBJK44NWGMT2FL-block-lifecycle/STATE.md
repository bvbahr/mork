---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - One accepted decision names the blocks (process, content, session or others), what sizes each, its footprint call, and when it freezes, and supersedes the sentences it replaces
  - B-ROC5CRF2MRSSRUMF is closed or folded, and no record still contradicts the decision
  - The decision says how the world slice's session block fits, and what (if anything) it must change, as backlog
---

# task/block-lifecycle

## Purpose
One decision on the client's memory blocks that slices 3 to 5 build on without rework

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-CQZQRHKMFYTFEDRM Decide the block lifecycle before slice 3: which blocks, sized from what, frozen when

### Why
Four records disagree on the client's memory blocks (D-WAITJHUJJGGWCIPM's one block, D-AHGQ7ATNXARUGNTS's session block, D-PSG42SGCEEZ762OS's freeze after content loads, B-ROC5CRF2MRSSRUMF), and slices 3, 4 and 5 each define a part; whichever merges second reworks the first. Whole-picture review F1 (.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-whole-picture.md).

### Notes
One decision replacing the "one block" sentence and closing B-ROC5CRF2MRSSRUMF: the blocks (process, content, session), each one's footprint call and what sizes it, where the freeze is, and whether "estimate plus N%, clamped" survives declared capacities.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- D-VJ4AJBXXRDPTBKNA recorded (Opus draft, read against the world branch and main's state.rs). Amended the sentences it replaces in D-WAITJHUJJGGWCIPM, D-PSG42SGCEEZ762OS (title too), D-AHGQ7ATNXARUGNTS and D-CBCY4M2MH23FPM7A, the composer item and the milestone plan's slice 5; B-ROC5CRF2MRSSRUMF answered by the content block and dropped. The world branch's session block fits as the session block; its follow-ups are backlog B-NM7PKKTUHM2WPBKO (heap into blocks, after merge), B-T6EVE7P5MPFQKW63, B-DELP6VLULURXXGPF, B-H7WQF7SAJOMQ55JR, B-QDNYNV6LQGXUH6S6, B-WJXZDGOVFF6R4WDU; whether session end blocks or happens inside connect is checked in the world re-review.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] - [x] decision: D-VJ4AJBXXRDPTBKNA the three blocks
- [x] backlog: six follow-ups listed in Evidence
- [x] perf: a design task with no code; its perf consequences are B-NM7PKKTUHM2WPBKO and B-WJXZDGOVFF6R4WDU, both marked perf
- [x] process: owner calls (budget off rob1, what a player sees when a session does not fit) go on the next drive sheet

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 phase execute → finalize
