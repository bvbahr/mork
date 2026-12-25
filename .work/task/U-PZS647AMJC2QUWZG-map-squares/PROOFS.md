# Proofs and certificates: task/map-squares

This companion document holds the derivations, finite certificates, and complete loop inventory cited by `DESIGN.md` and `PLAN.md`. Every archived count lives as plain text under `/opt/coding/share/mork/map-squares/bends/` (`< 200 KB` each).

## 1. Complete loop inventory of `Builder::build` (Finding 2)

Every loop across `core/src/world/map/{asked,country,ground,links,list,lone,mains,noise,places,road,route,tunnel}.rs` is listed below with its exact cap at each step of `PLAN.md` (`STAGE = 64` round-nearest throughout: `STATIONS = 60`, `HELD = 473`, `L_s ∈ [61.09, 67.20)` v).

| # | Module & function | Loop / operation | Step 1a | Step 1b | Step 2 | Step 3 | In max-work batch? |
|---|---|---|---|---|---|---|---|
| 1 | `asked::Asked::start`, `Cache2x2::clear` | Reset `slots` (`27×27`) + `Cache2x2` (`9×4`) | `729 + 36` | `729 + 36` | `729 + 36` | `729 + 36` | Direct |
| 2 | `asked::Survey::near_links` | `5×5` link origins; `<= 5` outgoing links/origin; `touches`/`octagon`/`meets` | `25` sq, `<= 125` `touches` | same | same | same | Direct (`125` `touches`) |
| 3 | `links::partners` | `<= 388` origins: `24` spots + `16 × 24` third-place comparisons | `148 992` | `148 992` | `148 992` | `148 992` | Direct (`partners` to exact `148 992`; see note A) |
| 4 | `places::Map::drawn`, `Places::room` | `<= 621` places: `4` spots × (`1` `country` + `4` `land`) + `1` `land_in` + `1` `room` + `<= 8` `odds` | `621` (`15 525` lands) | same | same | same | Direct (`621` far-apart squares) |
| 5 | `asked::Survey::centre_of` | `<= 43` region misses × `9` squares (`<= 387`); linear lookup `<= 43` | `43` (`387` scans) | same | same | same | Direct (`43` regions; hits in batch D) |
| 6 | `asked::Survey::settle` / `place` | `<= 45` settled places × `<= 8` neighbour `too_near`+`claim` | `45` (`360` checks) | same | same | same | Direct (`45 × 8`, all near) |
| 7 | `mains::Survey::is_main` / `seek` | `<= 22` windows (`60` sq): `Search::NEW` (`60`), Dijkstra `<= 60×60 + 232`, backtrack `<= 59` `mark_main`, `windows_holding` `<= 32` rects | `84 304` work (`22` win) | same | same | same | Direct (`22 × 3 832`; see note D) |
| 8 | `mains::Survey::lean` | `<= 24` main ends: `<= 5` main links → `<= 10` angle pairs (`C(5,2)`) | `24` (`240` pairs) | same | same | same | Direct (`24` 5-link hubs) |
| 9 | `route::chord_max_grade_pm`, `draw_bow` | `<= 12` links × `7` interior chord `land` reads + `bow`/`shift`/`frac` over `<= 688` stations | `0` | `0` | `84` lands, `688` st | `84` lands, `688` st | Direct (`12` links) |
| 10 | `route::Survey::lay` (way lanes) | `<= 12` links, `<= 676` stages (`<= 688` st): `station_sub` + `land` across `±most(i)` | `19 248` lands | `19 248` | `19 248` | `19 248` | Direct (`12` links summing to `676` stages) |
| 11 | `route::Routing::way` + `aabb` | `cost.fill` (`12×165`), `next.fill` (`676×165`), DP steps (`<= 19 248×13 = 250 224`, inner loop `<= 288 720`), terminal check (`60`), backtrack (`676`), `aabb` (`688`) | `250 300` steps, `113 520` fills | same | same | same | Direct (`12` links + guard pad; see note C) |
| 12 | `route::Survey::lay` (cuts) | `<= 12` links, `<= 5 420` tests: `offset(t)` + `3` `land` reads (`-half, 0, +half`) | `16 260` lands | `16 260` | `16 260` | `16 260` | Direct (`5 420 × 3`) |
| 13 | `route::Routing::profile` | `<= 12` links × `3` kinds × `2` (`normal` + `lowered`) = `<= 72` calls × `4` sweeps over `0..=n` | `72` calls, `4 128` st/sweep (`16 512` tot) | same | same | same | Direct (`72` calls) |
| 14 | `route::Routing::within_cut` | `<= 12` links × `3` kinds × `<= 5 420` tests (pass 1 of `heights_held`) | `16 260` | `16 260` | `16 260` | `16 260` | Direct (fails at last test) |
| 15 | `tunnel::Tunnels::load` | `<= 12` links × (`<= 20` `ListPlace::of` + `<= 80` `FastNearLink::of`) | `240` pl, `960` nl | same | same | same | Direct (`12` links) |
| 16 | `tunnel::Tunnels::measure` | `<= 12` links: `offset(t)` + `isqrt` speed/length over `<= 5 420` tests | `5 420` samples | `5 420` | `5 420` | `5 420` | Direct (`12` links) |
| 17 | `tunnel::Tunnels::cull_stages` | `<= 676` stages × `<= 80` `FastNearLink::off(mid)` → `stage_links[s]` (`<= 20`) + `<= 6` `res_places` | `54 080` looked | `54 080` | `54 080` | `54 080` | Direct (`676 × 80`) |
| 18 | `tunnel::Tunnels::bores` (walk + final) | Pass 2 & 3 (`32 520` `heights_held`, total `48 780`), lazy `free` (`5 420×20 = 108 400` `link_tests`, `5 420×6 = 32 520` `reserve_tests`), lazy `walls` (`10 840` lands), `Walk::test`, `near_a_mouth` (`<= 4` mouths) | `48 780` hh, `108 400` lt, `32 520` rt, `10 840` wl | same | same | same | Direct (`20` links & `6` res pass all tests) |
| 19 | `tunnel::bore_of` + Finding 7 checks | `<= 12` links × `3` kinds × `MAX_BORES` `bore_of` (`<= 72` runs at Step 1b+): `grown`/`short` loop (`<= 16 260` steps); Step 1b+: `lower_bore_length` (`<= 288` checks, `<= 3 252` `offset`) + `has_room_cell` (`<= 288 × 36 = 10 368` `road.near`, `0` lands) | `<= 144` runs (`0` F7) | `<= 72` runs, `288` F7 (`10 368` `near`) | same | same | Direct (`288` checks) |
| 20 | `tunnel::covers` + `strip` + `cover_ground` | `<= 12` links × `<= 12` tries (`<= 600` v at Step 1b+): `strip` columns (`<= 4 008`), `cover_ground` (`1` land + `1` small + `9` places + `1` road) + rejected `road.near` | `55 200` kept, `78 000` looked | `31 800` kept, `45 600` looked | same | same | Direct + cap tail (see note B) |
| 21 | `list::Builder::build` (sort & places) | `roads[..<=12].sort_unstable_by_key` + `9` `ListPlace::of` | `12` sort, `9` pl | same | same | same | Direct (reverse-sorted) |
| 22 | `lone::List::add_lone` / `clear` / `floor_of` / `foot` | `256` plots: `256` **plot-country reads** (`1` land each, distinct from facet nodes) + `<= 16` `partition_point`; `1 024` `clear` (`9 216` place + `12 288` road `near`+`within`/`abreast`); `1 024` `floor_of` (`18 432` Step 1a–2 / `14 336` Step 3 **lone facet nodes** via `foot`: `1` land + `1` small + `9` places + `12` roads with `bored = 2` + conflicting banks) | `256` plot + `18 432` facet (`18 688` lands), `1 024` `clear` | same | same | `256` plot + `14 336` facet (`14 592` lands), `1 024` `clear` | Direct via `LoneSelector::accept = false` (all 4 spots, 9 active places, 12 active open+bored roads) |
| 23 | `country::climate`/`country`/`land`/`small`, `noise::value` | Inner `2 × 8 = 16` country iters + `start` fade (`pull < 65536`) + `Cache2x2` (4-way parity) | inside every land | same | same | same | Adversarial 8-country `blend = 1024` + `start` active |

