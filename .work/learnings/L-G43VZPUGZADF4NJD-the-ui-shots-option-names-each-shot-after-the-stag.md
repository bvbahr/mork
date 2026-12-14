---
date: 2026-12-08
read_if:
  - you take UI shots as evidence
  - you add a window UI scenario
refs:
  - client/src/window_main.c#save_ui_shot
  - tools/harness/src/run/window_ui.rs#phase_trusted
---

# L-G43VZPUGZADF4NJD The UI shots option names each shot after the stage on screen, so a second press on a stage replaces the first's shot

## Observation
--ui-shots saves the screen as each scripted click presses a button, and names the file after the stage on screen. Two presses on the same stage write the same file, so the later shot replaces the earlier: in window-ui's trusted scenario the trust screen is asked twice and only the second ask's shot is kept, which is harmless as both show the same screen.

## Why it matters
A before and an after shot need two different stages, or each scenario's shots their own folder, as the forget scenarios have; otherwise the shot meant as evidence of one state shows another.
