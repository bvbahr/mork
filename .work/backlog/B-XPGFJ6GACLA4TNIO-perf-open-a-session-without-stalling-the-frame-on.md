---
created: 2026-12-08
---

# B-XPGFJ6GACLA4TNIO (perf) Open a session without stalling the frame on initialising its block

## Why
The frame that opens a session stalls 22 to 53 ms on rob1 initialising the session block (about 100 MB at the shipped view distance, fit), against the 3 ms a main-thread system may take (D-CBCY4M2MH23FPM7A); the player sees a hitch at every join.

## Notes
perf. Initialise the block lazily, as each table is first used, or on a worker before the session is handed to the pump; measure the opening frame on the reference machine after.
