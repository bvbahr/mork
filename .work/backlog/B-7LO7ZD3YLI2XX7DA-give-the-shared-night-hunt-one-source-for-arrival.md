---
created: 2026-12-12
---

# B-7LO7ZD3YLI2XX7DA Give the shared night hunt one source for arrival, expiry and range-dependent placement

## Why
A content change can move the hunt's actual give-up without moving what the night test calls "after give-up", and the night and allocation scenarios obtain the same quantities in different ways.

## Notes
- Overarching review 43, finding 5 (test and comment wrong). `server/tests/night.rs` sets its own `LAST_SEEN_TOL_M` of 0.25, fixes give-up at `TICK_HZ * 2` and describes a spawn at `base_x - 2` where it spawns at `base_x - 4`. `server/src/mobs.rs` owns the arrival tolerance and the seconds-to-ticks conversion; `server/tests/allocation.rs` already uses the exported tolerance and reads the kind's give-up seconds, whose source is `content/packs/mork.test.libsonnet`.
- Slice/zombie `PLAN.md` and `DESIGN.md` say placement distances come from the range table; night's initial positions use fixed offsets and only the candle/glowstick midpoint comes from the table. Reconcile that promise with the fixture.
- Do: read arrival, expiry and the range-dependent placement from the one source the allocation test uses, and correct the placement comment.
- Possibly related: B-EF7R65X3PEWMLXYO, the allocation hunt's CI miss.
