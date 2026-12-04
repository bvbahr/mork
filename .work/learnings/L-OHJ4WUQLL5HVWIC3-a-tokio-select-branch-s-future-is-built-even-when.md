---
date: 2026-12-04
read_if:
  - you write a tokio select! with an if precondition
refs:
  - server/src/session.rs
---

# L-OHJ4WUQLL5HVWIC3 A tokio select! branch's future is built even when its precondition is false

## Observation
In the reshaped session loop, an `expect` inside a branch's future expression panicked although the branch's `if` guard was false: select! evaluates every branch's expression before checking the guards.

## Why it matters
A guard does not protect the expression it guards; anything that may fail there must be made lazy or fall back without panicking.
