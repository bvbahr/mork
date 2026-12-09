---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - A window run for play (no --shot, no --ticks) starts in the player's eyes; the content's fly-through runs only in scenario or shot runs, behind a flag that a test exercises
  - CI green on the branch, with the drawn scenarios' shots unchanged
  - The owner confirms in play
---

# task/play-in-eyes

## Purpose
A player who joins sees from their own eyes at once, not from the content's camera fly-through until a walk key is pressed.

## Scope
In: the windowed client's camera rule (client/src/window_main.c#place_camera, client/src/launch.c#options_for_play), the checks of window-play.sh and window-smoke.sh.
Out: a free-fly camera (B-POK4PYL5G3AJ7QF2); any change to the camera path or the content's viewpoints.

## Context & constraints
- Open-ended play is on main (task/keys-stop): a run given neither --shot nor --ticks is for play, and its visit stays.
- The drawn scenarios (frames.sh and the scenarios on it, window-smoke.sh, window-ui.sh, play.sh with a shot) all pass --shot or --ticks, so they fly the path as before; ui-screen.sh passes neither, but its join is declined, so its player is never in the world and its camera holds the first viewpoint as before.
- task/doll-proportions also edits window_main.c and frames.sh: the change stays small and local.

### Rule
One rule, options_for_play (client/src/launch.c): a run given neither --shot nor --ticks is for play. Its camera is the player's eyes once the player is in the world (holding the first viewpoint, whose lens it keeps, until then), its mouse digs, its crosshair shows, and its visit stays. Any other run is a scenario's: its camera flies the content's path and never goes to the eyes, whatever keys are pressed. The walk keys no longer switch the camera. --viewpoint-shots in a run for play is refused at the command line (exit 2), as such a run flies no viewpoints.

### Origin
Promoted from backlog: B-KXSFEIW642UCFZTV Play starts in the player's eyes, not on the camera path

### Why
The owner, in the LAN demo: a join starts in the camera fly-through until a walk key is pressed.

### Notes
- Open-ended play is on main (task/keys-stop: client/src/visit.c, client/src/window_main.c#for_play). Left: start play in the player's eyes, and keep the fly-through behind a scenario or shot flag.
- B-POK4PYL5G3AJ7QF2 (free-fly camera) is related.


## Next
Awaiting the owner's play (shelf demo/client-manual.md): the view goes to the player's eyes as soon as they are in the world, no key pressed, and the mouse digs at once. Then finalize and close (B-KXSF is done with it).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 23242c2: CI run 48196452451 green, linux and windows. window-play.sh: "ok: the played window client stayed in the world, in the player's eyes, playable after 131.989 ms, held 2 s" (the client says "camera: the player's eyes" with no key pressed, and refuses --viewpoint-shots without --shot or --ticks, exit 2); window-smoke.sh: "ok: window client without assets, its viewpoints culled after the session" with no line of the eyes.
- Shots against main's run 48195987680 (717ba89), fetched with scripts/ci-shots.sh: every terrain-only shot is pixel-identical (window-smoke's four viewpoints, crowd's cave, the UI's not-started); the others differ by text (ports, timings) and walking actors, as much as main differs from task/near-view-rename's run 48196147214, which leaves the drawing alone (crowd far: 55099 px branch-vs-main, 54722 branch-vs-rename, same camera and terrain side by side). ui-screen.sh (rob1 only, not in CI) is a run for play whose join is declined, so its player is never in the world and its camera holds the first viewpoint, as before.
- owner (2026-12-09): it works; the player spawns some metres up and drops, which is the content's spawn_height_m (6 m above the seed's surface), placed so on purpose (B-BERSMNCMPEO32DWV)

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: amend L-YRNJK3TXR3K7JSKU: a run for play also sees from the player's eyes and flies no viewpoints, and --viewpoint-shots needs --shot or --ticks
- perf: none: the camera picks one of two placements it already had, once a frame; no measured surface changes (the scenarios fly the same path).

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 a run for play sees from the player's eyes (options_for_play); CI green, shots unchanged
- 2026-12-09 owner judged it working
- 2026-12-09 phase execute → finalize
