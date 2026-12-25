# Design: Bringing a Standing Horde to Rest (and Keeping It Apart at Walls)

## Problem and Root Cause
Thirty-two spaced hunters (`zombie_1` / `SPACED_STEERER`: `walk_speed = 3.0 m/s`, `a = 30.0 m/s²`, `reach = 1.5 m`,
`separation_m = 0.5 m`, `W = 4.0`, `distance_m = 0.75 m`, 30 Hz) around a standing player fail to settle on
`d751a2eac` / `33d7e50b3`: every hunter exceeds `0.03 m/s` on 100% of ticks across 40 ring rotations (mean `0.513 m/s`,
3/40 starts with a pair `< 0.50 m` on >10% of ticks, worst `0.409`), keeping clients in the walk clip. Two causes drive
open-ground restlessness:
1. **Multi-neighbour spring gain** (`server/src/spacing.rs`): unweighted share `1 - d/0.75` times `W = 4.0` gives
   one-tick gain `g = W·v·dt / d_push = 0.533` per neighbour (`2g = 1.07` per pair, 4–6 neighbours), so explicit Euler
   overshoots every tick. Braking alone fails 40/40 starts (`restless = 1.000`, `0.519 m/s`).
2. **Hard wish step at `reach`** (`server/src/mobs.rs`): wish jumps `0 <-> FULL_INPUT` at `1.50 m` and `joined` clamps
   `ahead >= 0` for `wish.forward > 0`, so any hunter pushed past `1.50 m` lunges inward at `3.0 m/s`. Damping alone
   fails 40/40 starts (`restless = 1.000`, `0.153 m/s`). Outer-ring oscillation is a symptom of (1)+(2).

Commit `03509b8f2` fixed open-ground rest (`0/40` starts), but broke 256-hunter pursuit on broken ground: pairs stayed
within `0.25 m` in spells `>= 3 s` for `171, 90, 62` pair-seconds (site 3: `171, 87, 59`; site 1: `0, 3, 3`) versus
`6, 0, 0, 0, 0` on `d751a2eac`, with site 3 mean share `< 0.25 m` rising from `4.4–10.6%` to `12–23%`. Unfolded traces
of site 3's dead-end pockets prove **two independent wall-trap causes** (either alone holds hunters together):
3. **Wall-zeroed velocity freezes `(I + g J)⁻¹` (confirms ablation-7 guess)**: `movement::step` zeros blocked velocity
   components every tick, resetting `u_prev = 0` against a wall. `(I + g J)⁻¹` then shrinks push along the wall by
   `(1 + g k)⁻¹` (`2.6×–3.1×` in site 3; `3×–6×` in dense site 1 scrums where `raw` clamped to `MOST_PUSH = 1.0` while
   `J` stayed unscaled), leaving the perpendicular wish into the wall untouched.
4. **Radial clamping replaces facing-frame axis clamping (flat-wall trap)**: along a flat south wall, all wall hunters
   share `z`, so `p_z = 0` and `w + W·p` has `z = w_z > 0` even at `g = 0`. Radial scaling divides `aside` by
   `|w + W·p| ≈ 5`, preserving the into-wall sign; `d751a2eac` capped unusable excess `ahead` at `1.0` first, leaving
   `aside` whole so the move turns away (`u_z < 0`) for every oblique wall angle `0° < θ < 45°`.

### Unfolded Hunter Traces (`03509b8f2`)
- **Pocket 1 (`after1`, `H244`, tick 4987)**: at `(166.702, 18.0, 644.298)`, `prey = (161.99, 29.1, 647.75)`,
  `w = (-0.807, +0.591)` (`36°` south of west), `raw = (-1, 0)`, `J = [3, 0, 0]`, `v_prev = (0, 0)`. Commanded world
  dir: `03509b8f2` `(-0.953, +0.304)` (pinned south); `g = 0` radial `(-0.993, +0.122)` (pinned south); damped
  axis-clamp at `v_prev = 0` `(-0.997, +0.080)` (pinned south); `d751a2eac` `(-0.988, -0.153)` (clears north).
