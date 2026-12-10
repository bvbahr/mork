---
created: 2026-12-09
priority: '2'
---

# B-34HS2RYG4D2XUCKU perf: re-judge the budgets set on rob1's numbers on the reference machine

## Why
D-CBCY4M2MH23FPM7A's budgets were set on rob1's numbers. The reference machine moved off rob1 and back (D-RU5OXNOXJ2EKDEIZ), so the move itself no longer calls for re-judging; what remains are the measurement gaps below, judged on rob1's Radeon (D-347OUHNPPROSGV2I; the 2026-12-09 drawn run below drew on another machine's UHD 620 and limits' first trials on rob1's HD 530, so neither is a judgement against a budget). Rescoped by overarching review 24.

## Notes
- Headless, judgeable now: server tick 8 ms p99, resident 2 GiB, join 5 s, bandwidth 256 / 64 kbit/s with 8 Mbit bursts, view distance 128 / 48 m. Recheck D-6SOY4R5SXJMLFWWL's desk cap on the reference machine under the server tick CPU clock.
- Drawn, judgeable now that the display is set (agent1's X11 :0, compositor off): main-thread CPU 8 ms p99, no system over 3 ms.
- After the deferred GPU and memory call (D-I3IQ65MTM54VNXKW): GPU 14 ms p99 and its splits, terrain (D-ZNEPML7YU2PGJMU4), the crowd's share, first frame 3 s (B-PYQWHCN7EXOY4HQR), GPU memory 1 GiB. The first drawn frame run is the data point that call waits on.
- The limit trials (slice/limits) measure much of this as a side effect; do it with them, not twice.
- First drawn frame run on the reference machine, 2026-12-09 (main e00a1fc, bundle 2a28907560, mise run deploy U-TSDTZCY6GIJCNULY frame; UHD 620, Mesa 25.0.7, X :0 uncomposited, powersave, balanced on AC, others 1.4 %; not yet a measured run: deploy's lock form, see slice/limits). GPU p99 11.5 ms (budget 14) of which terrain 7.8 (budget 7, over) and actors 0.69 (budget 4); upload p99 2.9. Main-thread frame CPU p99 3.9 ms (budget 8); frame interval p50 16.6 ms, p99 18.9, vsync-held at 60 Hz. Connect to playable 3.19 s; resident 234 MB. Server tick busy p99 0.69 ms, missed 0. This is the data point the deferred GPU and memory call (D-I3IQ65MTM54VNXKW) waits on.
- Re-fit terrain's GPU cost on runs drawn, which the measured window now reports beside live pages (task/runs-drawn); L-GD2FKL5WRNUN7H5R's per-page fit was made before the client drew runs.
- The pump, actors' pump and worker-job figures are thread CPU from task/pump-cpu on; earlier ones were wall and do not compare.
- The generation work figures (`generation_work`, formerly `world_work`) are thread CPU from task/generation-cpu on; earlier ones were wall and do not compare. GENERATION_WORK_P99_LIMIT's 8 ms was set on wall time and is re-judged here; the first reference machine run read p99 0.28 to 1.0 ms across the world scenarios.
- The UI's text is Dear ImGui's (task/readable-font): its glyphs are baked once and each frame adds a few hundred quads to the UI's draw list, with ImGui's Render in the Draw timing; its frame cost is measured with the frame scenario here.
