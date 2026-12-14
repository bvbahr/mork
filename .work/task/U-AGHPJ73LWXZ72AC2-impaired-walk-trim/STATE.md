---
phase: finalize
parent: U-MTZREF7D7WPMUOWO
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - The impaired walk scenario's time is shown before and after on the build host (10 runs each), and the counted suite on the measuring host does not grow; the building phase still proves what it proved (contested place, breaks, pillar chain, both seats agree with the server).
  - '`client1` opens once with `predicted_builds`/`predicted_slots` instead of calling `end_world`/`begin_world` to re-stream its chunks over `rtt-100`.'
  - Redundant `fill(way.wall(), AIR)` is removed, and `level` covers only unedited columns (using `laying_desk` per B-4SWJ5N2RWJ2GKI2X).
  - The two seats' standing builds are paired per tick before settling rather than run sequentially.
  - '`.config/nextest.toml` gives the impaired walk scenario an explicit high start priority, and `.config/test-targets.txt` pins it if further slices accrete onto it.'
---

# task/impaired-walk-trim

## Purpose
Trim avoidable setup, re-streaming, sequential build, and scheduling overhead in `scenarios::walk::a_player_predicted_over_an_impaired_link_walks_to_the_wall_and_settles_where_the_server_says` (`two_players_build_over_impaired_link`) without weakening what it proves, and give it an explicit start priority in `.config/nextest.toml` (and pin it in `.config/test-targets.txt` if warranted).

## Scope
In:
- `server/tests/scenarios/walk.rs`: `a_player_predicted_over_an_impaired_link_walks_to_the_wall_and_settles_where_the_server_says`, `two_players_build_over_impaired_link`, and helpers used by it.
- `server/tests/support/mod.rs`: `level` / laying-level support (per B-4SWJ5N2RWJ2GKI2X) if needed for unedited columns on a laying desk.
- `.config/nextest.toml` (and `.config/test-targets.txt` if appropriate for pinned targets).
- Measurement before/after (10 runs each on the build host) and 20-run flake check.

Out:
- Weakening or removing any assertion of the building phase (contested place, breaks, pillar chain with bounded retries, both seats agreeing with the server, build counts).
- Measuring host runs or editing `.work/` records outside this unit's `STATE.md`.
- Changing unrelated scenarios or server/core production code.

## Context & constraints
- `two_players_build_over_impaired_link` grew `a_player_predicted_over_an_impaired_link_walks_to_the_wall_and_settles_where_the_server_says` from ~14.7 s to ~23.6 s.
- `server/tests/support/mod.rs#level` assumes unedited columns (it reads `block_at(&worldgen, seed, at)` and edits only voxels that differ from worldgen); calling it over already-edited columns violates its precondition and wastes desk ticks.
- `support::laying_desk` / `support::lay` doubles `desk_requests_per_tick` for scenarios that lay many voxels before/between phases (B-4SWJ5N2RWJ2GKI2X).
- Must follow `AGENTS.md` ("Adding a test", no wall-time assertions, `Work: U-AGHPJ73LWXZ72AC2` trailer, `STATE.md` updated in the same commit) and `PILLARS.md` (Agreements for `.config/nextest.toml` and `.config/test-targets.txt`).

### Origin
Promoted from backlog: B-2XOXDZT3ZTGKNA2B Trim the impaired walk scenario's two-player building phase (suite time)

### Why
Performance work (suite time). Adding `two_players_build_over_impaired_link` in `server/tests/scenarios/walk.rs` grew `scenarios::walk::a_player_predicted_over_an_impaired_link_walks_to_the_wall_and_settles_where_the_server_says` from ~14.7 s to ~23.6 s, pushing the measured suite to 119 s of 151 s. Most of that ~9 s growth is avoidable setup and scheduling overhead: `client1` re-streams its held volume through `end_world`/`begin_world` instead of opening once with `predicted_builds`/`predicted_slots`, `fill(way.wall(), AIR)` re-clears an already cleared wall, `support::level` runs over already-edited columns against its precondition and without `laying_desk` (B-4SWJ5N2RWJ2GKI2X), the two seats' standing builds run sequentially instead of paired per tick, and the test has neither an explicit high start priority in `.config/nextest.toml` nor an entry in `.config/test-targets.txt`.

### Done-when
- `client1` opens once with `predicted_builds`/`predicted_slots` instead of calling `end_world`/`begin_world` to re-stream its chunks over `rtt-100`.
- Redundant `fill(way.wall(), AIR)` is removed, and `level` covers only unedited columns (using `laying_desk` per B-4SWJ5N2RWJ2GKI2X).
- The two seats' standing builds are paired per tick before settling rather than run sequentially.
- `.config/nextest.toml` gives the impaired walk scenario an explicit high start priority, and `.config/test-targets.txt` pins it if further slices accrete onto it.

### Notes
- Overarching review 51, finding 2. Cites `server/tests/scenarios/walk.rs` and B-4SWJ5N2RWJ2GKI2X.


## Next
Ready for re-review and a counted suite measurement on the measuring host.

