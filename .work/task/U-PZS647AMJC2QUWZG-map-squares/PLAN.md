# Plan: task/map-squares (bends, wider spacing, tighter bound, plants & floors)

Steps 1–6 of the first plan are built, measured and reviewed on `task/map-squares`. `DESIGN.md` holds the updated rules from the owner's 2026-12-24 map walk. Each step below is one brief and one review, leaves the branch whole, and keeps total added suite time within **3 s**.

## Steps

0. **Merge `main` into `task/map-squares`** (do this first).
   - The branch is 118 commits behind `main`, with only four small overlapping files (`core/src/content/{shared,worldgen,worldgen/validate}.rs` and `core/src/world/worldgen.rs`) and zero overlap in `core/src/world/map/`. Bringing the branch up to `main` first avoids re-resolving conflicts across Steps 1–4 and lets Steps 1–4 build and test against current `main`'s content/harness infrastructure.
   - Tests: `0 s` added (existing suite + CI green).

1. **Tightened bounds and bit-exact speedups** (no world change yet).
   - Lower `MAX_NEAR_LINKS` (`25 → 12`), `TRIED` (`1000 → 600`), `MAX_BORES` (`4 → 2`); tighten `bore_origins` (`+2`, `NEAR = 80`), `bore_places` (`+1`, `PLACES = 20`, `SETTLED = 45`), reserves (`+0`, `≤ 6`), and add stage-mid culling (`≤ 21` links/stage).
   - Add bit-exact fast paths: `Cache2x2` (`[i64; 2]` cell keys, 9 layers × 4 slots, cleared at each `Builder::build`), `FastNearLink` (precomputed `denom`), `cover_ground` (box/`d²` + reuse `near`), `LinkRoad::aabb` (`[i16; 4]`), and zero-weight node skipping in `lone::ground_at`.
   - Tighten `CAPS` and `size_of::<List>() <= 10_240` (`Builder` stays `≤ 61_494`), update `a_square_s_work_stays_under_its_caps` (note stage-mid culling can make `links_looked < link_tests`, so replace the old `done[9] > done[10]` assertion with a direct check that stage-mid culling visits the same near links as brute force).
   - Tests, about `1.5 s` (replaces the existing `1 s` link-bound test): exact 1D-separable branch-and-bound proving `MAX_NEAR_LINKS = 12`, `Σ stages ≤ 673`, `Σ tests ≤ 5 396`, `Σ way_lanes ≤ 19 149`; continuous branch-and-bound proving `≤ 21` links/stage; bit-exact equality of `Cache2x2`, `cover_ground`, `FastNearLink`, `LinkRoad::aabb`, and stage-mid culling against the unoptimized formulas; updated `most_asked` (`[621, 388, 45, 22, 43]`).

2. **Gentle bends and wider-spacing content.**
   - Switch `Line::between` to `STAGE = 64` round-down (`STATIONS = 59`, `HELD = 465`), `SUB = 16`, `LinkRoad::side: [i16; 59]`, and implement Way 3 (`shift + frac` C-arch, `pad = 2`, corridor/slope/bend amplitude caps, DP `max_slope` and `max_bend` hard guards, linear-capped `bend` cost).
   - Add `bend_reach` (`0..=192`), `bend_length` (`640..=3764`), and `bend` (`0..=MAX_WAY_COST`) to `WayContent` / `WayCosts`, identity hashing, and `validate.rs`.
   - Update `costliest::plain()` / `COUNTRIES` / `Content::PLAIN` to the wider spacing (`least = 900, more = 1200, stretch = 16`, `+1/3` place odds, `bend_reach = 160, bend_length = 1700, bend = 12`) and refresh pinned hashes (`the_map_is_pinned_across_builds`) and tunnel test squares (`SET` in `tests/tunnels.rs`) if shifted by the wider spacing.
   - Tests, about `0.5 s`: refused validation cases for `bend_reach`/`bend_length`/`bend`; `bend_reach = 0` matches straight roads; endpoint symmetry from both ends; radius `≥ 116 m`, slope `≤ 27.7°`, and octagon containment on bent roads; DP feasibility sweep (sample in suite, full 61 740 cases by hand or fast loop); updated `the_nearest_point_holds_in_the_cover_s_strip` and `a_building_stands_over_a_tunnel_only_as_far_in_as_it_would_stand_off_the_road` for `[i16; 59]` sub-voxel `side`.

