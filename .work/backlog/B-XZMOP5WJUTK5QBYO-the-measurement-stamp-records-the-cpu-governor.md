---
created: 2026-12-08
---

# B-XZMOP5WJUTK5QBYO The measurement stamp records the CPU governor

## Why
D-RD4M4XKIL3AKTVZI has the stamp record whatever moves a number, and the CPU governor roughly doubles rob1's CPU timings (L-B4FDU6J4UGHQGRBS), with budgets judged on powersave (D-CBCY4M2MH23FPM7A). scripts/stamp.sh records no governor or frequency, so units write it into their Evidence by hand and a run on the wrong governor passes as evidence.

## Notes
From the overarching review of 2026-12-08 (part 1, B1). Read scaling_governor under /sys/devices/system/cpu into the stamp, say when cores differ, and judge it like the gpu line: refuse a run whose governor is unknown, flag one off powersave.
