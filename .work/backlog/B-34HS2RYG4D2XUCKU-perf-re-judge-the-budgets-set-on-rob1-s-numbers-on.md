---
created: 2026-12-09
priority: '2'
---

# B-34HS2RYG4D2XUCKU perf: re-judge the budgets set on rob1's numbers on the reference machine

## Why
D-CBCY4M2MH23FPM7A's budgets were set on rob1's numbers; D-I3IQ65MTM54VNXKW makes britkab2 the reference machine, so each is re-judged there.

## Notes
- Headless, judgeable now: server tick 8 ms p99, resident 2 GiB, join 5 s, bandwidth 256 / 64 kbit/s with 8 Mbit bursts, view distance 128 / 48 m.
- Drawn, judgeable now that the display is set (agent1's X11 :0, compositor off): main-thread CPU 8 ms p99, no system over 3 ms, D-6SOYHQKKW7TNWTMS's desk cap.
- After the deferred GPU and memory call (D-I3IQ65MTM54VNXKW): GPU 14 ms p99 and its splits, terrain (D-ZNEPML7YU2PGJMU4), the crowd's share, first frame 3 s (B-PYQWHCN7EXOY4HQR), GPU memory 1 GiB. The first drawn frame run is the data point that call waits on.
- The limit trials (slice/limits) measure much of this as a side effect; do it with them, not twice.