3. **Plants margin, whole-metre floors, and `List` read-only accessors.**
   - Grow `PLOT_MARGIN` (`4 → 12`), enforce even `lone.sides` (`2..=96` even) in `validate.rs`, draw even `at` inclusively (`places = (PLOT - 2*PLOT_MARGIN - side)/2 + 1`), round `floor` to whole metres (`(g + Q).div_euclid(2*Q) * 2`), and raise `UNDER_FLOOR` (`3 → 4`, `2.0 m`).
   - Replace `ListPlace::crossroads: bool` with `kind: Option<u8>` (still `16 B`) and expose public read-only accessors on `List`, `ListPlace`, `LinkRoad`, and `LoneBuilding` for walkable-door checks in building placement.
   - Refresh pinned hashes (`the_map_is_pinned_across_builds`).
   - Tests, about `0.3 s`: odd `lone.sides` refused at load; every lone building has even `at`, even `floor`, `|ground(door) − floor| ≤ 0.50 m`, corners/middle in `[-2.0, +1.0] m`, and lies `≥ 12` voxels (`> 11`) from its plot and square edge (cross-edge plant clearance); even-corner `ground_at` reads `≤ 14` nodes/spot (`≤ 14 592` lone lands) and matches 3-node facet interpolation bit-for-bit; `List` accessors expose `ListPlace::kind` and road/bore geometry cleanly.

4. **Reference-machine microbenchmarks, worst-square assembly, and pace run** (`DESIGN.md`, "Measuring").
   - Re-run the costliest-square search by hand under the new rules to refresh `costliest::CASES` (32 slowest on `rob1`).
   - Add the 11-part isolated microbenchmark harness (`--ignored`) and run both the microbenchmark assembly (`T_worst`) and the `P = 2, K = 6` pace bench on `rob1` (performance governor, quiet lock, release).
   - Verify all three disproof conditions: `T_worst ≤ 66.67 ms`, each of the 32 `CASES` within `1.10 × Σ(count_k · t_k)`, and zero late squares or overruns. If `T_worst > 66.67 ms` on `rob1`, evaluate and report the `W = 2` square-worker reserve before merging.
   - Tests, about `0.2 s` in suite (first 3 refreshed `CASES` held against `CAPS` and `Case::rows`; full 32-case + 11-primitive bench run by hand on `rob1`).

**What the slice still owes:** one dedicated worker for squares (`W = 1`, or `W = 2` if Step 4 triggers the reserve) beside at least one for chunks, and giving joiners the six chunks a tick.

## Verification
- *Bound*: Step 1's proof tests (`12` links, `673` stages, `19 149` lanes, `21` links/stage) and `under_caps` (`108 100` lands, `10 240 B` list, `61 494 B` scratch, 0 allocations).
- *Bends*: Step 2's radius/slope/octagon/symmetry/DP tests, plus visual sign-off by the owner on the rendered bend pictures.
- *Content*: one refused load test per new rule (`bend_reach`, `bend_length`, `bend`, odd `lone.sides`) alongside all existing ones.
- *Plants & floors*: Step 3's `tests/lone.rs` checks (`≥ 12 v` edge margin, even `at`/`floor`, `[-2.0, +1.0] m`, `≤ 0.50 m` door, `≤ 14` nodes/spot).
- *Time*: Step 4's isolated microbenchmark assembly and pace run on `rob1` against the three disproof conditions written in `DESIGN.md`.
- *Same everywhere*: pinned hashes near start, at world's end, and in hills, checked in debug and release on Linux and Windows by CI.
