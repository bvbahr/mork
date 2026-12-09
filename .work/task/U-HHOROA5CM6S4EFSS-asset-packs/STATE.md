---
phase: execute
parent: U-MXTSFWNDMKIC4E7Y
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - assets.json holds asset_packs as a sorted name-to-digest map validated by one content::validate_sha256 shared with tools/assets' pin, and assets is Identified, not Structural
  - the content load compares the unpacked stamp, its format now in the core, with assets.json and fails naming the pack and digest on a missing pack, another digest or another manifest
  - PLAN step 2's tests pass (reorder, shared digest, the three load failures, assets.rs moving no structural schema digest), CI green on linux and windows
  - '''perf: the stamp read inside the content-load mark, measured or stated in one line'''
---

# task/asset-packs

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
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
