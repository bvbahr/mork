---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - fixtures.sh's generator digest reads tools/fixtures/reference.pin, so a label-only change to it changes --key and a kept set is remade
  - mise run check passes; CI green
---

# task/fixtures-pin-key

## Purpose
a change to reference.pin's labels remakes the fixtures, as a change to its commits does

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-5HU4C6VACFLMA4PG The fixtures' keep rule covers the reference rows their manifest records

### Why
gen.mjs writes reference.pin's labels and commits into the fixtures' manifest, but fixtures.sh keys and keeps a set on the commits alone, and its generator digest does not read the pin. A label-only change to the skelly row (a branch to a tag at the same commit) keeps a set whose manifest names the old label.

### Notes
Add reference.pin to the generator digest in scripts/fixtures.sh; a label-only change then changes `--key` and remakes a kept set. The skelly-assets label is already covered through assets/skelly-release.json (tools/assets/tests/pin.rs). From overarching review 21.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- fixtures.sh's generator digest now reads reference.pin: --key was f12907f4…, a label-only edit to the pin (a comment line) made it 7941d5fc…, restoring the pin made it f12907f4… again. mise run check passes.
- CI 48539173480 green (79 of 105 s); the new key remade the fixtures once on CI (198 s, cached after). Merged c4c57fa5.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 phase execute → finalize
