---
created: 2026-12-09
priority: '2'
---

# B-BXN2JFZS2NDDTY24 The display stamp counts Xwayland as a composited path

## Why
client/src/display.c decides "compositor off" from the X11 `_NET_WM_CM_S0` selection alone, even when it has detected Xwayland, where the Wayland compositor always composites. slice/limits voids a reference run on a composited path and labels an owner's GPU figures by it (C2), so an Xwayland window is mislabelled uncomposited.

## Notes
- Overarching review 10, finding 2. Treat detected Xwayland as a composited path; test it with no X11 selection owner; and correct slice/limits DESIGN.md's display paragraph, which specifies the X11-only test. C2 itself is unchanged.
