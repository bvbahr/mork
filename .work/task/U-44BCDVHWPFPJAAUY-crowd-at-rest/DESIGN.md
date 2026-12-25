# Design: Bringing a Standing Horde to Rest

## Problem and Root Cause
Thirty-two spaced hunters (`zombie_1` / `SPACED_STEERER`: `walk_speed = 3.0 m/s`, `ground_acceleration = 30.0 m/s²`,
`reach = 1.5 m`, `separation_m = 0.5 m`, `separation_weight = 4.0`, `distance_m = 0.75 m`, 30 Hz) around a standing
player fail to settle (`server/src/sim/pack.rs`, `a_crowd_of_thirty_two_round_a_standing_player_...`): at `33d7e50b3`,
every hunter exceeds `0.03 m/s` on 100% of ticks across all 40 ring rotations (mean `0.513 m/s`, 3/40 starts with a
pair `< 0.50 m` on >10% of ticks, worst `0.409`), so clients play the full walk clip (`0.3 m/s`) and extrapolate errors.

Four factors were proposed; testing separates the two real causes from symptoms:
1. **Multi-neighbour spring gain** (`server/src/spacing.rs::joined`, `33d7e50b3`): each neighbour adds unweighted share
   `1 - d/0.75`, summed and multiplied by `W = 4.0`, giving one-tick gain `g = W·v·dt / d_push = 0.533` per neighbour.
   Both members of a pair respond (`2g = 1.07`) and each crowd member has 4–6 neighbours, so explicit Euler overshoots
   every tick. Braking alone without damping still fails 40/40 starts (`restless = 1.000`, mean `0.519 m/s`).
2. **Hard wish step at `reach`** (`server/src/mobs.rs::steer_towards`): wish jumps `0 <-> FULL_INPUT` at `1.50 m`, and
   `joined` clamps `ahead >= 0` whenever `wish.forward > 0`. Any hunter pushed past `1.50 m` lunges inward at `3.0 m/s`.
   Damping alone without braking still fails 40/40 starts (`restless = 1.000`, mean `0.153 m/s`).
3. **Outer ring (`1.8–2.0 m`)**: symptom, not an independent cause. Once (1) and (2) are fixed, outer hunters settle at
   `0.000 m/s` (the inner core stops feeding them oscillating pushes).
4. **Door/wall courses break if arrived hunters stop yielding**: dead-band rules (`B`, `A+B`) drop pushes near `0.5 m`,
   so arrived hunters block rear ranks from reaching `reach`. For routed `NAVIGATOR`s, `sim.rs` also switches from
   `straight` to `routed` (`FULL_INPUT`) at `dist > reach`, recreating a step jump unless `routed` is speed-capped.

## The Rule
One unified rule covers standing and walking hunters, with zero new heap state (`Crowd::bytes` unchanged), zero extra
candidate reads, no tuned constants, and fixed deterministic order/rounding (`D-PSG42SGCEEZ762OS`, `D-276Z5EFVMZJ73CIW`):
1. **Implicit directional velocity step** (`server/src/spacing.rs`): accumulate the local 2×2 symmetric radial stiffness
   tensor `J = Σ dir·dirᵀ` alongside the existing summed push `p` over active neighbours (`apart < distance_m`). With
   dimensionless one-tick spring gain `g = W·walk_speed·dt / distance_m`, current normalised velocity `u_prev = v / walk_speed`,
   and today's target `u_raw = w + W·p`, solve `(I + g J)(u - u_prev) = u_raw - u_prev`, i.e.:
   `u = u_prev + (I + g J)⁻¹ (w + W·p - u_prev)` (`det = (1+g·J_xx)(1+g·J_zz) - (g·J_xz)² >= 1` always).
   Keep the non-reversal floor `u_ahead.max(0.0)` only at full chase speed (`wish.forward == FULL_INPUT`), then radially
   clamp `(ahead, aside)` to unit length when `ahead.hypot(aside) > 1.0` before `i8` rounding.
2. **Centred kinematic braking ramp** (`server/src/mobs.rs`, `server/src/sim.rs`): replace the step at `reach` with a
   linear ramp of width `brake_dist = max(v²/(2a), v·dt)` centred on `reach` (`[reach - brake_dist/2, reach + brake_dist/2]`,
   capped by horizontal distance `(dist - inner).min(horiz)` so elevated targets do not induce horizontal hopping).
   When a routed navigator is outside `reach`, cap `via.forward` by `straight.forward`.

