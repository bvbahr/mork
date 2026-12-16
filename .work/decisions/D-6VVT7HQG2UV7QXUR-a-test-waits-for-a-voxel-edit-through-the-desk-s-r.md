---
status: accepted
date: 2026-12-15
read_if:
  - you write a test that judges perception after a voxel edit
refs:
  - server/tests/night.rs#run_night_hunt_phases
  - server/src/desk.rs#PerceptionReply
---

# D-6VVT7HQG2UV7QXUR A test waits for a voxel edit through the desk's reply, then a perception read's completed tick

## Context
A move or a hand shows in the actors frames, so a test can tell when the sim has it. A voxel edit, such as removing a lamp, shows in no actors frame.

## Decision
The desk edit's reply acknowledges the edit, which is applied at the start of a tick before that tick's perception. A perception read taken after that reply names a completed tick, the barrier, and only reads from later ticks are judged.

## Why
Whichever tick served the edit, every judged read then comes from a tick that perceived it, so a test never judges a mob's sight on the world before the edit.

## Consequences
An actors frame is no fence for an edit; a test that waits on one by frames judges reads that may predate it.
