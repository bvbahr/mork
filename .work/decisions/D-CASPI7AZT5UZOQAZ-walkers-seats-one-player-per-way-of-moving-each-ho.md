---
status: accepted
date: 2026-12-10
read_if:
  - you change the walkers run's seats or add second-client shot evidence
refs:
  - tools/harness/src/run/frame_run.rs#WALKERS
---

# D-CASPI7AZT5UZOQAZ walkers seats one player per way of moving, each holding its keys

## Context
The gaits need shots from a second client (task/locomotion, slice/avatar step 3): a windowed watcher flies viewpoints and shoots each way of moving.

## Decision
walkers seats one headless player per way of moving (idle, strafe, walk, back, run, jump), each holding its keys throughout from once it lands, rather than one walker run through a schedule.

## Why
The watcher's flight cannot be synced to one walker's clock, and a held state is in frame whenever its viewpoint comes up.

## Consequences
- A state that is brief by nature (a jump's air time) is caught or not by when the viewpoint comes up; the row shot carries it (owner, locomotion sheet: jump-shot = leave).
