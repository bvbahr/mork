---
date: 2026-12-10
read_if:
  - you take evidence of the HUD or UI windows from CI shots
refs:
  - scripts/ci-shots.sh
---

# L-ASAMH6CQWFKNMH57 HUD and window text is only in the window's own shot

## Observation
The client's shots under a viewpoint folder are the offscreen scene alone; the HUD and UI windows are only in the window's own shot (<scenario>.png).

## Why it matters
Evidence about text, the HUD or windows must cite the window's shot, not a viewpoint's.
