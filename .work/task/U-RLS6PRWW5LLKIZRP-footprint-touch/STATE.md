---
phase: finalize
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
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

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
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
- Instrument, not landed: an opt-in `--pretouch-heap-mib N` client switch and `frame.sh` argument forwarding at `451f785a` on branch `task/footprint-touch` (kept on origin). The unit review (review model, records-only) judged an allocator-specific diagnostic not worth permanent client complexity; its glibc assumptions (top-chunk reuse, dynamic mmap threshold, no trim) hold for this experiment only.
- Reference machine, `frame` at `451f785a`, three interleaved pairs, all six valid (`others` 0.2–0.5 %, exit 0); logs and provenance on the shelf, `U-RLS6PRWW5LLKIZRP/`. Repro: `mise run deploy U-RLS6PRWW5LLKIZRP-without-<n> frame` and `mise run deploy -- U-RLS6PRWW5LLKIZRP-with-<n> frame 600 base --pretouch-heap-mib 64`.

  | pair | without: footprint / load | with 64 MiB: footprint / load |
  |---|---|---|
  | 1 | 15.410 / 11.344 ms | 11.736 / 9.819 ms |
  | 2 | 13.016 / 10.588 ms | 12.130 / 9.781 ms |
  | 3 | 39.931 / 11.714 ms | 12.024 / 9.885 ms |
- Reading, inconclusive on cause: with the heap preconditioned the footprint mark is lower and steady (11.7–12.1 ms); without, it spreads (13.0, 15.4, 39.9 ms). This fits a first-touch share, but preconditioning also changes allocator state and warms the process, and today's code does not reproduce slice/cache's 19.11 ms, so it does not show that first touch explains the 14.81 → 19.11 ms delta. The 39.9 ms run is valid and unexplained (a P-state ramp was not shown). The spread is the open question, filed from Harvest.
- Checks: `mise run check` and `mise run test` passed on the build host at `451f785a`; no CI was dispatched, as no code lands.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning (L-TKKHORI22NV2QY27): A lower isolated startup phase time does not establish a lower startup cost or its cause: preconditioning the heap made `content-footprint` lower and steady on the reference machine but also changed allocator state and warmed the process; judge a startup optimisation by launch-to-first-frame including its preparatory work
- [x] backlog (B-ZN5MGU25JQQLWYBZ): Perf: explain the spread of the startup content footprint without heap preconditioning on the reference machine (13.0, 15.4 and an unexplained 39.9 ms at 451f785a), separating first touch from other startup effects, before attributing slice/cache's +4.3 ms

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 three interleaved pairs on the reference machine through pi's coder (451f785a); unit review: records only, causal verdict inconclusive
- 2026-12-11 phase execute → finalize
