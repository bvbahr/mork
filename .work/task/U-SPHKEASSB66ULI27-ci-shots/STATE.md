---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - ci.yml uploads the shots the linux job draws (window-smoke, ui, doll-close and crowd scenes where they run headless) as a named artifact per run
  - A script fetches a run's shots into a folder (gh run download) for the lead to link
  - CI green on linux and windows; the step adds a bounded time, recorded against the job timeouts (L-KOS7KNWLXVIYVDF3)
---

# task/ci-shots

## Purpose
CI keeps the software-drawn shots its tests make as run artifacts, so shot evidence comes from GitHub Actions, not rob1 (owner: GH Actions over local CPU).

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
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
