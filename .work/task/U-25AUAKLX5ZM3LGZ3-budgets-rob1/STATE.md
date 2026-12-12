---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - Each budget the item lists is measured on rob1 with today's instruments (thread CPU, drawn terrain), reusing the limits slice's reports where they already measure it, and judged held, missed or unmeasurable, with its figure and the command that reproduces it
  - Terrain's GPU cost is refitted on drawn runs; GENERATION_WORK_P99_LIMIT is re-judged on thread CPU; D-6SOY4R5SXJMLFWWL's desk cap is rechecked
  - 'No budget, limit or target changes: every change proposed goes to the owner as a reviewed sheet'
---

# task/budgets-rob1

## Purpose
Judge the confirmed performance budgets with the current clocks, render path and workloads, separating a missing instrument from a pass.

## Scope
In: the standing scenarios, drawn terrain cost, the framed crowd and the desk's stress shapes.
Out: changing any instrument, budget, content value or target.

## Context & constraints
Use valid stamped reference-machine runs only. Reuse limits where the workload and instruments match. Changes go to the owner through independent review.

### Origin
Promoted from backlog: B-GFECP3LNSH53KGST perf: judge the confirmed budgets on rob1 with today's instruments

### Why
The owner confirmed D-CBCY4M2MH23FPM7A's budgets on rob1's Radeon (2026-12-10, drive-calls/2026-12-10-budgets-after-move.ask.json). Several of the figures they were checked against came from instruments that have since changed (wall time become thread CPU, terrain fitted before runs were drawn), so each budget is judged once on rob1 with today's instruments. Replaces B-34HS2RYG4D2XUCKU, written when the reference had moved to britkab2.

### Notes
- Headless: server tick 8 ms p99, client resident 2 GiB, join 5 s, bandwidth 256 / 64 kbit/s with 8 Mbit bursts, view distance 128 / 48 m. Recheck D-6SOY4R5SXJMLFWWL's desk cap under the server tick's CPU clock.
- Drawn: main-thread CPU 8 ms p99, no system over 3 ms; GPU 14 ms p99 and its shares, terrain 7 (D-ZNEPML7YU2PGJMU4), the crowd's share (B-RETNLXFQNLMZ63M3), first frame 0.5 s of the client's own work with the GPU ready (task/first-frame: 0.10 to 0.11 s), sokol's span a figure of its own, GPU memory 1 GiB.
- Re-fit terrain's GPU cost on runs drawn, which the measured window reports beside live pages; L-GD2FKL5WRNUN7H5R's per-page fit was made before the client drew runs.
- The pump, actors' pump, worker-job and generation work figures are thread CPU from task/pump-cpu and task/generation-cpu on; earlier ones were wall and do not compare. The original item conflated the 100 ms suite guard GENERATION_WORK_P99_LIMIT with the measured 8 ms target; the latter is re-judged.
- The UI's text is Dear ImGui's: its frame cost is measured with the frame scenario here.
- The limit trials (slice/limits) measure much of this as a side effect; do it with them, not twice.


## Next
Lead: close after verifying the corrected evidence and harvest. No numerical change proposed.