- **Pocket 2 (`after2`, `H250`, tick 4679)**: `w = (-0.985, +0.174)` (`10°`), `raw = (-1, 0)`, `J = [2, 0, 0]`. Even
  `g = 0` radial gives `(-0.999, +0.035)` (pinned south) vs `d751a2eac` `(-0.908, -0.420)` (clears north). Pocket 3
  (`after2`, `H233`, tick 4948, west wall, `32°`) mirrors this: `03509b8f2` `(-0.327, +0.945)`, damped axis
  `(-0.204, +0.979)`, `g = 0` radial `(-0.110, +0.994)` vs `d751a2eac` `(+0.220, +0.976)` (clears east).

## The Rule
One rule covers standing, walking, and wall-blocked hunters, with zero heap allocation after `SpacingTable::of`
(`+12 B/actor` declared in `Crowd::bytes`), zero extra candidate reads, no tuned constants, and fixed order/rounding
(`D-PSG42SGCEEZ762OS`, `D-276Z5EFVMZJ73CIW`):
1. **Implicit directional step on carried commanded move** (`server/src/spacing.rs`): accumulate radial stiffness
   `J = Σ dir·dirᵀ` alongside push `p` (`apart < distance_m`). When `|p| > MOST_PUSH = 1.0`, scale both `p` and `J` by
   `MOST_PUSH / |p|` (matching the clamped push's Jacobian so dense scrums do not overdamp a capped push; open-ground
   standing crowds stay `<= 1.0` and are untouched). Start each spaced tick from the actor's last commanded move
   `u_prev` (`LastMove { step: u32, velocity: [f32; 2] }`, falling back to `state.velocity / walk_speed` when not spaced
   on `step - 1`), solving `(I + g J)(u - u_prev) = w + W·p - u_prev` with `g = W·walk_speed·dt / distance_m` (`det >= 1`).
   Keep `u_ahead >= 0` only at `wish.forward == FULL_INPUT`. In the facing frame, clamp `ahead` to `[floor, 1.0]` and
   `aside` to `[-1.0, 1.0]` **before** radial unit scaling (`speed > 1.0`), `i8`-round, and store that unit-bounded
   commanded velocity in `last[id]`.
2. **Centred kinematic braking ramp** (`server/src/mobs.rs`, as built at `e3992e42e`): linear ramp of width
   `brake_dist = min(max(v²/(2a), v·dt), 2·reach)` centred on `reach`, so a hunter past its reach always has at least
   half its input. Walking straight, the ramp is also capped by the horizontal distance, `(dist - inner).min(horiz)`; a
   routed hunter's `forward` is capped by the distance's share alone (`braking_forward`, `steer_seen`), since a route
   leads away from under its player.

### Changes by Function (`rule.patch` against `03509b8f2`)
- `server/src/spacing.rs`: add `LastMove`, `Crowd::{last, step, carried, remember}`, declare `LastMove` in
  `Crowd::bytes`, increment `step` (with wrap reset) in `Crowd::clear`; scale `stiffness` by `MOST_PUSH / length` on
  saturation in `Crowd::push`; pass `carried` and record `remember` in `SpacingTable::separated`; clamp `ahead` and
  `aside` to `[-1, 1]` before unit scaling in `joined`.
- `server/src/spacing/tests.rs` & `server/src/sim/pack.rs`: add 3 unit tests and the wall-pocket course below.

## Why It Comes to Rest and Escapes Walls
About open-ground equilibrium (`w = 0`, `|p| <= 1`, graph Laplacian `L = D - A ⪰ 0`, `D = diag(J_i)`), `u_prev` matches
actual velocity `v^t`, giving `(I + g D)(x^{t+1} - x^t) = g D(x^t - x^{t-1}) - g L x^t`. For any eigenmode `x^t = z^t φ`
with `n = ‖φ‖² > 0`, `d = φ* D φ >= 0`, `ℓ = φ* L φ >= 0`, the 2D graph bound `0 <= ℓ <= 2d` yields `|a_0| = gd < n + gd`,
`P(1) = gℓ > 0`, and `P(-1) = 2n + g(4d - ℓ) >= 2n + 2gd > 0`. By Jury's criterion, every non-translational mode has
`|z| < 1` for all graphs and `g > 0` (worst pair `|z| = 0.59`). Moving together (`u_prev = w + W p`) feels zero drag;
motion across a neighbour line (`tᵀ J t = 0`) is undamped. Against a wall where collision zeros `state.velocity`,
`LastMove` keeps `u_prev` evolving toward the wall push instead of resetting to `0`, and axis-then-unit clamping keeps
`u_aside` whole when `u_ahead > 1`, clearing oblique walls (`0° < θ < 45°`) while keeping exact radial direction when
`|ahead|, |aside| <= 1` (`a_pack_along_a_wall`).

