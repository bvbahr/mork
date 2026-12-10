---
date: 2026-12-10
read_if:
  - you want a shot of the crosshair or another play-only overlay
refs:
  - client/src/window_main.c#draw_crosshair
---

# L-VDNLPTZCRP72K4DI The crosshair is drawn only in play, so no --shot or --ui-shots shot shows it

## Observation
A played window under Xvfb captured with xwd shows it (task/hud-look's evidence used a scratch crosshair-shot.sh and xwd2png.py); the shot scripts draw before play starts. A script for it belongs in scripts/ only when crosshair shots are wanted again.

## Why it matters
