---
created: 2026-12-14
---

# B-VR2RH7FYQZKDBDNW The harness's client report reader reads every line kind it knows strictly

## Why
ClientReport::read (tools/harness/src/report.rs) is now the one reader of the client's report lines, and S7 moves the walk and build gates onto it. It keeps walk moving:/walk stationary:, beam-exposure and actors: lines raw, takes unknown timing names, and reads a check: viewpoint line's unjudged forms loosely and drops its ': fails, …' tail, so a change on either side could drift unseen, against its own promise that a known kind that does not read is a broken instrument. Because the tail is dropped, frame_run.rs#map_darkened re-parses raw check: viewpoint lines against a copy of the client's failure text, and nothing ties the two. The --settle lines (settling walk …, settling refetches:, refetches:, settled:) from frame-build-settled are read by frame-players.sh and the measured judgement, yet are not in report.h's list, ClientReport::read or PILLARS :82. capi's builds_report_line_matches_frames_judge compares walk lines to themselves and keeps a pre-S5 name. window-smoke, which PILLARS cites as the real-log check, emits few of these kinds; window-ui's logs are not read.

## Done-when
- every known line kind parses strictly in ClientReport::read or fails the read
- the settle lines parse strictly in ClientReport::read and are listed in report.h
- ClientReport::read keeps the check: viewpoint failure reason as a typed value, and frame_run.rs#map_darkened matches on it instead of raw lines
- builds_report_line_matches_frames_judge is renamed

## Notes
- From review 55 finding 1 (.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-overarching-2026-12-14j.md), with its nit 3: frames.rs#write_summary_lines classifies line kinds apart from report.rs, and window.rs#parse_display_line shadows report.rs#parse_display_line with another signature.
- Review 56 findings 2 and 3 (.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-overarching-2026-12-15.md): the settle lines outside the reader, and map_darkened as a second raw-string parser (its test darkened_mapping_accepts_only_clean_darker_pixel_failures pins the harness side only).
- Best done with or right after S7b, which retires frames_walk_gates and frames_build_gates onto the reader and brings frame-build's --settle run into frame_run.rs.
