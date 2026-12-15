---
created: 2026-12-12
---

# B-7LO7ZD3YLI2XX7DA Give the shared night hunt one source for arrival, expiry and range-dependent placement

## Why
A content change can move the hunt's actual give-up without moving what the night test calls "after give-up", and the night and allocation scenarios obtain the same quantities in different ways.

## Notes
- Overarching review 43, finding 5 (test and comment wrong). `server/tests/night.rs` sets its own `LAST_SEEN_TOL_M` of 0.25, fixes give-up at `TICK_HZ * 2` and describes a spawn at `base_x - 2` where it spawns at `base_x - 4`. `server/src/mobs.rs` owns the arrival tolerance and the seconds-to-ticks conversion; `server/tests/allocation.rs` already uses the exported tolerance and reads the kind's give-up seconds, whose source is `content/packs/mork.test.ts`.
- Slice/zombie `PLAN.md` and `DESIGN.md` say placement distances come from the range table; night's initial positions use fixed offsets and only the candle/glowstick midpoint comes from the table. Reconcile that promise with the fixture.
- Do: read arrival, expiry and the range-dependent placement from the one source the allocation test uses, and correct the placement comment.
- Absorbed B-EF7R65X3PEWMLXYO, the allocation hunt's CI miss: `steady_ticks_allocate_nothing_on_the_sim_and_generation_threads` failed once on CI linux (run 48926598963, task/check-headroom, a shell-lint change): "gave up waiting for allocation hunt: hunter arrives at last_seen after 60.0s", from `server/tests/allocation.rs#assert_last_seen_arrival_and_stand`; the run before it on the same branch passed. A give-up that ends the chase before arrival would read as this, so the mismatched sources above are the first suspect; the hunt is the zombie tracer's, so check too whether the miss is a real pursuit fault rather than a slow host.
