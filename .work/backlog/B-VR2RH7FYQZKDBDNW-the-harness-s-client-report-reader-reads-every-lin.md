---
created: 2026-12-14
---

# B-VR2RH7FYQZKDBDNW The harness's client report reader reads every line kind it knows strictly ## Why
ClientReport::read (tools/harness/src/report.rs) is now the one reader of the client's report lines, and S7 moves the walk and build gates onto it. It keeps walk moving:/walk stationary:, beam-exposure and actors: lines raw, takes unknown timing names, and reads a check: viewpoint line's unjudged forms loosely and drops its ': fails, …' tail, so a change on either side could drift unseen, against its own promise that a known kind that does not read is a broken instrument. capi's builds_report_line_matches_frames_judge compares walk lines to themselves and keeps a pre-S5 name. window-smoke, which PILLARS cites as the real-log check, emits few of these kinds; window-ui's logs are not read.

## Notes
From review 55 finding 1 (.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-overarching-2026-12-14j.md), with its nit 3: frames.rs#write_summary_lines classifies line kinds apart from report.rs, and window.rs#parse_display_line shadows report.rs#parse_display_line with another signature. Best done with or right after S7b, which retires frames_walk_gates and frames_build_gates onto the reader.

## Why
TODO: the need or problem, and who has it.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
TODO