### Changes by Function (`rule.patch` against `33d7e50b3`)
- `server/src/mobs.rs`: add `brake_distance(habitus, dt)` and `steer_braking(from, to, habitus, dt, current_yaw) -> MoveInput`.
- `server/src/sim.rs`: in `step_full_mob`, call `steer_braking` for a seen target and `.map(|via| MoveInput { forward: via.forward.min(straight.forward), ..via })` on `routed`; in `pursuing`, pass `habitus, self.step_seconds, &state.position, state.velocity` to `spacing.separated`. `SpacingTable::join` is unchanged.
- `server/src/spacing.rs`: add `Push { raw, stiffness }`, split `away_from` into `away_from_unit -> Option<(dir, share)>`,
  add `Crowd::push_with_stiffness`, `joined_damped`, `moved_damped`; update `SpacingTable::separated` to compute `gain`
  and call `moved_damped`. Keep `#[cfg(test)]` `Crowd::push`, `joined`, `moved` wrappers intact.

## Why It Comes to Rest
Linearise the crowd about equilibrium (`w = 0`, active-edge graph Laplacian `L = D - A ⪰ 0`, block diagonal `D = diag(J_i)`).
With `v^t = (x^t - x^{t-1})/dt` and `p = -(1/d_push) L x^t`, the update `(I + g D) v^{t+1} = g D v^t - (g/dt) L x^t` gives:
`(I + g D)(x^{t+1} - x^t) = g D (x^t - x^{t-1}) - g L x^t`.
For any eigenmode `x^t = z^t φ`, take the Rayleigh quotient `n = ‖φ‖² > 0`, `d = φ* D φ >= 0`, `ℓ = φ* L φ >= 0`.
Because `I, D, L` are real symmetric PSD and `(φ_i - φ_j)² <= 2(φ_i² + φ_j²)`, the universal bound `0 <= ℓ <= 2d` holds
on every 2D graph regardless of degree heterogeneity. The mode satisfies `(n + gd)z² - (n + 2gd - gℓ)z + gd = 0`:
- `|a_0| = gd < n + gd = a_2` (strictly true since `n > 0`);
- `P(1) = gℓ > 0` for every non-rigid mode (`ℓ > 0`);
- `P(-1) = 2n + g(4d - ℓ) >= 2n + 2gd > 0` (since `ℓ <= 2d`).
By Jury's criterion, **every non-translational mode has `|z| < 1` for all graphs and all `g > 0`** (worst antiphasic pair
`|z| = √(gd/(n+gd)) = 0.59` at `g = 0.533`, decaying by `10⁻⁷` in 1 s). Meanwhile:
- Moving together (`u_prev = w + W p`) gives `Δu = 0`: **zero drag on a marching pack**.
- Motion perpendicular to neighbours (`tᵀ J t = 0`) is undamped: **instant sidestepping**.
- Centring the braking band on `reach` removes the step cliff without shrinking the `reach` disk into static core
  compression, while `wish.forward == FULL_INPUT` keeps `u_ahead` smooth across the band and still lets arrived hunters
  (`forward = 0`) yield to rear ranks.

## Behaviour Across Scenarios
- **Door** (`D-RKBGQLEFAYO4LGIZ`): unchanged — `bound` bypasses `joined_damped` when `push.raw != [0, 0]`; arrived
  hunters still yield (`a_pack_of_eight_goes_round_a_wall`, `a_straight_pack_of_eight` pass); radial clamping preserves
  solved direction when `speed > 1` (`a_pack_along_a_wall` passes).
- **Wall**: radial-only `J` leaves sliding along walls undamped (`a_straight_pack_at_an_unbroken_wall` passes).
- **Broken ground**: `jump_clears_step` still inspects final `intent`; 32 hunters on 1-voxel checkerboard steps settle
  to `rest = 0.000`, `pair = 0.000`.
- **Elevated target**: `.min(horiz)` zeroes horizontal braking beneath a ledge (`dy = 1.5 m, 2.0 m`: `0/300` over `0.03 m/s`).
- **Player walks off**: `w + W p - u_prev` jumps immediately on the tick the player moves past `reach`; 25/32 move
  `>0.1 m/s` by tick 5, all 31 with line of sight chase (`chase_pair = 0.082`), arrive, and re-settle (`rest = 0.000`).
- **32 navigators / tick rates / accels**: `32_navigators`, `tick_hz = 20, 60`, `a = 10, 200` all settle to `0.000`.

## Rules Tried, Dropped, and Ablations (40 starts `0..0.975`, paired walking vs `33d7e50b3`)
Baseline (`33d7e50b3`): Stand `40/40` rest fail (`1.000`), `3/40` pair fail (`0.409`); Walk `share = 0.09635`, `over = 0.575`.
**Chosen rule** (`rule.patch`): Stand **`0/40` rest (`max 0.0067`, decays to `0.0000`), `0/40` pair (`0.0000`), mean `0.00017 m/s`**;
Walk **`d_share = -0.00033 ± 0.00554` (`t = -0.06`), `d_over = -0.125 ± 0.172` (`t = -0.72`)**; 551/551 lib tests pass.

