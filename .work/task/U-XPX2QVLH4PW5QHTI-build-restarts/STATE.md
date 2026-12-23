---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - A chunk that comes or goes, or an edit, in the box of a build but in no column it has read does not start it over; one it has read still does.
  - The hunts are no worse, and the cold start's restarts and first heading are told before and after.
---

# task/build-restarts

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-NM43KH3SHO6H33ZS A route build starts over for any chunk that comes or goes in its box

### Why
A build in hand is searched again from nothing whenever a chunk that comes or goes, or an edit, has a marked column in the build's box, whether or not the search has read it. In a cold start with the view filling (seed 10 of the hunts) that was 10 restarts in 15 ticks, and the first field came 150 to 175 ticks after the start.

A player who runs brings new chunks to the edge of the simulated ground every 48 ticks or so. While builds are cut short, hunters go by an older route or straight at the player, so they press on walls and may lose the player. A straight run leaves the box behind, so it does not starve a build for good; players who go to and fro at its edge might.

It was so before the graphs were built by the column. Now that a graph knows its columns, a build could restart only for a column it has read.

### Done-when
- A chunk that comes or goes, or an edit, in the box of a build but in no column it has read does not start it over; one it has read still does.
- The hunts are no worse, and the cold start's restarts and first heading are told before and after.

### Notes
- server/src/nav/routes.rs#invalidate
- Found by the review of the column graphs, 2026-12-23.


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
