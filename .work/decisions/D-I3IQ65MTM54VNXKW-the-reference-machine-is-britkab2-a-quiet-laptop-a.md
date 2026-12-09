---
status: accepted
date: 2026-12-09
read_if:
  - you set or check a performance budget
  - you measure frame, tick or memory costs
  - a criterion names a machine to measure on
  - you deploy a run to the reference machine
refs:
  - tools/harness/src/verdict.rs#logs_hold
  - scripts/budget.sh#budget_run_verdict
  - scripts/env.sh#display_needed
  - scripts/deploy.sh
  - tools/harness/src/stamp.rs
  - tools/harness/src/verdict.rs#run_verdict
  - scripts/bundle-run.sh
  - scripts/budget.sh#budget_run_measures
supersedes:
  - D-RT4GMB2MWNBOLGCO
---

# D-I3IQ65MTM54VNXKW The reference machine is britkab2, a quiet laptop agents measure on through deploy; rob1 stays the build host

## Context
rob1 (i7-6820HQ, Radeon HD 8890M, 32 GB), the reference machine since D-RT4GMB2MWNBOLGCO, is shared with other projects' sessions: at load 18 to 50 on 8 threads on 2026-12-08/09, the suite's judged runs and mesh-p50's series were void or never started. A budget judged on a machine other projects load measures their load.

## Decision
- The owner's call (2026-12-09): britkab2, a quiet laptop of the owner's (i5-8250U, 15 W, Intel UHD 620, 7.6 GB, Debian 13), is the reference machine. The game's budgets are judged there. AGENTS.md's Drive and this decision alone name it; records and code say "the reference machine".
- Nothing is built or installed there: a measured run is a bundle that `mise run deploy` ships from the build host and runs under the measurement lock, held exclusively by the run.
- rob1 is the build host: agents build there under its lock held shared. The suite's time stays judged there (D-4DCUEZRCVRYPM5K4) until the suite can run from shipped binaries (backlog).
- Draws on agent1's own Plasma X11 session on :0 with the compositor off; deploy passes it as `MORK_DISPLAY=:0`.
- Power: the platform profile balanced, on AC, the powersave governor; each recorded on every run's stamp, and a change during a run refuses the stamp.
- Which GPU and memory D-CBCY4M2MH23FPM7A's GPU and memory budgets are for is deferred (the owner's call): a first drawn run on the UHD 620 is a data point, then the owner chooses on numbers. Until then those budgets stand as set for rob1's Radeon and judge nothing new.
- turd1 stays a second data point, measured when the owner runs it. D-MGVB3Y5TZOICNH6Y stands for rob1's historical numbers.

## Why
Quiet (others' share 0.0 to 0.9 % over every counted run there), the owner's own, and reachable without the owner. Balanced is the conservative side: a budget met there holds at performance, and a player's laptop runs balanced; balanced repeated within 1 % on the bench. A display of agent1's own exposes nothing of the owner's session, and an uncomposited X11 one is the measurement path D-NBONQOCRU2UWE2FN asks for.

## Consequences
- The budgets set on rob1's numbers are re-judged on the reference machine, the GPU and memory ones after the deferred call.
- Runs that measure (budget.sh#budget_run_measures: one of bundle-run.sh's measurements and, when it draws, not drawn in software) go through one gate (budget.sh's budget_run_wait and budget_run_verdict): the frame runs, ui-screen, world, bench and a shot on a display wait for a quiet host and are void, before their client's or server's failure is judged, on load during the run, an unverified stamp and, when measured, a governor other than powersave or, when they drew, a compositor on the display; evidence runs (doll-close, doll-grounded, pitch) and software-drawn runs (the frame runs and the shot alike, asked for by MORK_SOFTWARE_RENDER=1, env.sh's display_needed) are neither waited for nor judged; a drawn run on MORK_DISPLAY whose client drew with a software renderer is refused (exit 2) at the verdict, before it is judged void (the harness's verdict, tools/harness/src/verdict.rs#run_verdict, D-NBONQOCRU2UWE2FN). Deploy holds a run's logs to a complete stamp unless the target's answer in them says it measures nothing; logs with no answer are held (`harness logs-hold`, tools/harness/src/verdict.rs#logs_hold). The starting power profile and supply are not judged (B-AHDLGENGYCIIONZC).
- rob1's lock no longer gates measurements, only builds and the suite's timing.
