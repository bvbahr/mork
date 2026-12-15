---
phase: initialize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - 'TODO: observable outcome that proves this unit is done'
---

# task/server-full-early

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-FAF4YASKH62RQNCG Tell a joining client the server is full before its content stage

### Why
Since D-YQ7DUUPOZY6J7B5R a full server admits up to `capacity.joins_in_flight` connections past the seats, so that a player whose link died can take their session over. A stranger among them is handshaken, announced and may fetch the whole content payload before the seat check declines it as full. Telling it the server is full earlier, at the announcement or before the content stage, would save that bandwidth and the stranger's wait. The cost is bounded today (at most `joins_in_flight` at a time, each within the join patience), so this is a saving, not a fix.

### Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

### Notes
- owner (review57 sheet, 2026-12-15): next.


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

## Log
- 2026-12-15 initialized
