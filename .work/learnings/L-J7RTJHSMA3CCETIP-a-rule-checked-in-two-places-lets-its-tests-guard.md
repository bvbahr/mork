---
date: 2026-12-26
read_if:
  - you write a test that content or a request is refused
  - you check the same rule at loading and again when the sim is built
refs:
  - core/src/content/server.rs#validate_seed_totals
---

# L-J7RTJHSMA3CCETIP A rule checked in two places lets its tests guard the copy that never runs

## Observation
The rules for how many hordes content may ask for stood where content is loaded and again where the simulation is built. Content that broke one was always refused at the first, and the tests called the second: they stayed green with the first taken out.

## Why it matters
A test of a refusal says something only when it goes in by the door the refused thing comes in by. Where a rule must stand in two places, let both call one function, and test it at the outer one.
