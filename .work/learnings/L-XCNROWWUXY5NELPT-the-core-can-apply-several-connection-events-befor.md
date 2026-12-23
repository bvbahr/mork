---
date: 2026-12-23
read_if:
  - you read in the client's visit how a connection ended
  - you add a stage to the client's visit
refs:
  - client/src/visit.c#visit_step
---

# L-XCNROWWUXY5NELPT The core can apply several connection events before one step of the visit

## Observation
The core queues Connected and then Replaced, and both can be applied before the client's visit takes its next step. A visit that looked for a replacement only in the stages that expected one missed it while joining, waited out its time limit and offered a retry.

## Why it matters
How a connection ended is read in one place, whatever the stage and before the time limit. A stage that reads only the end it expects tells the player the wrong cause.