## Evidence
- **Before (10 runs on the build host):** mean **23.192 s**, range **23.054–23.300 s** (runs: 23.159, 23.190, 23.226, 23.157, 23.054, 23.300, 23.211, 23.294, 23.126, 23.200 s). Phase profile showed `two_players_build_over_impaired_link` took 8.751 s (`fill(way.wall(), AIR)` 0.076 s, `p1_rest` 0.785 s, `support::level` 1.215 s, `client2` join+stepping 1.618 s, `end_world`/`begin_world`/arena settle 0.783 s, `client2` approach+settle+`c1` settle 1.984 s, sequential standing builds 0.199 s, settles/contested/pillar 1.984 s).
- **Measured failure on 120d0b7e & root cause:** `walk.rs:805` failed on the measuring host (`airborne pillar place under oneself must be predicted Landed` at 19.3 s) and reproduced 9/16 under 16-way `taskset -c 0-1` load. Root cause: `impaired_pillar_jump` checked `position.y >= clear_y`, then called `play_build_step` which waited for a new clock tick; a 1-tick takeoff delay/loss rebase during that wait moved `cursor.state.y` back below `clear_y` (inside `feet_voxel`), causing `play_build` to judge `Denied(Occupied)` pre-step before `step()` lifted `position.y` back above `clear_y` (`-21.359 >= -21.45`), failing the post-step `< clear_y` check. Fixed by waiting for each fresh clock tick before inspecting height and calling `play_build` on that same tick (both base pillar place and chain place), and requiring `player.applied_seq >= first_seq` in `stop_and_settle` (Must 1).
- **After fix (10 sequential runs on the build host):** mean **19.448 s**, range **19.150–20.490 s** (runs: 19.43, 19.36, 19.49, 19.35, 19.22, 19.32, 19.42, 19.25, 20.49, 19.15 s) — **-3.744 s** mean reduction from before (0.00 s given back).
- **Stress (20 runs, 5 waves × 4 concurrent on the build host):** **20/20 passed**, mean **19.456 s**, range **19.220–20.390 s**.
- **Under load on the build host:**
  - `taskset -c 0-3`, 3 waves × 6 concurrent (matching nextest `test-threads = 6` on 4 cores): **18/18 passed**, mean **19.480 s**, range **19.100–20.570 s**.
  - `taskset -c 0-1`, 16 concurrent (extreme 2-core contention that failed 10/16 before the fix): **16/16 passed**.
- **Suite & checks on the build host:**
  - `mise x -- mise run check`: passed (12 s of 60 s budget; rustfmt, clippy, actionlint, wall-check, content/js/c/shell checks).
  - `mise x -- mise run analysis`: passed (11 s of 60 s budget; header, C analysis, shell analysis).
  - `mise x -- mise run test`: passed (1190 Rust tests, 242.2 test-seconds; `a_player_predicted_over_an_impaired_link_walks_to_the_wall_and_settles_where_the_server_says` 19.6 s vs 30.0 s target; suite 99 s of 151 s unmeasured).
  - `dev-proc check`: `ok (1 root)`.
- **Criteria:**
  1. Before/after 10-run measurements, stress, and under-load checks shown above; building phase keeps all assertions (contested place, breaks, pillar chain with bounded retries, both seats agreeing with server, build counts: seat 0 sent 7 / breaks 1 / landed 6, seat 1 sent 4 / breaks 1 / landed 3 / rollbacks 1). Counted suite on the measuring host is the lead's step before merge.
  2. `client1` opens once via `way.open_with(&server, &mut client, &IMPAIRED_BUILD_SPEC)` and calls `look_from` without `end_world`/`begin_world`.
  3. Removed redundant `fill(way.wall(), AIR)`; server uses `support::laying_desk`; added `support::lay_level` / `support::lay_level_columns` (per B-4SWJ5N2RWJ2GKI2X), `Way::lay_on_laying_desk` clears the full pillar headroom on unedited columns, and `two_players_build_over_impaired_link` restores the 7-voxel wall floor strip and levels only unedited columns outside `way`.
  4. Paired both seats' standing builds per tick (`play_build_pair`) for the break and both places before settling.
  5. Added `priority = 15` override in `.config/nextest.toml`, pinned a `30.0` s target in `.config/test-targets.txt`, and extended `suite_times` agreement test to check all `mork-server` targets and exact-test nextest overrides against `server/tests/servers.txt`.
- Fix b1f087e5 (pillar jump: check height and down.hit on the same fresh tick as play_build; settle on a takeoff rollback): measured run 115 s of 151 (others 2.8 % / 2.7 %); CI 49313565131 green; carbon verify: merge, no findings. Merged tree: check 4 s, analysis 11 s, suite 90 s.

## Harvest
- [x] perf: trimmed `two_players_build_over_impaired_link` by 3.74 s mean on the build host (23.19 s -> 19.45 s) via single-open `IMPAIRED_BUILD_SPEC`, removing redundant `fill(way.wall(), AIR)`, `laying_desk` + `lay_level_columns` over unedited columns, paired standing builds, `stop_and_settle` + predicted-position approach stop, removing redundant trailing pillar settle, placing pillar/chain on the checked tick without a second tick wait, and skipping `read_together` desk polls in `settle_impaired_chunks` until both clients are settled and hold/mesh all chunks. Left untouched: `client2` join+stepping (~1.6 s, inherent to joining a second peer over `rtt-100`) and earlier walk/fly/wall phases (~12.7 s, outside this phase's scope). Gap: counted suite run on the measuring host still owed at integrate; `a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall` still uses `support::level` without `laying_desk` (covered by B-4SWJ5N2RWJ2GKI2X).
- [x] backlog: B-4SWJ5N2RWJ2GKI2X is partially addressed (`support::lay_level` / `lay_level_columns` added and used in the impaired walk scenario); `a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall` and `world/predicted_walk.rs` can still switch from `support::level` to `support::lay_level`.

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 trimmed impaired walk building phase (23.19 s -> 19.48 s mean, 20/20 flake check, check & test green)
- 2026-12-14 rebased onto main, fixed pillar jump pre-step rebase race (walk.rs:805) and review findings (Must 1, Should 1, Nit 1–2); 19.45 s mean, 20/20 stress, 18/18 4-core load, 16/16 2-core load, check/analysis/test green
- 2026-12-14 phase execute → finalize
