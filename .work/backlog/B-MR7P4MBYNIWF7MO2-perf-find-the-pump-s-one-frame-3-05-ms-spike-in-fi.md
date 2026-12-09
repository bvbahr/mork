---
created: 2026-12-07
---

# B-MR7P4MBYNIWF7MO2 (perf) Find the pump's one-frame 3.05 ms spike in fit's frame run

## Why
fit's quiet frame run on rob1 (powersave, 72892aa) had pump p99 1.44 ms but one frame at 3.05 ms against the 3 ms main-thread bound; the owner merged fit with it (2026-12-07).

## Notes
perf. Logs: $MORK_BUILD/db4833954864/deploy/fit-U-333QZIPE2XNELDGU-80106a8ebe/. Find which system the frame spent it in; an earlier fit pump max of 3.09 ms came from per-pump limits raised fourfold.
- Both figures were wall time; since task/pump-cpu `timing pump` is the API thread's CPU: re-measure before looking for a cause in the code.