## Behaviour and Figures
- **Door & wall courses (`D-RKBGQLEFAYO4LGIZ`)**: `bound` bypasses `joined` when pushed (and records in `last`); all 11
  existing pack courses pass unchanged. Elevated (`1.5, 2.0 m`: `0/300` over `0.03 m/s`), `a = 10, 200`, `tick_hz = 20, 60`,
  and `a_crowd_that_follows_routes_comes_to_rest` settle to `rest = 0.000`, `pair = 0.000`; `pocket-8-sw` clears in `2.00 s` (`0.00` stuck pair-s).
- **Pocket course** (`server/src/sim/pack.rs`, bound locked before tuning: `0.00` pair-s `>= 3 s` within `0.25 m`, `spared = 0`):
  `03509b8f2` RED (`pocket1-4-sw` `450` ticks / `29.43` pair-s, `pocket2-3-wsw` `450` ticks / `29.73` pair-s);
  `d751a2eac` GREEN (`21` ticks / `0.00`, `4` ticks / `0.00`); **Mended** GREEN (`21` ticks / `0.00`, `5` ticks / `0.00`).
- **40 starts** (`0.000..0.975`, paired walk vs `33d7e50b3` / `d751a2eac` baseline):
  - Baseline: Stand `40/40` rest (`1.000`, `0.513 m/s`), `3/40` pair (`0.409`); Walk `share = 0.09635`, `over = 0.575`.
  - `03509b8f2`: Stand `0/40` rest (`max 0.0067`), `0/40` pair (`0.0000`), `0.00017 m/s`; Walk `d_share = -0.00033±0.00554 (t=-0.06)`, `d_over = -0.125±0.172 (t=-0.72)`.
  - **Mended**: Stand **`0/40` rest (`max 0.0067`), `0/40` pair (`0.0000`), `0.00027 m/s`, `late = 0`**; Walk **`d_share = +0.00174±0.00651 (t=+0.27)`, `d_over = -0.125±0.135 (t=-0.93)`, `pile <= 2`, `late = 0`**; 562/562 lib tests pass.
- **Pursuit of 256 on broken ground** (5 runs `Before` at `d751a2eac`, 3 runs `After` at `03509b8f2`, 5 runs `Mended`):

| Metric | Before (5 runs) | After (3 runs) | Mended (5 runs) | Mended mean vs Before range (diff ± SE) |
|---|---|---|---|---|
| Pair-s (`>=3 s`, `<=0.25 m`) | 6, 0, 0, 0, 0 | 171, 90, 62 | 0, 0, 0, 0, 0 | 0.0 in [0, 6] (-1.2 ± 1.2) |
| Same, by site | s1: 6; s3: 0×5 | s3: 171, 87, 59; s1: 0, 3, 3 | none | 0 across all sites |
| Site 0 share `<0.25 m` | 11, 6, 7, 6, 7% | 4, 10, 6% | 9, 10, 8, 6, 8% | 8.25% in [5.75, 11.06]% (+0.84 ± 1.19 pp) |
| Site 1 share `<0.25 m` | 32, 35, 32, 31, 34% | 36, 37, 35% | 27, 29, 32, 30, 23% | 28.22% < [30.84, 35.14]% (-4.53 ± 1.59 pp) |
| Site 2 share `<0.25 m` | 13, 12, 11, 10, 12% | 11, 10, 10% | 10, 14, 12, 12, 13% | 12.13% in [9.61, 12.91]% (+0.72 ± 0.86 pp) |
| Site 3 share `<0.25 m` | 11, 8, 7, 7, 4% | 23, 18, 12% | 11, 10, 9, 10, 9% | 9.71% in [4.44, 10.61]% (+2.26 ± 1.07 pp) |
| Largest pile (`<=10`) | 6, 10, 7, 7, 8 | 8, 9, 7 | 6, 8, 7, 7, 6 | max 8 (mean 6.8 vs 7.6) |