Dropped alternatives:
- **Push filter `exp2k`** (`(I+gJ)p = raw(0.5dt) + gJ p_prev`, extra `Crowd` state): fails 2/40 stand (`rest 0.217`, `pair 0.714`); walk `d_sh = +0.00831±0.00567`, `d_ov = +0.200±0.157`.
- **Pair-common velocity `exp4b`** (`carried = common(own, other)`): 0/40 stand, but fails walk (`d_sh = +0.01860±0.00721, t = +2.58`); `exp6c` (`t = +3.16`), `exp5a` Gauss-Seidel (`t = +3.44`, 3 pack fails), `exp6b` (1/40 stand `pair 0.801`).
- **Asymmetric carried `exp6h`** (`own.max(other.min(0))` + `wish_ahead`, `Crowd::velocities`): passes (`0/40` stand; walk `d_sh = -0.00174±0.00530`, `d_ov = -0.150±0.158`), dropped for simplicity once ablations showed `u_prev` alone and quantized `wish.forward` pass equally well with zero `Crowd` state.
- **Off-centre braking bands**: `[reach-brake, reach]` (`exp6e`) shrinks the zero-wish disc 19%, compressing 2/40 stand pairs to `0.492 m`; `[reach, reach+brake]` (`exp6f/g`) leaves rear straight-pack members stopped at `1.5015 m` (1.5 mm short of `reach`).
- **Other forward clamps**: `wish.forward > 0` (`abl3`) passes 40 starts (`max 0.057`) but leaves a persistent `0.053–0.077` limit cycle at `turn 0.350`; `u_ahead.max(forward - 1.0)` (`abl10`) fails stand start 34 (`rest 0.210`).

Single-term ablations proving every retained piece is required:
- Drop `(I + g J)⁻¹` (`abl8`): Stand fails `40/40` rest (`1.000`, `0.519 m/s`), `10/40` pair (`0.761`).
- Drop `u_prev` (`abl7`, stateless `(I+gJ)u = w+Wp`): Walk fails (`d_sh = +0.06329±0.01007, t = +6.28`; `d_ov = +1.975±0.301, t = +6.57`) and `a_pack_of_eight_goes_round_a_wall` fails.
- Replace 2×2 `J` with scalar `k·I` (`abl9`): Walk fails (`d_sh = +0.01387±0.00566, t = +2.45`) and `a_straight_pack_at_an_unbroken_wall` fails.
- Drop radial clamp (`abl4`): `a_pack_along_a_wall` fails (independent axis clamping rotates over-unit vectors).
- Drop `steer_braking` (`abl5`): Stand fails `40/40` rest (`1.000`, `0.153 m/s`), `2/40` pair (`0.615`).
- Drop `v²/(2a)` in `brake_distance` (`abl6`, `v·dt` only): Stand fails start 28 (`rest 0.177`).
- Drop `via.forward.min(straight.forward)` (`stress-abl2`): `32_navigators` fails (`rest = 1.000`, `0.120 m/s`).

## What Tests Must Pin
- `server/src/sim/pack.rs`: keep all 11 existing courses unchanged (including `a_crowd_of_thirty_two_round_a_standing_player_...` and its determinism check); add multi-rotation check (at least the 5 starts `0, 0.1, 0.25, 0.5, 0.75`) and a walk-off / re-settle check.
- `server/src/spacing/tests.rs`: unit tests on `joined_damped` for (1) zero drag when `u_prev == w + W p`, (2) zero damping perpendicular to a neighbour axis, (3) contraction on an opposing pair for any `gain > 0`, (4) direction preservation under radial clamp, and (5) `Crowd::bytes` unchanged (zero allocation after start).
- `server/src/mobs.rs`: unit tests on `brake_distance` (`v²/(2a)` vs `v·dt` fallback) and `steer_braking` (zero inside `inner`, linear ramp across `[inner, outer]`, full past `outer`, and `.min(horiz)` directly beneath an elevated target).

## Known Limits
- **High walk speed (`5.0 m/s`)**: one `i8` input step is `5.0/127 = 0.0394 m/s`, already above `0.030 m/s`; one hunter
  toggling `0 <-> 1` at the outer edge of the braking band (`wish.forward = 126 <-> 127`) shows `rest = 0.60` even
  though crowd mean speed is `0.0012 m/s`. At shipped `walk_speed = 3.0 m/s`, one LSB is `0.0236 m/s < 0.030 m/s`.
- **Extreme weight (`8.0`, 2× shipped)**: the same `126 <-> 127` outer-edge toggle leaves one hunter at `rest = 0.12`
  (mean `0.013 m/s`). At `weight = 2.0 < 3.0`, static equilibrium sits below `0.50 m` by design (`PUSH_REACH = 1.5`).
- **256-hunter pursuit & tick p99**: untested here (shared build host); verify pile size and `< 8 ms` p99 on the
  reference machine (`task/crowd-at-rest` criterion 3).
