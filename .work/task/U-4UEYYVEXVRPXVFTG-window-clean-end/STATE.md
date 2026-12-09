---
phase: finalize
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
- L-YRNJK3TXR3K7JSKU, L-YWYPHZCRLS5MYCWW (a line a script waits for while the client still runs must be flushed where it is printed; lines read after the client's own exit are safe unflushed), L-DWIWCXT426VUQH5J.

### Origin
Promoted from backlog: B-VUU7HO4NMVDLHYDB A played window ends clean only by closing it, and no test holds that clean end

### Why
A played window has no in-game quit, only closing the window, which ends clean through mork_core_shutdown's goodbye. No test holds that clean end: window-play.sh ends its client by a signal, which the server counts lost. A regression in the goodbye on close would pass the suite.

### Notes
- From task/keys-stop (U-2R7UII7LT5VR4EKM).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Done in execute: evidence below; awaiting the lead's review and merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1 (closes by the window's close, server counts it clean): commit 504e9e6b. window-play.sh's client_end runs env.sh's window_close, which sends WM_DELETE_WINDOW to the window titled mork through `window-close` (client/src/window_close_main.c, built by build.sh on linux); the client must then exit 0, and the server, waited on, must print `sessions: started 2 clean 2 declined 0 lost 0`. CI run 48234921166: `ok: ... the played one stayed in the world, in the player's eyes, playable after 101.787 ms, held 2 s, and ended clean at its window's close` (window play: 4 s).
- Criterion 2 (fails without the goodbye on close): checked once on a scratch branch, scratch/window-clean-end-no-goodbye (504e9e6b plus one commit, since deleted), which removed the `self.disconnect()` in capi/src/state.rs's shutdown, the goodbye mork_core_shutdown says, and ran window play first in test.sh. CI run 48234924958 failed in window play: `FAIL: the server did not count both sessions clean:` with `sessions: started 2 clean 1 declined 0 lost 1` (the scenario's session, which leaves by its visit's own goodbye, stayed clean; the closed window's went lost).
- Criterion 3 (CI green): run 48234921166 on 504e9e6b, linux and windows jobs green. The commit after it changes this STATE.md only.
- After the review's changes and a merge of origin/main: CI run 48236959954 on 8754014f green; window play again `...ended clean at its window's close` (4 s).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: Any X client closes a window as a window manager does, by a WM_DELETE_WINDOW ClientMessage sent to the window (no window manager needed under Xvfb); Ubuntu 24.04's xdotool (3.20160805) has no command that sends it (windowclose destroys the window and windowkill kills its client's connection), and wmctrl -c asks a window manager, which Xvfb runs none of. refs: client/src/window_close_main.c, scripts/env.sh#window_close
- [x] learning: amend L-YWYPHZCRLS5MYCWW: no script signals the windowed client any more (window-play.sh closes its window, env.sh#window_close). The rule stands for its real cause: a line a script waits for while the client still runs must be flushed where it is printed; only lines read after the client's own exit are safe unflushed. Add ref scripts/env.sh#window_close.
- [x] learning: amend L-YRNJK3TXR3K7JSKU: its last sentence becomes 'one that means to play, as window-play.sh does, is ended by the script closing its window (env.sh's window_close) once it has checked it, and the suite holds that this end is clean'. Add ref client/src/window_close_main.c.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 review (M1, S1, S2, N1-N5) addressed after merging origin/main; CI 48236959954 green
- 2026-12-09 window-play ends both clients by the window's close; CI 48234921166 green; negative check failed as it should (48234924958)
- 2026-12-09 phase execute → finalize
