---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - a suite step closes a played window the way a player does (the window's close, not a signal) and checks the server counts the session clean, through mork_core_shutdown's goodbye
  - the step fails on a client whose goodbye on close is removed (checked once, by hand, on a scratch copy; say how in Evidence)
  - CI green
---

# task/window-clean-end

## Purpose
Hold the played window's only clean end in the suite: closing the window, which ends the session through mork_core_shutdown's goodbye.

## Scope
In: window-play.sh ends both its clients by the window's close, as a window manager sends it (WM_DELETE_WINDOW), and checks the server counts both sessions clean; `window-close`, a small X client built beside client-window on linux, which sends that close; env.sh's window_close.
Out: an in-game quit; Windows' close (WM_CLOSE), which no suite step drives.

## Context & constraints
- CI's runner has Xvfb and libx11-dev but no window manager and no xdotool or wmctrl; Ubuntu 24.04's xdotool has no WM_DELETE_WINDOW command, and wmctrl's close needs a window manager. So the close is a dozen lines of Xlib, built by build.sh, held to lint-c like the client's own C.
- sokol's X11 loop takes WM_DELETE_WINDOW (listed in the window's WM_PROTOCOLS) as quit_requested; the client does not cancel it, so cleanup runs host_close and mork_core_shutdown says goodbye.
- L-YRNJK3TXR3K7JSKU, L-YWYPHZCRLS5MYCWW (a client that exits on its own flushes every line), L-DWIWCXT426VUQH5J.

### Origin
Promoted from backlog: B-VUU7HO4NMVDLHYDB A played window ends clean only by closing it, and no test holds that clean end

### Why
A played window has no in-game quit, only closing the window, which ends clean through mork_core_shutdown's goodbye. No test holds that clean end: window-play.sh ends its client by a signal, which the server counts lost. A regression in the goodbye on close would pass the suite.

### Notes
- From task/keys-stop (U-2R7UII7LT5VR4EKM).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
CI on the branch, and once by hand on a scratch branch whose core says no goodbye at shutdown.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
