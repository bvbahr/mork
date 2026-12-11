---
created: 2026-12-11
---

# B-6PXRH67DW35AI4PP perf: measure the frame of a join into a scene of players already in view

## Why
The frame while a player joins with others in view is not measured: in both avatar parts the windowed client joins while the seven seats are still loading the same world beside it, so no run judges a join into a scene of drawn players already standing, the moment a real player meets the most dolls loading at once.

## Notes
perf. From task/avatar-measure (U-PCDQYMJ3HGXCWKRQ). The seats and the windowed client's join are started by scripts/frames.sh#frames_run, the seats set in scripts/frame-players.sh. A part whose windowed client joins only once the seats stand in the world, read over its join, would answer it.
