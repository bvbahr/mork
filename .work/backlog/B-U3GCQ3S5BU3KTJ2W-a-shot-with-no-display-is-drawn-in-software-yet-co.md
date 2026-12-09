---
created: 2026-12-09
needs: owner
---

# B-U3GCQ3S5BU3KTJ2W A shot with no display is drawn in software yet counts as a measurement

## Why
shot without MORK_DISPLAY draws under a virtual X server (play.sh), a software rasteriser, yet counts as a measurement: budget_run_measures (scripts/budget.sh) says yes, it waits for quiet, and deploy verifies its stamp. It is not in bundle-run.sh's drawn list, as it does not read MORK_SOFTWARE_RENDER.

## Notes
- From task/evidence-runs. Decide whether a shot with no display is refused or is not a measurement.
