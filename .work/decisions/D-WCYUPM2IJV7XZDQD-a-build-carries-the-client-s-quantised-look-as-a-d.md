---
status: accepted
importance: structural
date: 2026-12-07
read_if:
  - you change how a build or break names its target, or the aim ray
refs:
  - core/src/build.rs#Look
---

# D-WCYUPM2IJV7XZDQD A build carries the client's quantised look as a direction

## Context
The server first judged builds by sampled sight within a voxel's tolerance, since it had no aim direction and positions lag a tick until prediction.

## Decision
A build carries the client's look quantised to a direction of three i16, and client and server walk the same ray from it in integer steps.

## Why
Angles need libm, whose results differ across platforms, so a ray from angles would not be bit-identical; a quantised direction gives both sides the same blocks with no tolerance.

## Consequences
The tolerance-based sight check is gone; prediction later reuses the same ray.
