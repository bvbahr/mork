---
created: 2026-12-10
---

# B-FAVMUAPB7MRZ6YTC scripts/action.sh seats its players by its own mechanism, not frames.sh's frames_seat

## Why
Overarching review 26: scripts/action.sh keeps its own player list, seating wrapper, lifetime (4,500 ticks) and liveness check, where pitch.sh and walkers.sh use frames.sh's frames_seat and frames_seats_held. A change to how evidence players live now needs two implementations kept alike.

## Notes
Make action.sh's player a naming wrapper over frames_seat that adds only the build arguments, drop its own list and tick count, and check frames_seats_held after shooting. Check its shots still show both builders mid-strike (CI's Scenarios step).
