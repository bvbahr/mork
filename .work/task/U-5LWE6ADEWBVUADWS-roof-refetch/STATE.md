---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - the cause of the clean-link refetches under load is found and named in Evidence, with the log that shows it
  - 'the roof check no longer fails under host load: the refetch is fixed if it is a bug, or the count becomes a reported roof.clean.column_refetches figure (D-XZPKTZAKR3B25SHE: no slack, no rerun)'
  - mise run test passes, and the roof test passes 20 of 20 while the suite runs beside it
---

# task/roof-refetch

## Purpose
Find why the roof world test's client refetches columns on a clean link under host load, and end the flake the measured way

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-TTSVHDLKAKABMINS The roof world test refetches columns on a clean link under host load

### Why
`roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again` (server/tests/world.rs:925; its clean-link check in `roof::World::lay_and_lift`, :903) failed twice at load average about 41 with what now reads "the client fetched {n} columns again" (17, then 15, not 0), passing on each rerun; logs /scratch/agent1/mork/U-UVD73EANMUOS64WU-test-roof-fail.log and -fail-2.log. A test that flakes under load costs every merge a rerun and hides a real refetch. Either the client legitimately refetches when ticks slip (the test's premise is wrong) or a digest race refetches (a bug). Seen by task/digest-gate U-UVD73EANMUOS64WU.

### Notes
- This check is none of the empirical margins D-XZPKTZAKR3B25SHE names, and its rule holds: "One that flakes moves to a measured figure; it gains no slack". Fix it as the walk's stalls were, as a reported `roof.clean.column_refetches` figure or a wait ordered by events, not by slack or a rerun. Since task/roof-phase the same check runs inside `scenario::world`, where a failed check breaks the measured run (tools/harness/src/scenarios/mod.rs#world_figures). Overarching review 36, finding 4.
- 2026-12-12: a third time on main ac8e500d (the join-split merge), 19 refetches and 4918 deltas applied for 8193 edits, at load average about 30; passed 3 of 3 alone at once. Log: /scratch/agent1/mork/U-SIZEWKKV65V2NFZN-merged-test.log. Its join-split change does not touch the roof's path (open still waits for every chunk meshed).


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
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
