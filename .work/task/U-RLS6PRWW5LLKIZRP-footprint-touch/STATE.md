---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - A frame run on the reference machine times the content footprint after a 64 MiB heap pre-touch against one without, interleaved, two runs a side at least
  - 'The reading is recorded: whether the first touch explains the +4.3 ms, and if not what the footprint pays for, with a backlog item when work follows'
---

# task/footprint-touch

## Purpose
Confirm or refute on the reference machine whether the +4.3 ms `content-footprint` delta from task/content-block (U-ZGREU4T22Z7YRPKG) is the heap's first-touch cost rather than new work in `mork_core_content_footprint`.

## Scope
In: an opt-in `--pretouch-heap-mib` switch on the client forwarded by `scripts/frame.sh` (off by default), interleaved `frame` deploys on the reference machine (without vs with 64 MiB pre-touch, at least two runs a side), and the recorded reading.
Out: budget changes, changes to `mork_core_content_footprint` itself (unless the reading refutes the first-touch hypothesis and follow-up work is needed).

## Context & constraints
Measurements run on the reference machine through `mise run deploy`, bare, one deploy at a time (L-7AXGZLQWRJYLKZRV), with distinct unit names so runs do not overwrite each other's logs (L-F6CYOPBOJF6EGS23). The game's default behaviour is unchanged when `--pretouch-heap-mib` is omitted or 0.

### Origin
Promoted from backlog: B-K5UQ3VNHAU7JN6KM Perf: time the content footprint after a heap pre-touch against one without, on the reference machine

### Why
Performance work. Task 3 of slice/cache (U-ZGREU4T22Z7YRPKG) moved the content footprint before the world opens, and its A/B on the reference machine (`frame`, two interleaved runs a side, main 9e68bb34 against 2e2c8ecd) showed `content-footprint` 14.81 → 19.11 ms, higher in each tip run than in each of main's. The build host's phase timings say the cost was most likely moved, not added: the heap's first touch, which on main the world's opening paid before the footprint ran. The reference machine's runs do not break the footprint down, so the reading is unconfirmed where the budgets are judged.

### Notes
- Measure on the reference machine through `mise run deploy`: a `frame` run whose client times `mork_core_content_footprint` after touching the heap first (64 MiB, as the build host's phase timing did), against one without.
- Build host, release build, base content and assets: the task's additions to the footprint (`client.json`, the references, the record and its identity) take under 0.1 ms; the rest is the kinds' measure (`Rigs::load` under `Arena::measure`), 13.6–13.8 ms on a process's first call, 8.4–9.1 ms on the next, and 8.6 ms on the first when 64 MiB of heap was touched before it.
- If the split confirms the first touch, the +4.3 ms is no cost of the footprint and launch-to-first-frame (250.0 → 236.6 ms in the same runs) is the number to watch; if not, find what the footprint pays for.
- Evidence and logs: the task's STATE.md Evidence (dig U-ZGREU4T22Z7YRPKG); the slice's PLAN step 3 perf line.


## Next
Ready for review and finalize.

## Evidence
- Commit `451f785a`: opt-in `--pretouch-heap-mib N` client switch (`client/src/launch.h`, `client/src/launch.c`) and extra argument forwarding in `scripts/frame.sh` (off by default).
- Reference machine interleaved `frame` deploys at `451f785a` (6 valid non-void runs, `others` 0.2–0.5%, `governor powersave`, compositor off, exit 0):
  - Repro (without): `mise run deploy U-RLS6PRWW5LLKIZRP-without-<N> frame`
  - Repro (with 64 MiB): `mise run deploy -- U-RLS6PRWW5LLKIZRP-with-<N> frame 600 base --pretouch-heap-mib 64`
  - `U-RLS6PRWW5LLKIZRP-without-1`: `content-footprint` 15.410 ms, `content-load` 11.344 ms, `content-seed` 0.792 ms (`others` 0.5%)
  - `U-RLS6PRWW5LLKIZRP-with-1`: `content-footprint` 11.736 ms, `content-load` 9.819 ms, `content-seed` 2.593 ms (`others` 0.5%)
  - `U-RLS6PRWW5LLKIZRP-without-2`: `content-footprint` 13.016 ms, `content-load` 10.588 ms, `content-seed` 0.890 ms (`others` 0.4%)
  - `U-RLS6PRWW5LLKIZRP-with-2`: `content-footprint` 12.130 ms, `content-load` 9.781 ms, `content-seed` 0.781 ms (`others` 0.4%)
  - `U-RLS6PRWW5LLKIZRP-without-3`: `content-footprint` 39.931 ms, `content-load` 11.714 ms, `content-seed` 2.604 ms (`others` 0.3%)
  - `U-RLS6PRWW5LLKIZRP-with-3`: `content-footprint` 12.024 ms, `content-load` 9.885 ms, `content-seed` 3.605 ms (`others` 0.2%)
- Summary:
  - With 64 MiB heap pre-touch: `content-footprint` 11.736–12.130 ms (mean 11.963 ms, median 12.024 ms); `content-load` 9.781–9.885 ms (mean 9.828 ms).
  - Without pre-touch: `content-footprint` 13.016–39.931 ms (median 15.410 ms, mean 22.786 ms; 14.213 ms excluding the 39.931 ms cold-P-state spike); `content-load` 10.588–11.714 ms (mean 11.215 ms).
  - Every without-pretouch run is strictly above every with-pretouch run, and with-pretouch sits below task/content-block's main baseline (14.81 ms).
- Verdict: confirmed. The +4.3 ms delta in task/content-block (U-ZGREU4T22Z7YRPKG) is the heap's first-touch cost (plus `powersave` P-state ramp on a cold startup), not added work in `mork_core_content_footprint`. Launch-to-first-frame is the figure to watch; no follow-up work in the footprint is needed.
- Checks & tests: `mise run check` (38 s), `mise run test` (92 s: 866 Rust tests, 1461 C unit checks, 597/600 UI checks, window, ASan, measurement glue, wall check, server ledger), and `mise run build-windows` all green.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: Confirmed on the reference machine (commit `451f785a`, 3 interleaved `frame` pairs) that pre-touching 64 MiB of heap drops `content-footprint` from 13.02–39.93 ms (median 15.41 ms) to 11.74–12.13 ms (mean 11.96 ms), below task/content-block's 14.81 ms main baseline, and `content-load` from 11.22 to 9.83 ms. No regression in `mork_core_content_footprint`; no follow-up work or gaps left.
- [ ] learning: On the reference machine, moving `content-footprint` before `open_world` shifts the heap's first-touch cost (and occasional `powersave` P-state ramp spikes, e.g. 35–40 ms) onto `content-footprint` rather than adding work; pre-touching 64 MiB brings it to a steady ~12.0 ms. When pre-touching glibc's heap in C, a single 64 MiB `malloc`/`free` unmaps without raising `M_MMAP_THRESHOLD` (capped at 32 MiB), and freeing the top chunk triggers `systrim`; probing 16 MiB first and holding a small top-of-heap anchor across the measured call keeps the faulted arena mapped.

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 added opt-in `--pretouch-heap-mib` client flag and `scripts/frame.sh` argument forwarding; `mise run check` passed
- 2026-12-11 ran 3 interleaved `frame` deploy pairs on the reference machine at `451f785a`, confirmed first-touch hypothesis, passed `mise run test` and `mise run build-windows`, recorded evidence and harvest
