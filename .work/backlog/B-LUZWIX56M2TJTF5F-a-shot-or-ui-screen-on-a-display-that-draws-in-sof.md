---
created: 2026-12-09
priority: '2'
---

# B-LUZWIX56M2TJTF5F A shot or ui-screen on a display that draws in software passes as a measurement

## Why
D-NBONQOCRU2UWE2FN refuses a software renderer unless asked for by name, but only frames.sh's frames_gates checks what drew (`frames_software_renderers`); play.sh's shot and ui-screen.sh on a MORK_DISPLAY whose GL is llvmpipe end a full stamp and pass.

## Notes
- From overarching review 18. After task/measure-gate, on its gate.
- One check, beside display_needed and window_client in env.sh, of the client's `gpu` line on MORK_DISPLAY, which frames_gates, ui-screen.sh and play.sh's shot all call; a software run asked for by MORK_SOFTWARE_RENDER=1 stays valid and unjudged.
- stamp-test.sh: a shot and a ui-screen with a llvmpipe gpu line on a named display fail.
- Harvest: D-NBONQOCRU2UWE2FN's sentence "The check is one, env.sh's display_needed…" gains the renderer check.
