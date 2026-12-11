---
date: 2026-12-11
read_if:
  - you measure a frame with players building in view
  - you read a frame part's figures that span its whole visit
refs:
  - client/src/measure.c#view_whole
  - scripts/frame-players.sh
  - scripts/frames.sh#frames_run
---

# L-IB7KYENKBAM3YMSW A measured window never opens while players build, and a whole visit read instead weighs the load over the world

## Observation
A measured window never opens while players build in view: each edit leaves a chunk to be meshed again, the view is not whole, and the window's warm-up starts over. Reading the whole visit instead, as the avatar parts do, is a stand-in that weighs the join and the load far more than the frames in the world (in task/avatar-measure's runs, about 1–2 s in the world of a 20 s visit).

## Why it matters
Figures read over a whole visit look like a window's and are compared as one, but they bound the bulk of the loading frames, not the tail of the scene the part is named for; a part with builders is not the window's equal until the window tolerates edits (B-DA4DK4U6PXFMSSZW).
