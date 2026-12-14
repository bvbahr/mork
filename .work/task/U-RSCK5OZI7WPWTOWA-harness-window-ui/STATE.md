---
phase: execute
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - tools/harness/src/main.rs's crate doc names the run table and the supervision modules (layout, process, server, run/).
  - tools/harness/src/sys.rs's module doc and adopt_orphans say they serve every supervised run.
  - the suite's 'window ui' drawn step is green with every shot it checks present, run by `harness run window-ui`; scripts/window-ui.sh is deleted
  - its guards come from run::guards per PLAN Q4, the changed server that serves three windowed clients in turn included
  - L-G43VZPUGZADF4NJD's and L-BYCWSZLDV5GKW3NJ's points hold, shown in Evidence
  - tools/harness/src/main.rs's crate doc names the run table and the supervision modules; sys.rs's module doc and adopt_orphans say they serve every supervised run
  - check, analysis, test and dev-proc check pass; the suite's 'window ui' step time is in Evidence
---

# task/harness-window-ui

## Purpose
harness-process S4: window-ui runs in the harness (S1's server start and end, S3's window), so every suite step reaps the servers it ends; and the crate's module docs name the run table and the supervisor (B-FTCFRFB27HLH6SND).

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-FTCFRFB27HLH6SND The harness's module doc comments name the run table and the process supervisor

### Why
Since S6 and S1, the harness's crate-level doc still lists only the measurement modules. sys.rs still says its signals and orphan adoption serve a trial's rung run, but every supervised `harness run` now uses them. A reader who starts from those comments misses half the crate (overarching review 53, finding 4).

### Done-when
- tools/harness/src/main.rs's crate doc names the run table and the supervision modules (layout, process, server, run/).
- tools/harness/src/sys.rs's module doc and adopt_orphans say they serve every supervised run.

### Notes
Fold this into the next harness-process step that touches main.rs or sys.rs, after S3 merges, since S3 edits sys.rs.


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
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
