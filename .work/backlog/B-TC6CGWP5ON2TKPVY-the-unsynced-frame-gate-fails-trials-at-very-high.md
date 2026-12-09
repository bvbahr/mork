---
priority: "3"
created: 2026-12-09
---

# B-TC6CGWP5ON2TKPVY The unsynced frame gate fails trials at very high frame rates by a hair

## Why
frames.sh's unsynced gate (frame interval at most 15 tenths of the work in it) failed the view trial's 32 m floor rung on the reference machine in 2 of 9 trials (719 us against 718.5, and 743 against 730.5), at about 1,350 fps, where a little scheduling moves the ratio; each ended the whole trial `failed` before any rung that matters.

## Notes
Make the gate robust at such frame rates: an absolute floor in microseconds beside the ratio, or a miss judged void (run again) rather than failed. See scripts/frames.sh.
