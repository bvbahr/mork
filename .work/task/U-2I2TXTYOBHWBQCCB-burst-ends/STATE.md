---
phase: finalize
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-28
success_criteria:
  - With one caller made to fall behind (400 ms at its 500th edit), the burst has no short tick, and with the fixed quarters it has.
  - A test holds the rule for the endings above and for a short tick in the middle.
  - The siege's burst (`b256`) asks its edits the same way and is judged by the same rule.
---

# task/burst-ends

## Purpose
The new ground goes to main only after a valid run of the whole load scenario. This takes away a fault of the test itself that spoils about one such run in ten.

## Scope
In: how the callers of a queued burst share its edits, and the rule for a tick short of work (`server/tests/support/world/`).
Out: the server's desk, and what the budgets allow.

## Context & constraints
A desk that is idle or short while the callers had edits to give must still fail the run. Unblocks U-4BNMJ2AID7YTGCND (slice/faceted-ground).

### Origin
Promoted from backlog: B-GV262UC64RXJISS3 The load scenario's edit burst can end unevenly and fail its own check

### Why
`p256.burst` of the whole load scenario demands that the desk is given a full tick's edits on every tick of the burst. On 2026-12-28 a run on the reference machine (building-plans at cc4cee8ee, run 20261228T205647Z-scenarios) failed on it alone: the last ticks took 44, 36 and 12 edits. The fault is the test's. Each of its four callers holds a fixed quarter of the 4,096 edits and has at most 22 out at once, so one that falls behind keeps its last edits back. Nine earlier runs had no such tick. A failed run costs 36 minutes of the reference machine, and none of its budgets is judged.

The branch `task/burst-callers` holds a start that was stopped by its review: callers take the next edit from one shared counter (5597d88b5; shared by `pursuit.rs` and `besieged.rs`), which leaves each at most one edit in hand, taken and not yet asked. Its rule for the burst's end (4eb3cab99) lets a desk pass that sits idle with up to 87 edits left, so it does not go in as it is.

With the shared counter the demand can be exact: a tick after the first is short where it took fewer than the smaller of the desk's cap and the edits left before it less one for each caller. So 44, 3, 1 passes, and 44, 0, 44, 4 and 44, 36, 12 do not.

### Done-when
- With one caller made to fall behind (400 ms at its 500th edit), the burst has no short tick, and with the fixed quarters it has.
- A test holds the rule for the endings above and for a short tick in the middle.
- The siege's burst (`b256`) asks its edits the same way and is judged by the same rule.

### Notes
The review that stopped the first start is `briefs/burst-callers-result.md` on the shelf.


## Next
-

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1 (p256 alone on gpc21, base content, 2026-12-28, one caller asleep 400 ms): with the fixed quarters 5 short ticks and the check fails (the last ticks took 23, 22 five times and 3); with the shared counter none, asleep at its 500th edit or its 1,000th (there the desk took 3, and the held edit 8 ticks later). All 4,096 edits changed a voxel each time.
- Criterion 2: `a_tick_of_a_burst_is_short_where_the_desk_took_fewer_edits_than_the_callers_could_have_asked`, eleven bursts (febf098c3).
- Criterion 3: `besieged.rs` hands its burst out with `queue_ahead` and is judged by `check_queued_burst`; b256 alone passes with a caller asleep at its 200th edit. Astra's review: nothing at medium or above, its one low mended (`briefs/burst-ends-result.md` on the shelf).
- On main since d8aeb9d69 (2026-12-30), with the new ground. Its code is that of 507250ae8, where CI, the suite on deb19 and the whole load scenario pass (slice/faceted-ground, Evidence).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
