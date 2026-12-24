---
created: 2026-12-24
---

# B-LZNB27KCSMIZ5N2M The window ui check once put a player back half a metre lower than it left

## Why
A suite run failed on it, at a load of 75 on gpc21: "the player left at [0.25, -15.39, 26.2] and was placed at [0.25, -15.95, 26.2]", 0.56 m where the check allows 0.5. It passed in the next run of the same commit. A check that fails now and then costs a suite run each time, and if it is right, a player who leaves in the air or on a step comes back somewhere else.

## Done-when
- It is known why the two places differ, and the check fails only on a rejoin that puts a player where it was not.

## Notes
- `tools/harness/src/run/window_ui.rs`. The log: gpc21:/scratch/agent1/mork-lead-1/U-QQ76ELLU6Y3NYRXD-r3-test.log, from line 201 (task/hunter-states, whose change does not reach a player's step).
- Not looked into. Only the height differs, so look first at a player still coming down as it left, whom the server moved on until it heard of the leaving.
