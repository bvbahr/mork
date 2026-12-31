---
created: 2026-12-31
---

# B-LNIEN6TKHYGUDJBV The ignored clean walk expects a welcome from before lying down

## Why
Review 103 (988bf776..55e584db), finding 3 and part of finding 2. `fly_under_a_ceiling_and_land` (`server/tests/scenarios/walk.rs`) expects a welcome in which movement alone enters only the climb. Since lying down came, the three stance modes are told so too, so the ignored clean walk stops at the welcome and proves none of what it is kept for (B-GMWKGKJRQX5U3OZM). And the client's test of an incarnation come round (`capi/src/remotes/tests.rs`) counts 32 of them by hand, where the wire tells 16 apart: it checks the second time round, not the first.

## Done-when
- The clean walk expects every mode that movement enters, and passes when run by its name
- The client's test takes the wrap from `INCARNATIONS`, as the server's does, and neither test's name or comment has a number of its own
- `core/src/movement/prone.rs` says that a change may last 128 ticks with 127 the most left after its first, and `server/src/devtools.rs` that movement enters the stances as well as the climb

## Notes
- Tests and comments alone: it goes with the next code merge, whose gate covers it.
