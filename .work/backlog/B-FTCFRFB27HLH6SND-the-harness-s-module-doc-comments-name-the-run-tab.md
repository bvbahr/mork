---
created: 2026-12-14
---

# B-FTCFRFB27HLH6SND The harness's module doc comments name the run table and the process supervisor

## Why
Since S6 and S1, the harness's crate-level doc still lists only the measurement modules. sys.rs still says its signals and orphan adoption serve a trial's rung run, but every supervised `harness run` now uses them. A reader who starts from those comments misses half the crate (overarching review 53, finding 4).

## Done-when
- tools/harness/src/main.rs's crate doc names the run table and the supervision modules (layout, process, server, run/).
- tools/harness/src/sys.rs's module doc and adopt_orphans say they serve every supervised run.

## Notes
Fold this into the next harness-process step that touches main.rs or sys.rs, after S3 merges, since S3 edits sys.rs.
