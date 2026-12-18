---
phase: execute
parent: U-GDMOOBYYAQMSTGHX
owner:
  - BR
  - claude (agent2)
created: 2026-12-18
success_criteria:
  - content/local's default is 128 m by 96 m with coarse from 72 and 96 m, and fog ending at the view's edge
  - The view trial's frame run on the reference machine holds the frame budget at that default, or the owner rules on the difference
---

# task/default-view

## Purpose
A player sees twice as far up and down by default, measured against the frame budget before it ships.

## Scope
In: content/local's default view distance and its coarse steps; the suite's tests that take the shipped default, and their cost; the view trial's frame run on the reference machine at the new default.
Out: the offers, the pane and sizing a session for the player's view distance (tasks 4 and 5 of the slice); a new frame budget, which is the owner's.

## Context & constraints
The frame budget is set at 128 by 48 (D-CBCY4M2MH23FPM7A); measurements run on the reference machine through `mise run deploy`, built here (D-RU5OXNOXJ2EKDEIZ), judged void before failed (D-V5L3RY3OGNJDL3DT). The slice's design (DESIGN.md of U-GDMOOBYYAQMSTGHX) states coarse steps as shares of the view distance; 72 and 96 m are 9/16 and 3/4 of 128. The `viewer` test and the world scenario's full8 take the shipped default, so they grow with it (about 1.9 times the chunks). A deploy runs alone in its checkout.

### Origin
Promoted from backlog: B-B7RWPX6ZUJP6KEZQ Default view 128 m by 96 m, coarse from 72 and 96 m

### Why
The owner's proposal for a laptop default (2026-12-17): vertical views end too soon at 48 m. 96 m up and down holds 35 by 35 by 25 chunks, 1.9 times the shipped 128 by 48; the frame budget is set at 128 by 48 (D-CBCY4M2MH23FPM7A), so the new default is measured before it ships.

### Done-when
- content/local's default is 128 m by 96 m with coarse from 72 and 96 m, and fog ending at the view's edge
- The view trial's frame run on the reference machine holds the frame budget at that default, or the owner rules on the difference

### Notes
- Pulled into slice/view-and-join (U-GDMOOBYYAQMSTGHX), the owner, 2026-12-17; opened as a task there when it starts.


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
- 2026-12-18 initialized
- 2026-12-18 phase initialize → execute
