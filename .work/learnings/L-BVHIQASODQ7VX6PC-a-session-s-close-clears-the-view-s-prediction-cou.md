---
date: 2026-12-15
read_if:
  - snapshotting counts from the view across a session's end
refs:
  - capi/src/walk_report.rs#observe
---

# L-BVHIQASODQ7VX6PC A session's close clears the view's prediction counts but keeps the player's tick, so an observer gates on an open session

## Observation
When a session closes, the view's prediction counts are cleared while the player's last heard tick is kept. The walk report gated only on a nonzero tick, so the frames after the close overwrote its counts with zeroes and its deltas underflowed, failing the frame-walk run.

## Why it matters
Anything that snapshots counts from the view gates on a connected link and an open world session, not on a field the close leaves in place.
