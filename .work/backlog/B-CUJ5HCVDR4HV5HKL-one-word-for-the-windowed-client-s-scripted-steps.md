---
created: 2026-12-11
---

# B-CUJ5HCVDR4HV5HKL One word for the windowed client's scripted steps: --ui-steps, with the fields and the usage error following the key table

## Why
`--ui-clicks` now takes keys as well as clicks, and `client/src/ui_window.c` calls the one thing both steps (`Step`, `next_step`, `STEP_KEY_CODES`, `ui_window_steps_left`) and clicks (`clicks_valid`, `clicks_made`, `UiWindow.clicked_revision`); `clicks_valid`'s usage error repeats the key names `STEP_KEY_CODES` holds (overarching review 40, finding 10).

## Notes
- Rename the flag in every script that drives the UI, and derive the usage error's key names from the key table.
- Waits under the pull rule.
