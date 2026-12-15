---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - the server admits connections up to `capacity.players + capacity.joins_in_flight` (the owner's choice, spare places), and a player whose link died takes their session over at a full server at once
  - a stranger past the player count is declined as full at the seat check
  - D-LXIQ4QTCORFCS2HI is amended to the new bound on serving tasks
  - 'A test written first and seen to fail on main: at a full server, a player whose link died without a goodbye takes their session over at once'
  - A stranger past the player count is declined as full at the seat check, tested
  - Connections are bounded by capacity.players + capacity.joins_in_flight; D-LXIQ4QTCORFCS2HI is superseded or amended to that bound
  - check, analysis and timeout 10m mise run test pass on the branch tip
---

# task/dead-link-place

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-QDQDREYDYFAKGPN6 A player whose link died cannot take their session over at a full server

### Why
A session whose link dies without a goodbye keeps its connection place until the idle timeout. At a full server, the same player's reconnect is refused before the server knows who they are, so the player cannot take their session over at once, as D-PGXHPDFUMPM7NPDX promises. Letting them in means allowing more connections than players, which bounds serving tasks differently than D-LXIQ4QTCORFCS2HI does. That is the owner's capacity call.

### Done-when
- the server admits connections up to `capacity.players + capacity.joins_in_flight` (the owner's choice, spare places), and a player whose link died takes their session over at a full server at once
- a stranger past the player count is declined as full at the seat check
- D-LXIQ4QTCORFCS2HI is amended to the new bound on serving tasks

### Notes
- Sheet: drive-calls/2026-12-14-rejoin-seat.ask.json on the shelf, question dead-link-place.
- Found in task rejoin-seat (U-4CCJ5T4OA3TKCWB2), which fixed the orderly-end case.
- Question moved to sheet /opt/coding/share/mork/drive-calls/2026-12-15-owner-gates.ask.json (dead-link-place), with a reserve option and the 10 s lockout stated; sheet 2026-12-14-rejoin-seat closed.
- Owner, 2026-12-15, sheet 2026-12-15-owner-gates (dead-link-place = spare-places): let them in; allow capacity.players + joins_in_flight connections, so the player takes their session over at once and strangers past the player count are declined as full at the seat check; D-LXIQ4QTCORFCS2HI is amended with the change.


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
- 2026-12-15 phase initialize → execute
