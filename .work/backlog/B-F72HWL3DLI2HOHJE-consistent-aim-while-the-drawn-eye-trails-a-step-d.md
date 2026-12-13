---
created: 2026-12-10
---

# B-F72HWL3DLI2HOHJE Consistent aim while the drawn eye trails a step: design it

## Why
While the drawn eye rises over a step (`world.remote_easing.step_ms`, task/step-ease), building still aims from the un-eased sim eye (`capi/src/state.rs#CoreApi::aim` uses the shown predicted pose, or `told` on fallback, without step-ease), above the eye the player sees. A click can then take a different block or face than the one under the crosshair, or hit where the crosshair shows nothing. For a single step it settles over step_ms; on a staircase it lasts the whole climb and settles after the last step.

## Notes
- The owner accepted it for now and asked for a design for consistent aim (step-ease sheet, step-aim = backlog, 2026-12-10).
- Constraint: aiming from the drawn eye does not fix it alone. The server casts its own ray and checks the target against it (D-6YBFH3WEBI7SLHEA, the same aim on both ends), so a fix keeps that check or changes the decision.
- From task/step-ease (U-A6JUQW4VHHAANC7Q); `build::aim_from`.
