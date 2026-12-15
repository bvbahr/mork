---
date: 2026-12-15
read_if:
  - changing when the prediction or a test counts a chunk as ready
  - adding a wait to a test to make it pass
refs:
  - core/src/replica/collision.rs#is_current
  - core/src/replica.rs#a_prediction_reads_a_chunk_only_where_it_is_what_the_server_told
---

# L-Z5GHWGA5LIR36TU4 A readiness check that refuses a chunk with any install in flight refuses one replaced by itself

## Observation
The prediction's readiness check refused a chunk while any whole-chunk install of it was in flight, so a chunk being replaced by the state it already held read as unready and the replay stalled. A readiness wait added to a scenario hid this; three instrumented runs showed nothing missing, behind or out of order.

## Why it matters
A readiness test asks what the pending job would change, not whether a job exists. A wait added to a test to make it pass hides the cause; find the cause first.
