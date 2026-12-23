---
created: 2026-12-08
---

# B-XPGFJ6GACLA4TNIO (perf) Open a session without stalling the frame on initialising its block

## Why
The frame that opens a session stalls 22 to 53 ms on rob1 initialising the session block (about 100 MB at the shipped view distance, fit), against the 3 ms a main-thread system may take (D-CBCY4M2MH23FPM7A); the player sees a hitch at every join.

## Notes
perf. Initialise the block lazily, as each table is first used, or on a worker before the session is handed to the pump; measure the opening frame on the reference machine after.
- The owner's first play profile (Iris Xe laptop, build b9ee4e4536; slice/perf-hud's Evidence, dev-proc dig U-GEEC7FCEUHFLLWEH) has one 34 ms CPU frame at 1.2 s, its visit 28.4 ms, as a session opens: likely this stall, seen in play.
- 2026-12-22: the block has grown with the slopes: 354 MB at the default 128 by 96 m and 684 MB at 184 by 96 m (the session's footprint of each offer), so by bytes the stall is about 78 to 187 ms at the default, where the note above had 100 MB. task/largest-view's trial-view-shipped run measures it.
- Nothing times how long the session block's init stalls the join: 78 to 187 ms at 128 by 96 m is an estimate (from task/largest-view).
