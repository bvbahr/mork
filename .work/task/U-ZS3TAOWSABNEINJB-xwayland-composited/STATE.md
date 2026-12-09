---
phase: execute
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - the display stamp reports a detected Xwayland as a composited path, whatever the X11 compositor selection says
  - a test covers Xwayland with no X11 selection owner
  - slice/limits DESIGN.md's display paragraph says what the code does
  - CI green
---

# task/xwayland-composited

## Purpose
The display stamp must call a window under Xwayland composited, as its Wayland compositor composites every window, so that C2 voids or labels those runs as it does any other composited path.

## Scope
In: client/src/display.c's compositor decision, a test of it without a display, and slice/limits DESIGN.md's display paragraph (the parent's doc, this one paragraph only).
Out: C2 itself, which is unchanged; how scripts read the `display:` line.

## Context & constraints
The `display:` line's form stays as display.h gives it; scripts/frames.sh voids a measured run on `compositor on`.

### Origin
Promoted from backlog: B-BXN2JFZS2NDDTY24 The display stamp counts Xwayland as a composited path

### Why
client/src/display.c decides "compositor off" from the X11 `_NET_WM_CM_S0` selection alone, even when it has detected Xwayland, where the Wayland compositor always composites. slice/limits voids a reference run on a composited path and labels an owner's GPU figures by it (C2), so an Xwayland window is mislabelled uncomposited.

### Notes
- Overarching review 10, finding 2. Treat detected Xwayland as a composited path; test it with no X11 selection owner; and correct slice/limits DESIGN.md's display paragraph, which specifies the X11-only test. C2 itself is unchanged.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
CI on the branch; then review and merge by the lead.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Xwayland is composited: client/src/display_line.c makes the `display:` line for an X server, its compositor on when the server is Xwayland or a compositing manager owns `_NET_WM_CM_S<n>`; display.c gathers what it finds into a DisplayX11 and prints that line. scripts/frames.sh's `compositor on` match (C2) is unchanged.
- Test: client/src/display_test_main.c (`display-test`, built by scripts/build.sh in linux and asan, steps "display linux" and "display asan" in scripts/test.sh) checks the line for a bare X server, a compositing manager, and Xwayland with and without a selection owner. Locally (gcc, ASan+UBSan, -fanalyzer): 4 of 4 pass; with the old rule (selection alone) the Xwayland-without-owner case fails: `display: xwayland, compositor off, …`.
- slice/limits DESIGN.md's "What is recorded about the display" paragraph now says what the code does: the `display:` line from display.c, Xwayland by its extension and not the environment, Xwayland always composited, the screen's `_NET_WM_CM_S<n>` otherwise. It also no longer names `XDG_SESSION_TYPE`/`WAYLAND_DISPLAY` or window_main.c as the detector, which the code never did.
- CI green: run 48232896130 on f02b45ee (linux 8m37s, windows 2m52s); 'display linux' and 'display asan' each 4 of 4 checks passed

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
- 2026-12-09 CI 48232315328 red at Check: shellcheck SC2086 on display-test's link line; given the disable the other links carry
