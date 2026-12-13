---
status: accepted
date: 2026-12-13
read_if:
  - you change when checkpoints are requested or what bounds play between them
  - a writer is slow, busy or failing
refs:
  - server/src/storage/writer.rs#Schedule
  - server/src/storage/writer.rs#Saves
  - server/src/storage/writer.rs#supervise
---

# D-7QZAPFZY7MAYPD4P Checkpoints are paced from capture, and play at risk is judged from the last confirmed cut

## Context
D-NBS3LU6YPYZ5Y76P promises that a crash loses at most a minute of play. The writer works off the sim, so a cut may still be in flight when the next one falls due.

## Decision
The period between checkpoint requests runs from the last capture, and missed requests coalesce into one at the next free boundary. The 60 s of play at risk are counted from the boundary the last confirmed (published) cut represents, and play stops at that deadline whatever is pending.

## Why
Timing the next request from the writer's completion would add storage latency to every period, so a slow disk would quietly stretch the interval between cuts. Only a published cut makes the saved play newer: a cut handed off, a write in progress or an acknowledgement that arrives late changes nothing on disk, so measuring the risk from any of them would let a stalled writer exceed the promise.

## Consequences
A busy writer costs coalesced cuts, never a longer risk window; an independent supervisor holds the same deadline so a blocked sim cannot keep the server open past it.