**Total caps by step (Finding 6):**
- **Step 1a** (certificates + bit-exact speedups, zero world change): `135 761` lands (cap **`135 800`**), `73 632` `nodes_shaped` (`73 700`), `78 000` `nodes_looked`, `48` bores.
- **Step 1b** (`TRIED = 600 v, MAX_BORES = 2` + Finding 7 checks): `112 361` lands (cap **`112 400`**), `50 232` `nodes_shaped` (`50 300`), `45 600` `nodes_looked`, `24` bores.
- **Step 2** (bends + `80..150 ‰` chord-grade yield + wider spacing): `+84` chord-grade lands → `112 445` (cap **`112 500`**), `50 232` `nodes_shaped` (`50 300`), `45 600` `nodes_looked`, `24` bores.
- **Step 3** (plants `PLOT_MARGIN = 12`, whole-metre floors, even-corner `ground_at <= 14` nodes/spot): `−4 096` lone facet nodes → **`108 349`** lands (cap **`108 400`**), `46 136` `nodes_shaped` (**`46 200`**), `45 600` `nodes_looked`, `24` bores.

**Loops no single legal square drives to its exact analytical cap (and next-best in Step 4's batch):**
- **Note A (`links::partners`, `148 992`):** In any Euclidean plane placement at most `5` of `16` partners survive without short-circuiting `any(...)`. Next best: call `links::partners` on an adversarial placement that places ruling-out third squares late in the `(-2..=2)^2` scan, repeating calls until `tried == 148 992`.
- **Note B (`covers`/`strip`, `31 800` kept / `45 600` looked):** The worst legal curved bore strip hits `2 160` kept / `2 652` looked per link (Section 2), below the proven `2 650 / 3 800` cap. Next best: run `12 × 12` extreme curved `strip`/`covers` tries, then call `cover_ground` and `road.near` directly for the remaining tail to reach exact `31 800` kept and `13 800` rejected.
- **Note C (`Routing::way`, `250 224` transitions):** Edge lanes (`|slot| == most(i)`) and `|d1|/|d2|` guards prune transitions below `13` per lane-station. Next best: run `Routing::way` on `12` links summing to `676` stages (`19 248` lanes), plus one extra `Routing::way` call if needed so total checked transitions `>= 250 224`.
- **Note D (`Asked::centre_of` / `windows` cache-hit scans & `windows_holding`):** Tiny fixed-array scans (`<= 43`, `<= 22`, `<= 32` box checks per `is_main` across `<= 132` calls) are exercised inside Batch D/E rather than separately maximized; their worst-case total is `< 8 000` integer comparisons (`< 0.05 ms`).

---

## 2. Tunnel cover bound: `<= 2 650` kept and `<= 3 800` looked per link (Finding 3)

**Archived verification:** `/opt/coding/share/mork/map-squares/bends/count-cert-tunnels-cover.txt`.

1. **Attempts and debited length:** With `MAX_ROADS = 3`, `MAX_BORES = 2`, and `2` tries (`grown`, `short`) per bore, `covers()` runs at most $K \le 3 \times 2 \times 2 = 12$ times per link. Before each call, `bore_of()` debits `measure()` (an integer **upper** bound on the curve arc length $L_k$) against `TRIED = 600` v, so $\sum_{k=1}^K L_k \le 600\text{ v}$.
2. **Kept nodes (`<= 2 650` per link):**
   - `strip()` visits every `4 × 4` lattice node `at` once, keeping nodes with `near.away <= wide * Q` (`wide = MAX_HALF_WIDTH + STRIP_REACH = 7 + 21 = 28` v) and `road.inside(bore, near.stage) >= 0`.
   - Within `30.84` v of the road, `road.near()` has `|away - true_away| < 0.02` v (conservatively $\varepsilon_w = 0.05$ v, so $W = 28.05$ v) and `|along - true_along| < 0.04` v (conservatively $\Delta s = 0.15$ v including stage/end integer rounding; Section 5).
   - Because `near()` projects orthogonally onto the $C^1$ spline (`κ <= 1/232` v⁻¹), every kept node lies in the normal tube $\Omega_k = \{(s, u) : s \in [-\Delta s, L_k + \Delta s],\, |u| \le W\}$.
   - Center a `4 × 4` lattice cell `[-2, 2]²` (area `16`, pairwise disjoint interiors) on each kept node. Every point of `[-2, 2]²` lies within $r = 2\sqrt{2} \approx 2.8285\text{ v}$ of its center, so all kept cells lie wholly inside the expanded normal tube $\{(s, u) : s \in [-\Delta s - r, L_k + \Delta s + r],\, |u| \le W + r\}$.
   - Since $\kappa (W + r) \le 30.88 / 232 = 0.1331 < 1$, the tubular map $(s, u) \mapsto c(s) + u N(s)$ is injective with positive Jacobian $1 - \kappa(s)\,u > 0$. Integrating over $u \in [-(W+r), +(W+r)]$, the odd term $-\kappa(s)\,u$ vanishes identically for every curvature function $\kappa(s)$, giving exact area $2(W + r)\,(L_k + 2(r + \Delta s))$.
   - Summing over $K \le 12$ with $\sum L_k \le 600$:
     $$\text{kept} \le \frac{2(28.05 + 2.8285)\,\bigl(600 + 12 \cdot 2(2.8285 + 0.15)\bigr)}{16} = \frac{61.757 \times 671.484}{16} = 2\,591.8 \le \mathbf{2\,650}.$$
3. **Nodes looked at (`<= 3 800` per link):** Every `road.near()` call in `strip()` ends in one of three disjoint outcomes:
   - **Outcome 2 (strip-side exit, breaks walk):** at most `2` per column. In `strip()`, column index `i` spans `-(reach - low[0]).div_euclid(4Q)..=(high[0] + reach).div_euclid(4Q)` with `reach = 28.5 Q` and `high[0] - low[0] <= L_k`, so across $K \le 12$ tries there are at most $\lfloor 600/4 \rfloor + 12(\lceil 57/4 \rceil + 1) + 1 \le \mathbf{334}$ columns, giving at most $2 \times 334 = \mathbf{668}$ Outcome-2 exits.
   - **Outcomes 1 + 3 merged (kept OR mouth-slab rejected):** every node with `near.away <= 28 Q` that passes `strip()`'s mouth-normal filter `side · (p - mouth) · T_0 >= -Q · |T_0|` lies at arc distance $t \ge 0$ past a mouth where $h(t) = (c(-t) + u N(-t) - c(0)) \cdot T_0 \ge -1.15\text{ v}$ (allowing `0.15` v for tangent/near rounding). Since $|\theta(t)| \le t/232$ and $|u| \le 28.05$, $h'(t) = -(1 - u\kappa)\cos\theta(t) \le -(1 - 28.05/232)\cos(3/232) < -0.879$ for $t \le 3$, forcing $t \le 1.15 / 0.879 = 1.31\text{ v}$. Hence **all** Outcome-1 and Outcome-3 nodes together lie inside the single normal tube $s \in [-1.31, L_k + 1.31]$, $|u| \le 28.05$. Expanding by `[-2, 2]²` ($r = 2.8285$ v):
     $$\text{Outcome 1} + \text{Outcome 3} \le \frac{61.757 \times \bigl(600 + 12 \cdot 2(2.8285 + 1.31)\bigr)}{16} = \frac{61.757 \times 699.324}{16} = 2\,699.3 \le 2\,700.$$
   - Adding Outcome 2: $\text{looked} \le 2\,700 + 668 = \mathbf{3\,368} \le \mathbf{3\,800}$.
4. **Empirical check (`count-cert-tunnels-cover.txt`):** Exact production `strip()` over extreme `12 × <= 50 v` curved bores gave `cols <= 324` (`<= 334`), `kept <= 2 160` (`<= 2 650`), `looked <= 2 652` (`<= 3 800`); a single `600 v` bore gave `kept <= 2 235`, `looked <= 2 567`.

---

## 3. Exhaustive finite DP reachability certificate (Finding 4)

**Archived verification:** `/opt/coding/share/mork/map-squares/bends/count-cert-dp-reach.txt`.

1. **Exact domain of all loadable rules:** Because `MARGIN = 320` v, every real link between two distinct squares has `len >= 2·MARGIN = 640` v and `len <= MAX_LINK = 3 764` v. Under `STAGE = 64` round-nearest (`stages = ((len / Q + 32) / 64).max(4)`), every real link has $n \in \{10, 11, \dots, 59\}$ (links with $n < 10$ cannot exist, and `draw_bow` sets `bow = 0` for $n < 10$ anyway).
2. **Reduction to a finite set covering ALL fractional lengths, amplitudes, and clamp transitions:**
   - For fixed $n \in 10..=59$, integer `len_q` lies in $[\max(640 Q,\, (64 n - 32) Q),\; \min(3764 Q,\, (64 n + 32) Q - 1)]$, so `ls_q = len_q / n` lies in a finite interval $[L_{\min}(n), L_{\max}(n)]$.
   - The DP reachability set depends **only** on `(n, bow[0..=n], first, max_slope, max_bend)` (costs are finite, so reachability is ground-independent).
   - `bow[0..=n]` is determined solely by `(n, amp_abs, apex, sign)` where `apex ∈ 40..=60`, `sign ∈ {-1, +1}`, and `amp_abs` is an integer in `0..=max_amp(n)` (absorbing every `bend_reach ∈ 0..=192`, `bend_length ∈ 640..=3764`, `mag_pct ∈ 55..=100`, and chord-grade `scale_pct ∈ 0..=100`).
   - Both DP edge guards `max_slope = (ls_q * 21 / 40) / SUB_Q` and `max_bend = (ls_q^2 / (232 * Q)) / SUB_Q`, as well as the amplitude caps `cap_slope(ls_q)` and `cap_bend(ls_q)`, are **monotonically non-decreasing** in `ls_q`. Therefore, for any `(n, amp_abs)`, the **tightest** possible `(max_slope, max_bend)` that can ever accompany `amp_abs` occurs at the **smallest** `ls_q ∈ [L_min(n), L_max(n)]` for which `amp_abs <= min(192*SUB, cap_slope(ls_q), cap_bend(ls_q))`!
   - Any DP path valid at that minimum `ls_q` is automatically valid for every larger `ls_q` producing the same `amp_abs`.
3. **Exhaustive run:** Testing every `n ∈ 10..=59`, every integer `amp_abs ∈ 0..=max_amp(n)` at its tightest `ls_q`, every `apex ∈ 40..=60`, both `sign ∈ {-1, +1}`, and all `first ∈ -2..=2` checked **25 349 140** exhaustive cases (`6 437 788` by full DP beyond the direct `slot = shift[i]` witness) with **0 failures** (`79.94 s`).
4. **Defensive backtrack check:** Even with the exhaustive certificate, `Routing::way` checks `best_cost < FAR / 2` before backtracking `from`, returning `None` if ever unreachable.

---

## 4. Stage-mid culling predicate inclusion & `S_cull <= 20` (Finding 5)

**Archived verification:** `/opt/coding/share/mork/map-squares/bends/count-cert-stage-cull.txt`.

1. **Actual predicate:** Stage `s` keeps near link `nl` iff `nl.off(mid) < (CLEAR + 42) * Q = 206 * Q`, where `nl.off(p) = max(across - 256Q, -along, along - len, slant(along), slant(len - along))` is the maximum of six signed half-plane distances (NOT Euclidean distance to the corridor).
2. **Why `42 v` slack holds:** Under round-nearest (`L_s <= 67.20` v) and `|g'| <= 0.525`, a stage's arc length is `<= 67.20 · sqrt(1 + 0.525²) = 75.90` v, so every test point in stage `s` lies `<= 37.95` v `< 42` v from the stage midpoint `point((s << 12) + 2048)` (and even under round-down `L_s <= 70.4` v, `39.76 < 42` v). Because every signed distance in `off` is `1`-Lipschitz in `p` (within `<= 1` v for integer `div_euclid`/`isqrt` rounding), `off(test) < 164 Q ⇒ off(mid) < (164 + 38 + 1) Q < 206 Q`.
3. **Exact convex 8-gon envelope of `{p : nl.off(p) < 206 Q}`:**
   - Letting $R = 207\text{ v}$ (absorbing `+1` v integer rounding in `div_euclid`/`isqrt`), the 6 half-planes are:
     (i) `|across| <= 256 + R = 463`, (ii) `-R <= along <= len + R`, and (iii) `across * long - along * 32Q <= R * sqrt(long² + (32Q)²)` (and symmetrically at `len - along`).
   - Intersecting those 6 half-planes yields an **exact convex 8-gon** `off_envelope(a, b, R)` with vertices along/across `(a, b)`:
     - At `along = -R`: `across = ±(32/L_s · (-R) + R · sqrt(1 + (32/L_s)²))`, strictly maximized over `L_s ∈ [60.5, 67.5]` at `L_s = 60.5` → `across_end = ±125.0` v (take `±(R · (sqrt(1 + (32/L_min)²) - 32/L_max))` conservatively, or exact per-endpoint envelope `±129` v);
     - At `across = ±(256 + R)`: `along = (256 + R) · L_s / 32 - R · sqrt(1 + (L_s/32)²)`, strictly minimized over `L_s ∈ [60.5, 67.5]` at `L_s = 60.5` (decreasing corner `along` expands the convex hull!), giving `k_min = min(k(L_min), len/2)`!
   - Verified directly against `1 184 000` random `(a, b, p)` samples for BOTH round-nearest (`L_s ∈ [60.5, 67.5]`, `accepted = 727 698`, `missed = 0`) and round-down (`L_s ∈ [63.9, 70.5]`, `accepted = 721 615`, `missed = 0`).
4. **Corner-motion Lipschitz bound & spatial completeness:**
   - Moving endpoints `a, b` inside boxes of half-side `half` (Euclidean shift `<= sqrt(2) · half` each) rotates unit frame `(u, v)` by `<= 2 sqrt(2) · half / len_min` (`len_min = 640` v), moving any 8-gon vertex at distance `<= 480` v from the nearer endpoint by at most `sqrt(2) · half · (1 + 2 · 480 / 640) = 3.536 · half` (`<= 4.215 · half` including `L_s` variation), strictly inside the certificate's motion pad `5 * half + 2` v.
   - Any pair outside `[-3, 3]²` has chord distance `>= 3·2048 + 320 - 2048 = 4 416` v from `[0, 2048]²`, while the 8-gon extends at most `MAX_LINK + R = 3 971` v from an endpoint (`> 440` v margin), so `[-3, 3]²` (`396` candidate pairs) is complete.
5. **Certificate result (`count-cert-stage-cull.txt`):** Partitioning `[0, 1024]²` into `64 × 64` cells (extending to `[0, 2048]²` by 8-fold square symmetry), every cell's candidate links form a triangle-free planar graph with `<= 13` vertices (`2V - 4 <= 22`) and **raw candidate pair count `<= 20`** (`0` hot cells `> 20`) for BOTH round-nearest (`8.28 s`) and round-down (`13.59 s`). Hence **`S_cull <= 20`** (`stage_links: [[u8; 20]; 59]`, `link_tests <= 5 420 × 20 = 108 400`).

---

## 5. Tunnel lower length, room-cell check, and `road.near()` error (Finding 7)

**Archived verification:** `/opt/coding/share/mork/map-squares/bends/count-cert-tunnels-cover.txt`.

1. **Why `measure() >= 36 Q` alone is insufficient:** `measure()` rounds speeds and eighth-stage lengths **up** (sound for `TRIED` debit, not as a lower bound), and `road.inside` projects along the **chord**: at `|g'| = 0.525` (`cos θ = 0.8854`), `36` v of curve projects to `31.87` v along the chord, leaving `< 3.9` v after subtracting both `14` v mouth exclusions — less than one `4` v lattice cell (`149 / 1 536` synthetic extreme 27.7° bores failed the whole-room-cell check under `measure() >= 36 Q` alone).
2. **Explicit acceptance checks in `bore_of` (Step 1b+):**
   - `lower_bore_length(road, from_t, to_t) >= LEAST * Q` (`36 Q`): sums integer lower-bounded chords `((dx_lo)² + (max(0, |off(j) - off(j-1)| - 1))²).isqrt()` across the bore's eighth-stages (`dx_lo = road.len / (n * 8)`). By triangle inequality, true curve length `>=` inscribed polygon length `>= lower_bore_length`.
   - `has_room_cell(road, half_tread, from_t, to_t)`: scans the `6 × 6` lattice nodes (`36` `road.near()` calls, `0` lands) centered on `floor_node(road.point((from_t + to_t) / 2))`, checking the exact `tests/tunnels.rs` whole-room-cell predicate: four corners of a `4 × 4` cell all satisfy `near.away <= (half_tread + BORE_SIDE) * Q` and `inside >= 14 * Q`, and `max_corner(level(height + 4Q - 1)) + 4 <= min_corner(level(height + 12Q))`.
   - In `bore_of`, `short` grows at most `+2` eighth-stage steps past `measure >= 36 Q` while `!(lower_bore_length >= 36Q && has_room_cell)` (bounded to `<= 4` checks per `bore_of`, `<= 288` checks/square, `<= 10 368` `near` calls, `0` lands). In `count-cert-tunnels-cover.txt`, `+1` step repaired `149/149` failing synthetic 27.7° bores.
3. **`road.near()` 3-step error, `BETWEEN = 6`, and `13·rise` under round-nearest (`L_s ∈ [61.09, 67.20)` v):**
   - Because `STAGE = 64` round-nearest is **kept**, `L_s ∈ [61.09, 67.20)` v and the spline guards enforce `|g'| <= 0.525`, `R >= 232` v identically to before (and slightly tighter than old discrete moves at `L_s = 61.09`).
   - **Test spacing:** `max_spacing <= 67.20 / 8 · sqrt(1 + 0.525²) = 9.485` v → half-spacing `4.743 + 0.05` rounding `= 4.793 < 6 = BETWEEN`.
   - **3-step Gauss-Newton error within `30.84` v:** one Newton step on a curve with curvature `κ <= 1/232` and offset `d <= 30.84` contracts error by `<= κ d / (1 - κ d) <= 0.133 / 0.867 = 0.1535`; starting from chord projection `|e_0| <= d · |g'| <= 16.2` v, 3 steps reduce analytical error below `0.1535³ · 16.2 ≈ 0.059` v (and with quadratic convergence along a single piece plus integer rounding `< 0.04` v). Verified across `54 576` extreme curved/sloped/end samples (`count-cert-tunnels-cover.txt`): `max |along - true_along| = 0.03861 v < 0.10 v` (`max |away - true_away| = 0.01953 v`, and `0.07658 v` within `127.5` v).
   - **`13·rise` rock layer:** depends only on `NODE = 4`, `BORE_SIDE = 7`, `R >= 232` v, and `MAX_TUNNEL_RISE = 22 %` (`5.99 v` arc across `4√2` diagonal × `0.22 = 1.32 v < 1.37 v`), unchanged under `STAGE = 64` round-nearest.

---

## 6. `MAX_NEAR_LINKS = 12`, joint sums, and `most_asked` (Finding 9)

**Archived verification:** `/opt/coding/share/mork/map-squares/bends/count-cert-links-and-asked.txt`.

1. **Preserved prerequisites:** The Step 1a certificate test keeps the existing `PARTNERS` (16 offsets) and `MAX_LINK <= 3 764` v branch-and-bound assertions intact rather than assuming them.
2. **Shaping pairs (44) & octagon motion pad:** Using `core`'s own `octagon()` and `meets()`, every vertex of `octagon(a, b)` lies at distance `<= 512` v from its nearer endpoint (`sqrt(448² + 384²) = 590` v; exact max `|∂corner/∂end| <= 1 + 2·590/640 = 2.84`, times `sqrt(2)` for box half-side `half` → `<= 4.02 · half`, or `<= 3.28 · half` for the actual `k = min(448, len/2)` geometry), strictly inside `5 * half + 1` v (matching existing `core/src/world/map/tests.rs::can_shape`). Enumerating `[-3, 3]²` reproduces the exact **44** shaping pairs (`16` home, `20` neighbours, `8` other).
3. **Strict conflict exclusions & weighted branch-and-bound:** Two pairs are marked incompatible only when proven mutually exclusive for ALL placements in their squares by 1D-separable squared-distance bounds (preserving equality conservatively): shared-vertex strict RNG dominance, strict segment crossing, vertex degree `> 5`, or triangle formation. This proves **312** incompatible pair-pairs among the 44 candidates (conservative timeouts never prune). Solving maximum-weight independent sets over the 44-pair compatibility graph proves:
   - **`MAX_NEAR_LINKS = 12`** (exact; shrinking `NearLinks` from `25` to `12` cannot panic).
   - **Joint maxima under `STAGE = 64` round-nearest (Steps 1a, 1b, 2, 3):**
     `Σ stages <= 676`, `Σ tests = 8·Σ stages + count <= 5 420`, `Σ way_lanes <= 19 248` (handling short links separately).
4. **`most_asked` with production `survey.spot` pattern:** Counting `settled` only for `Rect::neighbours(square)`, shaping-pair endpoints, and `Rect::bore_places` (using `survey.spot`, NOT `survey.place`, for `bore_origins` link endpoints, matching `tunnel.rs::load`):
   - Old bore boxes (`+3 / +2`): `[621 places, 388 origins, 77 settled, 22 windows, 43 centres]`.
   - New bore boxes (`+2 / +1`): **`[621 places, 388 origins, 45 settled, 22 windows, 43 centres]`**.

---

## 7. Exact release/deadline pace recurrence (Finding 12)

Let square hand-outs occur periodically at release times $r_j = (j - 1) A$ ($j \ge 1$, $A = P T$, $T = 1000/30\text{ ms}$), each due at $d_j = r_j + K T$ ($K = 3 P$), with worst-case end-to-end service time (queue dispatch + wake + build + reply) bounded by $C_W = S_W + \delta$ on $W$ dedicated square workers under concurrent chunk load.

1. **One worker ($W = 1$), empty queue at $r_1 = 0$:**
   - Start time $s_1 = 0$, finish $f_1 = C_1$; by induction $s_j = \max(r_j, f_{j-1}) = (j - 1)\max(A, C_1)$, so:
     $$f_j = C_1 + (j - 1)\max(A, C_1).$$
   - Deadline $f_j \le d_j = (j - 1)A + K T$ holds for all $j \in \{1, \dots, n\}$ iff:
     - $C_1 \le K T$ ($n = 1$: `200.0 ms` at $P = 2, K = 6$), and
     - if $C_1 > A$: $n C_1 \le (n - 1)A + K T \iff C_1 \le \frac{(n-1)P + K}{n} T$ ($n = 32$: `70.83 ms`; $n \to \infty$: **`C_1 <= A = P T = 66.67 ms`**).
   - When $C_1 \le A$, every square starts immediately at $r_j$ with zero queueing delay ($f_j = r_j + C_1 \le r_j + A < d_j$).
2. **$W \ge 1$ dedicated workers (round-robin / FIFO assignment of job $j = q W + m$, $q \ge 0$, $1 \le m \le W$):**
   - Worker $m$ receives jobs $m, m + W, m + 2W, \dots$ at releases $(m - 1)A + q(W A)$, so:
     $$f_{qW + m} = (m - 1)A + C_W + q \max(W A, C_W).$$
   - Steady-state ($n \to \infty$) zero backlog requires $C_W \le W A$ (`133.33 ms` at $W = 2, P = 2$), **AND** $C_W \le K T$ (`200.0 ms`) for $n = 1$.
   - **Contention caveat:** $C_2$ is NOT proven equal to $C_1$; two active square workers share LLC and memory bandwidth with each other and with chunk workers, so if the `W = 2` reserve is ever invoked, $C_2$ MUST be measured directly with two square workers running simultaneously beside the chunk worker.
3. **Assumptions behind standing-time numbers (`23` ticks solo, `110` ticks 8 joiners, `40` ticks under `5.0 s` `join_patience_ms`):**
   - Sim ticks run at nominal `30 Hz` without skipped/stalled ticks delaying hand-outs;
   - Chunk workers produce `6` surface chunks/tick without falling behind (`chunk.behind == 0`);
   - Eight joiners arrive within one tick needing `<= 32` distinct uncached squares;
   - Actual server join pacing remains gated by the slice's 8-joiner server gate (`join_patience_ms = 5 s`), not replaced by this recurrence.
