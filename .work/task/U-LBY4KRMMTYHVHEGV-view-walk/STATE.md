---
phase: finalize
parent: U-GDMOOBYYAQMSTGHX
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - 'Measured at the shipped view distances and per-pump limits: how much of the view a player moving in a straight line, walking and at the fastest they can go, leaves unasked for, and for how long'
  - If any of it starves, a test walking a straight line sees every ring reached within a stated bound, and fails on the walk as it was; if none does, the task ends with that recorded
  - Nearest chunks still come first, and a pump does no more work than its limits allow
---

# task/view-walk

## Purpose
Far ground fills in while a player keeps moving, and not only once they stop.

## Scope
In: the order in which the client's replica asks for the chunks of its view after the centre has moved.
Out: how fast the server sends chunks, and the settings of the view.

## Context & constraints
`Replica::look_from` sets the walk back to ring 0 each time the centre changes chunk. How much a pump does is client content (D-H5IHV2IDAGC7ZF3S).

### Origin
Promoted from backlog: B-ZNXGOICAW5UTVY32 The view distance's held-again walk restarts when the centre moves, starving the outer chunks

### Why
core/src/replica.rs#look_from resets the walk of the view distance (ring and position) each time the centre changes, so a player who keeps moving has the nearest rings looked at again and again while the outer ones wait; far terrain fills late, or not at all, during a long walk.

### Notes
Resume the walk from where it was, offset by the move, or walk the new rings first; a test walking a straight line long enough should show every ring reached.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Merged 8f7ee5df (counted 1 of 3 since the review at 9c8fa4d8; branch CI run 51137462404, main's CI green). Chunks of the view left unasked for at worst, simulated on the client's replica at the shipped limits, before and after: walking 5 m/s, none at any shipped view either way. Flying 10 m/s at 30 fps: 1,207 to 0 at 160 m, 9,290 to 0 at 184 m. Noclip 20 m/s at 60 fps: the same figures. Noclip 20 m/s at 30 fps: 9,414 to 2,887 at 128 m, 20,011 to 10,941 at 160 m, 27,180 to 18,538 at 184 m; what is left there, and in falls, is the limit of changes a pump may make (held_changes, 128), not the walk's order.
- Bound, written before the runs: the view passed over once, and one step's chunks wanted, within the pumps between two steps. Tests in the replica: a_view_distance_that_keeps_moving_has_every_ring_of_it_wanted_in_time (fails on the old walk), a_walk_goes_past_what_was_walked_and_gives_the_rest_nearest_first, a_walk_recentred_part_way_round_a_ring_still_gives_every_chunk_not_given_and_kept. Runs against a server under varying load settled nothing either way.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