## Evidence
[Report, commands and fit inputs](http://10.11.1.21:8765/_/s/mryeeeixd6). Times in ms unless noted. CPU means thread CPU, GPU means timer queries. Percentile comparisons take the high end of each bucket. The standing scenarios passed. D-NDLPFZEBKPAENHEZ’s working reference of 128 actors held; larger crowds are exploratory. The 720p results do not establish native-1080p UI performance.

| Budget | Figure | Verdict | Source |
|---|---|---|---|
| 60 fps / 16.7 ms at 720p | 184.3 fps at full horizon; worst play interval p99 ≤12.543, not a worst-frame guarantee | held | V128; S players |
| View 128 m horizontal / 48 m vertical | 16 / 6 chunks each way; 14,157/14,157 meshed at open and close | held | S unsynced; V128 |
| Server sized for 8; tick CPU p99 ≤8 at 30 Hz | 8 standing 0.311; run 1.615; clean roof 4.927; full-view eight-client players / eyes 0.847 / 0.903 | longer phases held | S world + players + eyes servers |
| Load overruns / missed ticks 0 | 0 / 0 including full view | held | S world + players + eyes servers |
| Desk 24 edits, spawn weight 23; ≤8 | 24 × 195 µs = 4.680; failed spawn 4.914; spawn + edit 4.964 (means); p95 5.695 over 36 desk ticks | fixture held; desk tick p99 unmeasured | S desk |
| Generation work p99 ≤8 | 3.135 clean roof; 3.103 walk; full-view generation also held | held | S world + players + eyes servers |
| Client resident ≤2 GiB | 140,488,704 B worst judged exit; 252,084,224 B at session freeze | sampled residency held; peak unmeasured | S players |
| LAN playable ≤5 s | 3.184 s viewer, 3.331 s drawn, 3.022 s whole-view trial | single joins and joins among idle players held | S world + unsynced; V128 |
| Eight simultaneous joins | drawn clients 22.018 / 19.744 s | separate sharing workload, not judged | S players / eyes; D-GMUQHCL2EVCVVUDV |
| Down steady ≤256 kbit/s/player | 40/24 m: seven players walk 142, stand 132; eight stand 151 | reduced view held; full-view steady down unestablished | S world |
| Up steady ≤64 kbit/s/player | 1,222,780 B received in 20.007 s ≈489 kbit/s over **entire** connection including join, not steady | unmeasurable | S unsynced server |
| Burst ≤8 Mbit/s | 4.886 full-view viewer walk; builder busiest 0.218, clean roof 0.610 | held | S world |
| Main CPU p99 ≤8 | 2.239 unsynced; 4.607 at 300 | held | S; C |
| Named systems ≤3 every frame | 1.672 pump; 2.887 actors-pump at 300; 128 passed 5/5 | held | S; C; A |
| Same rule at exploratory 192 / 256 | actors-pump maxima 3.379 / 3.201, one breach run in five each | frame boundary unsettled | A14 / A03 |
| Viewer pump p99 ≤3 | 0.295; play pump / actors-pump / worker-job p99 ≤0.951 / 0.100 / 2.143 (worker off main) | held | S world + play |
| UI CPU under system rule | Dear ImGui UI p99 / max 0.165 / 0.209 on join screens; play UI p99 ≤0.082, max 0.278; not text alone | held | S ui-screen + play |
| GPU p99 ≤14 | 8.191 players; 8.774 at 300 | held | S; C |
| Terrain GPU p99 ≤7 | 5.247 players, 5.119 eyes, 4.159 unsynced; fixed horizon 3.370 | held | S; V128 |
| Actors + upload ≤4 | 1.882 eyes; 2.135 at 128; 3.951 at 256 (5/5 held) | held | S; A |
| Same share at 300 | 4.374 + 0.197 = 4.571 (301 drawn); earlier 384 reached 5.792 | exceeded share, exploratory only | C; L actors |
| UI + post GPU ≤1 | ui-screen **whole GPU** p99 1.935; no isolated span in play | unmeasurable | S ui-screen; `client/src/gpu.h` |
| First frame own work ≤500 | 119.516 own + 4,218.260 sokol = 4,337.776 launch; only own judged | held | S unsynced |
| GPU memory ≤1 GiB | unknown on all three play paths, not zero | unmeasurable | S; B-FOYAMUIRWG6ZJ7LT |

S, V, C: clean `7594480851`, i7-6820HQ powersave, headless world or Radeon VERDE (radeonsi Mesa 25.0.7), 1280×720 window on 1920×1080 at 60.02 Hz, compositor off. Each `mise run deploy U-25AUAKLX5ZM3LGZ3` followed by:

- S `scenarios` [20261212T192307Z-scenarios](http://10.11.1.21:8765/_/s/snmy6gstw2), others 0.4–1.0%. The seven systems are those in `tools/harness/trials.json`; `visit` (48.254 max unsynced) is outside the list. The scenario evidence omits in-play RSS samples taken by `client/src/window_main.c:1133–1146`. The originating backlog premise is stale: `server/tests/world.rs` sets `GENERATION_WORK_P99_LIMIT` to 100 ms as a gross suite guard; `tools/harness/trials.json` retains the 8 ms measured `world.generation` target. `desk.full_tick.cpu` is estimated from per-edit CPU, and the two spawn shapes read separately under D-6SOY4R5SXJMLFWWL.
- V `trial-view`, report SHA-256 prefix `632b473993ba`, others 0.6–2.3%. Earlier view trial predates fog and beam shader changes. OLS over nine whole stationary windows (32/64/128 m once, 160/192 m three times each): `gpu-terrain` p99 high in µs = 530.51 + 0.272668 × `window:` runs drawn, R² 0.9967, largest absolute residual 0.241 ms. Four 16-quad runs cost 1.091 µs in slope versus L-GD2FKL5WRNUN7H5R's 1.17 µs per whole drawn page and ~1 ms intercept. Not a speedup comparison or a universal cap: C's 6,136 runs predict 2.204 ms but read 2.933. V joined at 160 m in 4.632–4.790 s; all three 192 m joins missed (5.896–6.009 s), outside the target.
- C `crowd 300`, stamp SHA-256 prefix `03d15944b106`, others 0.6%. 2,168 frames over 20.009 s. The single deploy measures; it does not judge. Add the upper p99s as the actors trial does.

Reused limits: A `8fc9e5ef97`, `mise run deploy U-X5SCOV2KF2G6VDXU crowd N` for N = 128, 192, 256 in order five times (01–15), D-NDLPFZEBKPAENHEZ, limits Evidence at `5cc5215b^`. One extra drawn. L `85ccf750cb`, `mise run deploy U-X5SCOV2KF2G6VDXU trial-actors` and `mise run deploy U-X5SCOV2KF2G6VDXU trial-players` ([comparison](http://10.11.1.21:8765/_/s/odoquyxbnm), reference side only).

## Harvest
- perf: judged current budgets, refit terrain and checked the 300 crowd; no optimisation or budget changes. Crowd excess belongs with B-H4A3HQP4RZLBSDJG, spikes with B-Y2USTBOURUFGQ3NX, unknown GPU memory with B-FOYAMUIRWG6ZJ7LT. No full-screen UI claim.
- [x] learning: L-GD2FKL5WRNUN7H5R records the drawn-run fit and its viewpoint limitation.
- [x] backlog: B-RETNLXFQNLMZ63M3 and B-H4A3HQP4RZLBSDJG record 300 framed actors; D-CBCY4M2MH23FPM7A cites the result without changing the share.
- [x] backlog: B-ZE4HUINVRC2FSWMX steady per-player uplink.
- [x] backlog: B-IIHVR5MQMSTQB5DQ isolated UI + post GPU time.
- [x] backlog: B-47FKD242TFY3YOMP peak client residency in play.
- [x] backlog: B-5MJ655G37MPYXPNP desk tick CPU p99.
- [x] backlog: B-2A7BOWBMRMBGMAOP full-view steady downlink.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 Reference scenarios, view trial and missing 300 crowd rung valid; reused limits' actor and player rungs. No changes proposed to any budget, limit, timer or target.
- 2026-12-12 Shelf report 4a4a380 pushed; its table matches Evidence. `mise run check` passed in 31 s of 60; dev-proc check passed with the unrelated test-shape parent cursor warning.
- 2026-12-12 Independent review corrections: separated reference and exploratory loads, sampled figures and missing measurements. Shelf d0474ab pushed; tables compared equal. Instrument gaps harvested; no owner call.
- 2026-12-12 phase execute → finalize
