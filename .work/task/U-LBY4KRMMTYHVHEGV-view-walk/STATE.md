---
phase: execute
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

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
