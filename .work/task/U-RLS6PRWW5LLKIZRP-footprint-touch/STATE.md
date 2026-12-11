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
Run interleaved `frame` deploys on the reference machine (without, with 64 MiB pre-touch, without, with 64 MiB pre-touch) and record the reading.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 added opt-in `--pretouch-heap-mib` client flag and `scripts/frame.sh` argument forwarding; `mise run check` passed
