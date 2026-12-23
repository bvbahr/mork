---
created: 2026-12-22
---

# B-LYZ4GILSK46TJTG4 frame-eyes fails about one run in ten, as its builders can keep the near view from ever being meshed whole

## Why
A run of a paired frame measurement is lost each time. client/src/visit.c reports the mark only if one pump sees every near chunk meshed at once.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- Seen 2026-12-22 on the reference machine: 2 of 22 runs of frame-eyes at ramp-draw's builds ended with exit 1, as the client never marked `connect-to-near-meshed`. Everything else in them held, `connect-to-playable` too, and each lost a run of a paired measurement.
- Likely, not proven: the scene's builders edit the near chunks as fast as they are meshed, so the near view is never whole at any one look. The comment on `PLAYERS_SEATS` (tools/harness/src/run/frame_run.rs) tells of it for the flashlights' runs, two of four.
- To settle: whether the mark should be of each near chunk meshed once since the join, and not of all meshed at the same moment.
