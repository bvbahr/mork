---
phase: execute
parent: U-3UATDDE67HY2ODG7
owner:
  - BR
  - claude
created: 2026-12-26
success_criteria:
  - A horde walks straight to a goal within roam_radius_m of its home at its kind's pace, rests there and draws the next, with players on or without, and stands still while the server is stopped
  - Its live zombies keep to it. On open ground none is farther from its place than join_radius_m while it travels, after a rest all of them mill about it, and a hunt comes first
  - The same seed and the same inputs give the same trips on the same ticks, also across a restart
  - With 64 hordes the pass stays within the 0.1 ms at the 99th percentile that it has while nobody is near, on the reference machine
  - The owner has met on a demo server a horde that stands, goes past them and is gone
---

# task/horde-travel

## Purpose
Hordes that stand for ever make a land one can learn by heart, and a player who stays in one spot would gather zombies about them. Step 3 of the slice's plan lets hordes come, pass and go, with players on or without.

## Scope
In: the trips about a home and the rests; live zombies that keep to their horde's place; what the report says of it; `demo-hordes` changed so that the owner sees one come and go within minutes.

Out: goals at towns and farms (they come with the new map), anything that draws a horde (B-P4QVZO3FSG7XQSKZ), hordes that merge, and the measurement under full load (step 4).

## Context & constraints
- The slice's DESIGN.md decides: "How it moves", "The same every time".
- Built on task/horde-fold (d44069a83), which is not compiled yet; what its first build changes is merged in later.
- The save's format stays: a trip's goal and rest follow from the secret seed, the horde's number and the trip's.
- A live zombie walks 0.9 m/s with pauses, about 0.56 m/s over legs of 6 m, against the horde's 0.5. The margin is small, so the bounds on how far it may fall behind are written before the first run.

## Next
Written without compiling first (horde-travel.md among the shelf's briefs), then its turn at the compiling place after task/horde-fold, one review, the reference machine, the merge, and the demo for the owner.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
