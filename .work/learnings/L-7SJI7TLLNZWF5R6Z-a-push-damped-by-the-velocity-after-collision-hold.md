---
date: 2026-12-26
read_if:
  - you damp or brake a mob by its own velocity
  - you grade a rule for moving on open ground alone
refs:
  - server/src/spacing.rs
---

# L-7SJI7TLLNZWF5R6Z A push damped by the velocity after collision holds a hunter at a wall for good

## Observation
A push damped by the velocity a hunter has after collision holds it at a wall for good: the wall sets that velocity to none on every tick, so the rule takes it for one at rest. Three stood on one point for 38 s. The rule passed every course on open ground.

## Why it matters
What a wall does to the velocity is not what the hunter was asked to do. A rule that damps or brakes reads the move it last gave, and has a course among walls.
