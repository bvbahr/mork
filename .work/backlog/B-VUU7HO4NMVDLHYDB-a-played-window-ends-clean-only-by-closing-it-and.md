---
created: 2026-12-09
priority: '3'
---

# B-VUU7HO4NMVDLHYDB A played window ends clean only by closing it, and no test holds that clean end

## Why
A played window has no in-game quit, only closing the window, which ends clean through mork_core_shutdown's goodbye. No test holds that clean end: window-play.sh ends its client by a signal, which the server counts lost. A regression in the goodbye on close would pass the suite.

## Notes
- From task/keys-stop (U-2R7UII7LT5VR4EKM).
