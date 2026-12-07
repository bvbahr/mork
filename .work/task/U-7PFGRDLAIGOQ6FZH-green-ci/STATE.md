---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-07
success_criteria:
  - 'The roof relight test settles on a GitHub runner: it waits on the light it expects, not on wall time, and passes on three dispatched CI runs in a row'
  - The edit-cost tick-share test judges a build it can hold to its share (release, or a share sized for debug), with the reason recorded, and passes on CI
  - A failing test no longer aborts its whole test binary, so CI names every failing test, shown by a deliberately failing test in a throwaway CI run
  - ci.yml on main is green on a dispatched run and on the push of the merge
---

# task/green-ci

## Purpose
Main's CI is the suite on this host, and it is red: make it green and keep one failing test from hiding the rest.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-TESLV6XRRVS6STP5 Main's CI fails on the roof relight test

### Why
TODO: the need or problem, and who has it.

### Notes
CI on main failed on 2026-12-05 (run 47456174038) and 2026-12-07 (run 47859785091), both in server/tests/world.rs roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again: "the client did not settle after the sky open again" (world.rs:643, settled_light). It passes locally, so it is likely a settle deadline that a slow shared runner misses. CI is now the suite on this host (owner, 2026-12-07), so main must be green: find why it does not settle on the runner and make the test wait on the event, not on wall time.
- 2026-12-07: a second test is red and hidden behind the roof panic: world::an_edit_costs_the_tick_no_more_than_its_share_of_the_budget fails in debug builds on main (2.18 ms locally, 1.59-1.92 ms on CI, against a 1.39 ms share); it passes in release on rob1. Also: one panic ends the whole test binary through the panic hook (SIGABRT), so a red test hides the rest. CI dispatch run 47917417781 on task/input-stream shows it.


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
- 2026-12-07 initialized
- 2026-12-07 phase initialize → execute
