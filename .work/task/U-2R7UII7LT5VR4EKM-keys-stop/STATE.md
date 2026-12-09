---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - A windowed client run with neither --shot nor --ticks stays in the world until the player quits; WASD, the turn keys and jump keep working
  - A drawn suite step (window play) holds it, failing on the pristine client
  - The server's stop report prints steps stalled and load overruns
  - CI (linux, windows) is green; the owner confirms in play
---

# task/keys-stop

## Purpose
The owner's keys stopped about 9 s into mise run run: the window client ran its visit as a timed probe and left the session while being played (owner's report, drive-calls/2026-12-08-keys-stop).

## Scope
In: the windowed client's visit staying in the world while played (neither --shot nor --ticks); a drawn suite step that holds it; steps stalled and load overruns in the server's stop report.
Out: an in-game quit (closing the window is the player's way out, and it ends the session clean); the allocation test's build flake (backlog below).

## Context & constraints
The visit was a timed probe in both mains: once playable and its ticks heard (content `visit.ticks`, 20) it ended the session. task/doll-proportions, not yet on main, adds the same mechanism for the camera path: `Visit.stays`, set by the driving client each frame, and `heard`; this unit takes its visit.c and visit.h hunks verbatim, so there is one notion of a visit that stays, and sets `stays` for a played window. Whichever lands second sets `app.visit.stays = played() || stays_for_path();`.


## Next
Awaiting the owner's play on the demo at 57817a6 (shelf demo/client-manual.md, What to judge): keys keep working past 10-20 m until the window closes, and the visit ends clean. Then read the demo server's counters into Evidence, finalize and close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Cause, from the owner's server log (dert drop 20261208-220909-b80af5f9/play-server.log, build 7a9e076): `sessions: started 1 clean 1 declined 0 lost 0`, `connections: ended 1 ... in 9270 ms`, `tick: ticks 330 missed 0`. The client said goodbye about 9 s in; with --sessions 1 the server then stopped. The sim was healthy (tick busy p99 0.39 ms); the one late input is not involved.
- Before (pristine client, window-play.sh on rob1): `mark connect-to-playable: 606.115 ms`, `heard 20 ticks, up to server tick 216, holding 125 chunks`, `visit-result OK`, `FAIL: the played client's visit left the world`, status 1.
- After (rob1): `mark connect-to-playable: 450.974 ms`, `ok: the played window client stayed in the world`; again after the change to the shared `stays` flag.
- After the review's fixes (rob1): `ok: the played window client stayed in the world, playable after 193.185 ms, held 2 s`, the whole script 7.2 s, no client, X server or server left behind.
- CI 48177279158 (first form of the fix, VISIT_STAYS; its report line still printed `settled`, since dropped): linux and windows green; `--- window play: 8 s`, `ok: the played window client stayed in the world`; the stop report's `residency: steps held 6 load overruns 0 settled true`.
- owner (2026-12-09): keys keep working, fixed. The demo server's counters were lost: it was stopped by the harness's task stop, which killed it before it printed them

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: L-YRNJK3TXR3K7JSKU updated on this branch: a run with neither --shot nor --ticks is for play and its visit stays; it ends at a quit (clean) or at its timeout (lost)
- [x] backlog: a played window has no in-game quit, only closing the window (which ends clean through mork_core_shutdown's goodbye), and no test holds that clean end: window-play.sh ends its client by a signal, which the server counts lost
- [x] backlog: allocation's steady_ticks test failed on CI 48170350947 (task/naming-calls-2, no behaviour change) with "4 breaks and 0 placings applied, 3 builds ignored" (server/tests/allocation.rs:241); passes on main 7a9e076; a flake in the scripted client's builds, not this unit's cause (that client has no visit)
- [x] perf: no performance surface in the fix; the suite gains the drawn step window play, which waits for the playable mark and then holds the content's ticks plus a second (about 3 s on rob1), counted in the build host's 120 s suite budget and outside CI's

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 cause found from the owner's server log (clean session end at 9.3 s) and reproduced by window-play.sh on the pristine client; fix and stop-report counters committed, CI 48177279158 green
- 2026-12-09 visit stays rebuilt on task/doll-proportions' `stays` and `heard`, so the two units share one mechanism; window-play passes on rob1
- 2026-12-09 Fable review addressed: a leave after a stay takes a fresh deadline, window-play waits for the playable mark and fails on a failed visit, the stop report drops `settled`, `played()` is `for_play()`, the records say a closed window ends clean
- 2026-12-09 merged to main (merge/keys-stop, CI 48187851944 green; main's later records-only merge resolved B-2FX4)
- 2026-12-09 owner judged it fixed; perf: window play counted in the build host's suite budget, none else
- 2026-12-09 phase execute → finalize
