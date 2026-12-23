---
status: accepted
date: 2026-12-23
read_if:
  - you change when a client gives up on a server
  - you add a wait to the client's visit
refs:
  - client/src/visit.c#visit_step
---

# D-FTRQ4MAX4PB47X4V A client opened to play gives up on a join only after a whole limit without a chunk

## Context
A client opened to play failed its visit when the whole view had not settled within the visit's limit, although the player was joined and chunks still came. A weak machine or a long view distance met that limit in ordinary play.

## Decision
Once joined, a client opened to play is given up on only when no chunk has been taken in for a whole limit. Scripted runs keep a bound on the whole wait.

## Why
How long a view takes depends on the machine and the view distance, while a server that has gone silent is silent at any speed. Ticks and meshing are no sign of progress: a server that ticks and sends no chunks never fills the view. The count is of chunks taken in, which only rises, since the number held also falls. A scripted run that hangs must end, so its bound stays.

## Consequences
- A server that sends a chunk now and then holds the client in the loading view for as long as it does so; the player can leave.
- Before the join, the fetch of the content included, the limit is still on the whole wait.
