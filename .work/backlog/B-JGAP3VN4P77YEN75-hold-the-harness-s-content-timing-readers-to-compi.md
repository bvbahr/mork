---
created: 2026-12-14
---

# B-JGAP3VN4P77YEN75 Hold the harness's content-timing readers to compiled content and count the camera's path before a measured viewpoint

## Why
`tools/harness` depends on no workspace crate (D-SW75FPCZYXXXX77O), so `run/guards.rs` and `window.rs` read the compiled `client.json`, `server.json` and `view.json` by raw JSON keys. A field renamed in `core/src/content/{client,server,view}.rs` still compiles there. PILLARS.md lists no Agreements row for this pair, and no test reads a real compiled measured set's `camera.viewpoints[last].measure`. Separately, `ViewTiming::viewpoint_span` takes the larger of the pre-arrival camera path and the measured span instead of adding them, so a multi-viewpoint visit whose last viewpoint is measured gets a guard too short by the travel and holds before it. Today's sets have one viewpoint, so nothing fails yet.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
Overarching review 54, finding 1. To do:
- add an Agreements row and a test that reads a compiled measured set (trial-actors or trial-view-32, already compiled in scripts/test.sh);
- sum the pre-arrival path and the measure span.

Fold into harness-process S7, before the frame runs move onto ViewTiming.
