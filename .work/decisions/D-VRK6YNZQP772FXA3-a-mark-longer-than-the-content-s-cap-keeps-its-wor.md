---
status: accepted
importance: structural
date: 2026-12-22
read_if:
  - you change the longest ramp, or an actor's reach or speeds that set it
  - you read a voxel's ramp mode for drawing, movement or sight
refs:
  - core/src/protocol.rs#ramp_cap
  - core/src/world/slope/derive.rs
---

# D-VRK6YNZQP772FXA3 A mark longer than the content's cap keeps its word and is drawn at the cap, which the server tells the client

## Context
The longest ramp follows from the content (D-QZISIUP3SJF32466), so tuning an actor's speed or reach can shorten it under marks players have already made.

## Decision
A stored mark is never rewritten or refused for being longer than the cap. Whoever reads it shortens it to the cap. The server calculates the cap and tells it in `Welcome`; a client uses what it was told.

## Why
Rewriting marks at load would make a retune destroy what players built, and undoing the retune would not bring it back. The cap comes from floating point sums over movement's code, which two builds are not promised to agree on, and a client that drew another cap than the server moves by would show ground that is not there.

## Consequences
- Every reader of a mode needs the cap beside it.
