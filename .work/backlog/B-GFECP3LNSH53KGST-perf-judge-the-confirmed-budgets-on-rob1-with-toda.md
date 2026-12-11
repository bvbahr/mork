---
created: 2026-12-10
priority: '2'
---

# B-GFECP3LNSH53KGST perf: judge the confirmed budgets on rob1 with today's instruments

## Why
The owner confirmed D-CBCY4M2MH23FPM7A's budgets on rob1's Radeon (2026-12-10, drive-calls/2026-12-10-budgets-after-move.ask.json). Several of the figures they were checked against came from instruments that have since changed (wall time become thread CPU, terrain fitted before runs were drawn), so each budget is judged once on rob1 with today's instruments. Replaces B-34HS2RYG4D2XUCKU, written when the reference had moved to britkab2.

## Notes
- Headless: server tick 8 ms p99, client resident 2 GiB, join 5 s, bandwidth 256 / 64 kbit/s with 8 Mbit bursts, view distance 128 / 48 m. Recheck D-6SOY4R5SXJMLFWWL's desk cap under the server tick's CPU clock.
- Drawn: main-thread CPU 8 ms p99, no system over 3 ms; GPU 14 ms p99 and its shares, terrain 7 (D-ZNEPML7YU2PGJMU4), the crowd's share (B-RETNLXFQNLMZ63M3), first frame 0.5 s of the client's own work with the GPU ready, sokol's span a figure of its own (task/first-frame: 0.10 to 0.11 s), GPU memory 1 GiB.
- Re-fit terrain's GPU cost on runs drawn, which the measured window reports beside live pages; L-GD2FKL5WRNUN7H5R's per-page fit was made before the client drew runs.
- The pump, actors' pump, worker-job and generation work figures are thread CPU from task/pump-cpu and task/generation-cpu on; earlier ones were wall and do not compare. GENERATION_WORK_P99_LIMIT's 8 ms was set on wall time and is re-judged.
- The UI's text is Dear ImGui's: its frame cost is measured with the frame scenario here.
- The limit trials (slice/limits) measure much of this as a side effect; do it with them, not twice.
