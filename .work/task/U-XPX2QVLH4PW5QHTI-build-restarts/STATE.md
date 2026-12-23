---
phase: finalize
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
Hunters get their routes sooner while ground loads or changes round them, since a build goes on over changes it does not rest on.

## Scope
In: the build in hand restarts only for a column it has read
Out: finished fields, which keep their rule; how the graphs are built

## Context & constraints
A field is never finished on ground that has since changed. Graphs know their ground by the column (D-LL4DCYJ4OKNMGWCJ).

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
- Merged; harvested and closed.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- task/build-restarts 4664a0b5: a build notes every column it reads (32 B a box place, 4,000 B a class) and starts over only for those. Seed 10's cold start: restarts by tick 600 from 33 to 4, first headings by site from ticks 47, 70, 104, 129 to 47, 70, 103, 126. 48 worlds, after less before: no measure of the hunts worse, cold time without a heading -10.19 ±8.52 and lasting pursuits -6.83 ±5.93, the rest within their error. Tests cover an edit, a departure and an arrival in read and unread columns, and one holds every field placed through changes to a fresh search. check passes; the suite passed at a4637df3, 158 s on an unmeasured host, before the property test was cut from 7.5 to 1.1 s.
- Served in time on step 5's 32 gate worlds (gpc21, 2026-12-23): cold 0.9617 ±0.0149, routed 0.9924 ±0.0039, both hold 0.9 less two errors (cold 0.9498 ±0.0229 at step 5).
- The review's two are fixed at 89bd4bb4: a change whose chunks do not meet the build's box is turned away first (an i32 overflow between the world's ends), and the arrival test waits for the absent column itself. Each fault put back fails its test. check, analysis, the nav and sim tests and the suite pass (suite 166 s on a loaded, unmeasured host).
- Verified: merge, both closed (shelf briefs/build-restarts-verify-result.md).
- Merged as 15d5ad6b (branch 6dff9611; CI 51295190947 green; the named suite passed 3 of 3 on the same tree).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: a build's restart rests on the columns it has read, D-LL4DCYJ4OKNMGWCJ's Consequences amended, and the slice's DESIGN.md section 3 with it
- [x] backlog: a finished field could go stale only for the columns it read, at some 4,000 B a slot
