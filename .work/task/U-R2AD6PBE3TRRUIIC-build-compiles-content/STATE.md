---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'every run that reads a compiled set reads content compiled from its own checkout: one place compiles content and build (or the build task) goes through it'
  - ci.yml's fixture-keying step no longer compiles content itself
  - scripts/content.sh's comment and D-4YGMDV6C6WHJW46H say what the code does
  - CI green
---

# task/build-compiles-content

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-UZSGESRG7BYYRW2B scripts/build.sh compiles the content sets

### Why
scripts/content.sh says the suite, the build and the bundle compile content first (D-4YGMDV6C6WHJW46H), but build.sh does not; only test.sh, bundle.sh and mise-tasks/assets do. mise run run, frame, shot and bench build and then read a compiled set through content_dir (scripts/env.sh), so on a fresh checkout they fail, and after a content edit they run whatever an earlier suite compiled under a stamp that names the current checkout.

### Notes
From the second overarching review of 2026-12-08 (part 3 P6, part 4 A1). build.sh (or the build task) runs content.sh, so every run reads content compiled from its own checkout.
- A fourth caller since task/ci-timeouts: ci.yml's "Key the actor fixtures" step runs scripts/content.sh itself, because scripts/fixtures.sh --key reads compiled content and compiles none. Once one place compiles content, that step drops its own call (overarching review 3, R3-D2).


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
