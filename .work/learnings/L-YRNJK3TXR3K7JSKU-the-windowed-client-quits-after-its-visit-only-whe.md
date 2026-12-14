---
date: 2026-12-08
read_if:
  - you script a windowed client run
  - a window UI scenario hangs to its timeout
refs:
  - client/src/window_main.c
  - client/src/launch.c#options_for_play
  - tools/harness/src/run/window_ui.rs#run_client
  - tools/harness/src/run/window_play.rs
  - client/src/window_close_main.c
---

# L-YRNJK3TXR3K7JSKU The windowed client quits after its visit only when given --shot

## Observation
The windowed client stays open after its visit is done unless it is given --shot, after which it saves the shot and quits. A scripted run that only joins and clicks, with no --shot and no quit click, hangs until its timeout kills it.

Given neither --shot nor --ticks, the run is for play, unless the content measures a viewpoint: a measured window is a scenario's, ends the visit itself and refuses --ticks. --ticks counts as given whatever its value: --ticks 0 means the content's tick count and is a scenario's run (task/ticks-given; the harness's window-play run checks it). Its visit stays in the world once it has heard its ticks and never leaves by itself (task/keys-stop), so such a run ends at a quit (clean: closing the window says goodbye) or at its timeout (lost). Before that unit the visit left the session under the player while the window stayed open, and the keys moved no one. A run for play also sees from the player's eyes as soon as the player is in the world and flies no viewpoints, so --viewpoint-shots needs --shot or --ticks (task/play-in-eyes); every other run is a scenario's and flies the content's camera path.

## Why it matters
The hang looks like a client stuck in its visit; a window UI scenario ends with a quit click or a --shot. A scenario that means to see the visit end passes --ticks or --shot (never --ticks where the content measures a viewpoint, which refuses it); one that means to play, as the harness's window-play run does, is ended by the run closing its window (WM_DELETE_WINDOW, as a player would) once it has checked it, and the suite holds that this end is clean.
