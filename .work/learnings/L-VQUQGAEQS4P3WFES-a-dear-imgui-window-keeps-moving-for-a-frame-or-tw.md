---
date: 2026-12-04
read_if:
  - you script clicks or shots of the UI
refs:
  - client/src/ui_window.c
---

# L-VQUQGAEQS4P3WFES A Dear ImGui window keeps moving for a frame or two after it appears, so a scripted click waits for its button to stand still

## Observation
Scripted presses missed while a window that had just appeared was still resizing: a click aimed at the button's first position landed beside it. Presses aimed only at a list that shows the view after the last click, and only once the button stood still for a frame, hit every time.

## Why it matters
Every scripted UI check and shot flakes the same way otherwise, and more often on the slow reference host.
