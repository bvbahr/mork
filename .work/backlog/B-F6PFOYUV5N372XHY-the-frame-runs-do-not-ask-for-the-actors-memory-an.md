---
created: 2026-12-23
---

# B-F6PFOYUV5N372XHY The frame runs do not ask for the actors' memory, and no line of the report has the terrain's arrays

## Why
A frame run fails when a memory line it lists is missing. The list has process, ui, content and session, and not `actors`, so a client that stops reporting that block passes. The terrain's own arrays, 72 bytes a mesh page and 20 bytes a resident chunk, are in no line at all, so the footprints the report sums are too low.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
Found by task/renderer-allowance (cfe2c927). The first half is one word in `REPORTED_FROZEN_MEMORY` (tools/harness/src/frames.rs) and its test. The second needs a line in client/src/report.c and a share in the plan (capi/src/plan.rs), as the actors' block has.
