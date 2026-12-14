---
created: 2026-12-14
---

# B-2XOXDZT3ZTGKNA2B Trim the impaired walk scenario's two-player building phase (suite time)

## Why
Performance work (suite time). Adding `two_players_build_over_impaired_link` in `server/tests/scenarios/walk.rs` grew `scenarios::walk::a_player_predicted_over_an_impaired_link_walks_to_the_wall_and_settles_where_the_server_says` from ~14.7 s to ~23.6 s, pushing the measured suite to 119 s of 151 s. Most of that ~9 s growth is avoidable setup and scheduling overhead: `client1` re-streams its held volume through `end_world`/`begin_world` instead of opening once with `predicted_builds`/`predicted_slots`, `fill(way.wall(), AIR)` re-clears an already cleared wall, `support::level` runs over already-edited columns against its precondition and without `laying_desk` (B-4SWJ5N2RWJ2GKI2X), the two seats' standing builds run sequentially instead of paired per tick, and the test has neither an explicit high start priority in `.config/nextest.toml` nor an entry in `.config/test-targets.txt`.

## Done-when
- `client1` opens once with `predicted_builds`/`predicted_slots` instead of calling `end_world`/`begin_world` to re-stream its chunks over `rtt-100`.
- Redundant `fill(way.wall(), AIR)` is removed, and `level` covers only unedited columns (using `laying_desk` per B-4SWJ5N2RWJ2GKI2X).
- The two seats' standing builds are paired per tick before settling rather than run sequentially.
- `.config/nextest.toml` gives the impaired walk scenario an explicit high start priority, and `.config/test-targets.txt` pins it if further slices accrete onto it.

## Notes
- Overarching review 51, finding 2. Cites `server/tests/scenarios/walk.rs` and B-4SWJ5N2RWJ2GKI2X.
