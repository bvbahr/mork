---
date: 2026-12-28
read_if:
  - you test how a body walks, climbs or falls
  - you count how many walks or steps succeed
refs:
  - core/src/movement/facets/walk_tests.rs
  - core/src/movement/facets/step_tests.rs
---

# L-VH37JMQ6XB7JGBJ2 A test of movement can pass without showing the movement: read success from where the body is, not from what the code reports

## Observation
Tests of the body on faceted ground passed for the wrong reason in several ways:
- Walks up a block counted as done "at the right height", also for bodies that stood beside it. A probe after the step also saw contact that the step itself never had.
- The limit on a climb was checked on every lift the code reported, while a turned speed threw a body 2 m up and reported none.
- A box as wide as a player's walked over a one-block dig as if nothing were dug. So a test that two ways agree over edits compared walks that no edit had changed.
- A turned fall that took more sideways than it had left showed only after hundreds of walks, far past what the suite runs.

## Why it matters
Read success from what the feet touch, contact from the step's own sweep, and a limit from where the body is before and after. Have the test show that each edit changes the walk. And give a rule for movement one long random run by hand, then pin what it finds as a small case.
