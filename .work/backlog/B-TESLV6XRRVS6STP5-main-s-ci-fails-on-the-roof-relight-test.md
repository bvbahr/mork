---
created: 2026-12-07
priority: '1'
---

# B-TESLV6XRRVS6STP5 Main's CI fails on the roof relight test

## Why
TODO: the need or problem, and who has it.

## Notes
CI on main failed on 2026-12-05 (run 47456174038) and 2026-12-07 (run 47859785091), both in server/tests/world.rs roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again: "the client did not settle after the sky open again" (world.rs:643, settled_light). It passes locally, so it is likely a settle deadline that a slow shared runner misses. CI is now the suite on this host (owner, 2026-12-07), so main must be green: find why it does not settle on the runner and make the test wait on the event, not on wall time.
