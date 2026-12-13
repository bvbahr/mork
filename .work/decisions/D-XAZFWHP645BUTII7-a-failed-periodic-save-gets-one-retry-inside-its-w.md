---
status: accepted
date: 2026-12-13
read_if:
  - you handle a storage error in the server
  - you change how a server stops or reports a failed stop
refs:
  - server/src/storage/writer.rs#Schedule
  - server/src/storage/writer.rs#finish
  - server/src/server.rs#stop_and_report
---

# D-XAZFWHP645BUTII7 A failed periodic save gets one retry inside its window, then play stops and the server exits unsuccessfully

## Context
A periodic write can fail. The owner chose how the server meets that (owner, sheet 2026-12-13-persist: write-failure=retry-then-exit).

## Decision
A failed periodic write is retried once, at the next free boundary that still lies inside the unchanged durable window. A second failure, or the window's expiry, stops play and the server exits unsuccessfully; a failed final write never reports a clean stop.

## Why
Carrying on after a failed write would let players build what a crash then loses beyond the minute promised (D-NBS3LU6YPYZ5Y76P), and pausing play to wait for the disk would couple the game to I/O. One retry rides out a transient fault without moving the deadline, and an unsuccessful exit puts the problem in front of the operator rather than in a log no one reads.

## Consequences
Storage faults end a server rather than degrade it; anything that wants recovery in place (another folder, a pause) is a new decision.
