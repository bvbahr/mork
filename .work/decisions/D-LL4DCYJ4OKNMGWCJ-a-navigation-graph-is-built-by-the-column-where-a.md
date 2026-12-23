---
status: accepted
importance: structural
date: 2026-12-23
read_if:
  - you change when a navigation graph is built, what an edit marks stale, or the route budget
refs:
  - server/src/nav/graph.rs#GraphPool
  - server/src/nav/graph.rs#GRAPH_UNIT
  - server/src/nav/routes.rs#invalidate
---

# D-LL4DCYJ4OKNMGWCJ A navigation graph is built by the column where a field asks, and a change marks only the columns it reaches

## Context
A chunk's graph was built whole, and an edit or a chunk that came or went dropped every graph it could reach. Graphs took nine tenths of the route budget and starved the fields they were built for. They were also priced four times over a field's work, so a budget in units bounded no time.

## Decision
- A graph is built a column at a time, only where a field's search or a follower's lookup asks for it, on the route budget. The place in the pool stays the chunk's.
- A field over such columns is the field over whole graphs, cell for cell: the columns a cell can be stepped or dropped to from are built before it is relaxed, and a scan the budget cuts short goes on where it stopped.
- A change marks each column whose step can read it, in neighbouring chunks too, and no other.
- A graph's step costs 16 units, and the budget is 4,000 units a tick (the owner, 2026-12-22, zombie-routes). It becomes 6,000 only if the burst's gate leaves room for it.

## Why
Most columns of a box are never asked for, since a field stops at its followers. With the price mended, the budget bounds time. On the hunts' worlds hunters are served in time at 4,000, where whole graphs were not at three times the budget.

## Consequences
- A reader of a graph may meet a stale column, and must ask for it and not take it for ground without a way.
- A wider step or a deeper drop widens what a change marks and what is built before a cell is relaxed.
- A build in hand notes the columns it has read and starts over only for a change that reaches one of them. A placed field still goes stale for any change in its box.
