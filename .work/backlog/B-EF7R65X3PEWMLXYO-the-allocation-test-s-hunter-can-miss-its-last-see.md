---
created: 2026-12-12
---

# B-EF7R65X3PEWMLXYO The allocation test's hunter can miss its last-seen arrival

## Why
`steady_ticks_allocate_nothing_on_the_sim_and_generation_threads` failed once on CI linux, which fails a branch whose
change cannot reach it. The hunt it runs is the zombie tracer's, so the miss may be a real pursuit fault rather than a
slow host.

## Notes
- CI run 48926598963 (task/check-headroom, a shell-lint change): "gave up waiting for allocation hunt: hunter arrives
  at last_seen after 60.0s", from `server/tests/allocation.rs#assert_last_seen_arrival_and_stand`. The run before it on
  the same branch passed.
- Review 43, finding 5: this test and the night test take the arrival tolerance and give-up time from different
  sources. Start there: a give-up that ends the chase before arrival would read as this. That finding's item is
  B-7LO7ZD3YLI2XX7DA.
