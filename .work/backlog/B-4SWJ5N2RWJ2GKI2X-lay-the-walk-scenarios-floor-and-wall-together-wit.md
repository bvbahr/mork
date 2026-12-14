---
created: 2026-12-12
---

# B-4SWJ5N2RWJ2GKI2X Lay the walk scenarios' floor and wall together with a laying level in support

## Why
The scenarios' walk tests lay floor and wall with `support::level`, which fills at the single desk, one request per tick. A `level` that lays together, as `support::lay` does, would cut about 1 s a test.

## Notes
From task/suite-headroom's harvest (U-IXPNAXXWYP56L62F).
- support::lay_level and lay_level_columns now exist (task/impaired-walk-trim, U-AGHPJ73LWXZ72AC2) and the impaired walk uses them; the remaining callers of support::level are a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall and world/predicted_walk.rs.
