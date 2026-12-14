---
created: 2026-12-12
---

# B-ZUUFFFWYEBN3BS3U Diagnose the two walk scenario failures under load

## Why
Under load the same-input walk reported a missed or too-early input and the two-client walk ended by SIGTERM. Neither establishes a movement defect or a shared cause.

## Notes
- task/flake-hunt: reproduce the_same_inputs_take_every_seat_to_the_same_place and the two-client walk (since folded as the watcher phase of a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall) in server/tests/scenarios/walk.rs at six threads. Capture input stamps against issued ticks and identify who terminated the second test. B-SBHINB5CTBPSP2HO concerns assertion coverage, not these failures.
