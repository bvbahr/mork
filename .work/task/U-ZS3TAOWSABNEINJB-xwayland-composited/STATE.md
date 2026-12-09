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
