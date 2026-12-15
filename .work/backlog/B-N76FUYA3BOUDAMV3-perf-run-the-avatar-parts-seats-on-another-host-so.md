---
created: 2026-12-11
---

# B-N76FUYA3BOUDAMV3 perf: run the avatar parts' seats on another host, so the frame interval measures the client alone

## Why
With seven headless players beside it, the windowed client's frame interval p99 is 13.3–14.1 ms in the avatar parts, though its own main-thread frame (p99 1.4–1.6 ms) and GPU (p99 7.2–8.6 ms) stay low: the seats share the reference machine's CPU, so the parts' felt cadence is pessimistic and does not judge the client alone.

## Notes
perf. From task/avatar-measure (U-PCDQYMJ3HGXCWKRQ), runs 20261211T095723Z, 100301Z and 100826Z-scenarios. The seats are the frame-players runs' (`PLAYERS_SEATS` in tools/harness/src/run/frame_run.rs), started on the same host by the harness's run body. Seats on another host would measure the client alone; the interval is not a budget today, so this matters once cadence is judged.