## What Was Tried and Dropped
- **Open-ground alternatives & ablations**: push filter `exp2k` (2/40 stand fail), pair-common `exp4b` / Gauss-Seidel
  `exp5a` (walk `t = +2.58..+3.44`), off-centre braking bands (`exp6e` compresses core; `exp6f` stops 1.5 mm short),
  `wish.forward > 0` clamp (limit cycle at `0.350`). Single-term ablations confirm every retained piece: drop `(I+gJ)⁻¹`
  (`40/40` fail), drop `u_prev` (walk `t = +6.28`), scalar `k·I` (walk `t = +2.45`), drop `steer_braking` (`40/40` fail),
  drop `v²/(2a)` (start 28 fail), drop `via.forward.min` (`32_navigators` fail).
- **Axis-then-unit clamp alone** (`state.velocity` kept): fails `a_pack_along_a_wall` (`spared_past = 0`); leaves `H244`
  `(-0.997, +0.080)` and `H233` `(-0.204, +0.979)` pinned at `v_post = 0`.
- **Carried move alone** (radial clamp kept): fails `pocket2-3-wsw` (`450` ticks, `29.73` pair-s; flat-wall trap).
- **Carried clamped move without stiffness scaling (Cand A)**: `0/40` stand, walk `t = +0.27`, `candA1` 3 pair-s (site 1),
  site 1 `32.1%`, pile 8; dropped once scaling `J` by `MOST_PUSH / length` cut site 1 by `4.5 pp` and stuck spells to `0/5`.
- **Uncapped carried solver state**: unquantised (`Cand D/E`) fails `a_crowd_of_thirty_two` (`rest = 0.277 / 0.343`);
  quantised floored (`Cand F`, `0/40` stand `max 0.0000`, walk `t = -0.45`) suffers integrator windup when `|w + W p| <= 5`
  reverses in scrums, worsening every site on `candF1` (`12.4, 31.4, 14.4, 10.8%`, `3` pair-s).

## What Tests Must Pin
- `server/src/sim/pack.rs`: all 11 existing courses unchanged plus `hunters_in_a_wall_pocket_do_not_stay_inside_one_another`
  (`pocket1-4-sw`, `pocket2-3-wsw`, bound `0.00` pair-s, `spared = 0`).
- `server/src/spacing/tests.rs`: existing implicit tests plus `a_saturated_push_scales_its_stiffness_by_the_same_factor`,
  `excess_forward_push_along_a_wall_does_not_crush_the_sideways_step`, and
  `a_blocked_hunter_carries_its_commanded_move_across_ticks_and_resets_when_skipped`; `Crowd::bytes` via `sim::spaced`.
- `server/src/mobs.rs`: the braking and routing tests as they stand at `e3992e42e`.

## Known Limits
- **High walk speed (`5.0 m/s`) / weight `8.0`**: one `i8` LSB (`0.0394 m/s`) exceeds `0.030 m/s` (outer-edge single-LSB
  toggling `rest = 0.60` / `0.12`, mean `<= 0.013 m/s`). At shipped `3.0 m/s`, one LSB is `0.0236 m/s`.
- **Head-on wall pockets (`θ >= 45°`)**: neither `d751a2eac` nor this rule backs out of a flat wall when `sin θ >= cos θ`;
  clearing those requires routing, not local spacing.
- **Site 3 brief jostling (`9.71%` vs `7.45%`, `+2.26 ± 1.07 pp`)**: capping `LastMove` at `1.0` softens wall-peel speed
  slightly vs `d751a2eac`'s unsmoothed `4.0` (longest site-3 spell `1.47–2.97 s` vs `0.93–2.20 s`, zero `>= 3 s`);
  uncapping `LastMove` (`Cand F`) regresses every site via open-ground windup.
- **Reference-machine tick p99**: `03509b8f2` measured `4,479 µs` of `8,000 µs`; re-verify after merge (`+12 B/actor`,
  same candidate read count, zero post-start allocation).
