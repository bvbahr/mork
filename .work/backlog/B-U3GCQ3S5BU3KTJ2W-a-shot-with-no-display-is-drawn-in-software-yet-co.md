---
created: 2026-12-09
---

# B-U3GCQ3S5BU3KTJ2W A shot with no display is drawn in software yet counts as a measurement

## Why
shot without MORK_DISPLAY draws under a virtual X server (play.sh), a software rasteriser, yet counts as a measurement: budget_run_measures (scripts/budget.sh) says yes, it waits for quiet, and deploy verifies its stamp. It is not in bundle-run.sh's drawn list, as it does not read MORK_SOFTWARE_RENDER.

## Notes
- From task/evidence-runs. Decide whether a shot with no display is refused or is not a measurement.
- Settled by D-NBONQOCRU2UWE2FN (a drawing measurement runs on a real display unless a software run is asked for by name; its Context names this defect), so not the owner's: shot joins bundle-run.sh's drawn list, and play.sh refuses a shot with no MORK_DISPLAY unless MORK_SOFTWARE_RENDER=1, as frames.sh does; a software shot then measures nothing (budget_run_measures). Fable-checked.
