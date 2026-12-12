---
phase: execute
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - a measured drawn run of the night scene (night content set, after dark, a watched player carrying the glowstick and the own flashlight on, synced) is listed among bundle-run.sh's runs, measurements and drawn runs, so budget.sh's gate waits for a quiet host, holds its stamp and judges it; it reuses frame-players.sh or the frames runner rather than a new script if it can
  - 'its numbers on the reference machine, from valid measured runs, are reported in Evidence against D-CBCY4M2MH23FPM7A''s shares: terrain and its shadows 7 ms, actors 4 ms, GPU 14 ms p99, main thread 8 ms p99; a gap fails the criterion or goes to the owner as a proposed budget change'
  - mise run check and mise run test pass; branch CI passes
---

# task/night-budget

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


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
