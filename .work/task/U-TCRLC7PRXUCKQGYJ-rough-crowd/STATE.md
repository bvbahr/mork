---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - 'The near crowd of 256 in the player''s beam is measured on the reference machine on ground that steps by 0.5 m, five runs beside five on the flat bench: the actors'' GPU share, terrain''s and the whole frame''s.'
  - On that ground the actors take at most 4 ms of GPU time at p99, their share (D-CBCY4M2MH23FPM7A), or the owner has the figures and has ruled.
  - What makes it cheaper changes no picture that a player could tell apart, shown by the same frames drawn both ways.
---

# task/rough-crowd

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-ERESXMNNLW73RJRO A lit crowd on rough ground may pass the actors' share, and its overdraw is untouched

### Why
The lit near bench is flat and takes 3.77 of 4 ms. On 0.5 m steps the beam's walk is skipped for only 52 % of the zombies, on 1 m steps 33 %, and culling alone leaves 4.12 ms. Horde night is played on real ground.

### Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

### Notes
perf. Measure a rough-ground variant first. Levers not used: the crowd's overdraw (0.464 ms), and a tighter box than the sphere's.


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
