---
created: 2026-12-22
---

# B-ERJPRGY67JI6OXT5 View settings: what the last review left small

## Why
Left by the last review of view-settings (U-6HKB5US2VUI5RWX2), each small:
- A Retry whose disconnect still finds the command queue full fails at once, instead of asking until its deadline, so the player presses Retry again (`client/src/visit.c`, VISIT_CONNECT).
- A job of the old session that ends after the timings were reset is counted in the next session's profile, so a few samples of a comparison between two view distances belong to the other (`client/src/window_main.c`, `core/src/workers.rs`).
- The scripted client's `@FRAMES` checks its limit before the last digit, so `stand@999999` passes the limit of 100,000 and the run ends by its guard (`client/src/ui_window.c`).

## Done-when
- A retry asks its disconnect again within its deadline
- The timings are reset once the old session is absent, before the new one begins
- A wait past the limit is refused, whatever its digits

## Notes
- Exists on main only once view-settings has merged
