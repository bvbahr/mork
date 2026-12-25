# Proofs and certificates: task/map-squares

This companion document holds the derivations, finite certificates, and complete loop inventory cited by `DESIGN.md` and `PLAN.md`. Every archived count lives as plain text under `/opt/coding/share/mork/map-squares/bends/` (`< 200 KB` each).

## 1. Complete loop inventory of `Builder::build` (Finding 2)

Every loop in `core/src/world/map/{asked,country,ground,links,list,lone,mains,noise,places,road,route,tunnel}.rs` as the code stands now (`STAGE = 64` round-nearest, `STATIONS = 60`, `HELD = 473`, `MAX_NEAR_LINKS = 25`, `TRIED = 1000`, `MAX_BORES = 4`, `SETTLED = 77`, `PLOT_MARGIN = 4`), with what later steps mean to change marked as **meant**. Every loop whose round count hangs on the seed or the content is either counted in `Counts` (`COUNT = true` in tests/benches, compiled out via `COUNT = false` in normal builds and timed batch runs) or bounded directly by a constant beside it.

| # | Module & function | Loop / operation | Count or constant bound | Today's cap | Step 3 (meant) |
|---|---|---|---|---|---|
| 1 | `asked::Asked::start` | Reset `slots` (`27×27`) and `NoiseCache` (`6` cell tables, `120` slots + `fade_recip`, built Step 1a) | `resets` (`SPAN*SPAN = 729`); `NoiseCache` reset const | `729` (in `resets <= 275 324`) | `729` (`NoiseCache` built Step 1a) |
| 2 | `asked::Survey::near_links` | Reset `NearLinks` (`25`), `5×5` origins × `16` partner bits (`400`), `touches` (`octagon` `8` + `meets` `<= 48`) | `resets`, `near_touches`, `near_links`; `25×16` const | `25` reset, `125` `touches`, `25` links | `12` reset, `125` `touches`, `12` links |
| 3 | `links::partners` | `<= 388` origins: `24` spots (`const`), `16` partners × `<= 24` offset lookup (`const`), `16 × <= 24` third-place checks | `origins`, `third_places`; `24` & `16` const | `388` orig, `148 992` third | `388` orig, `148 992` third |
| 4 | `places::Map::drawn`, `Places::room` | `<= 621` places: `4` spots (`const`) × (`1` `country` + `4` `land`) + `1` `land` + `1` `room` + `odds` scan (`<= MAX_PLACE_KINDS = 8`) | `places` (conservative **charge** of `25` lands/place = `17` `land` + `4` `country` + `1` `room` noise; accounting stays as pinned); `4` & `<= 8` const | `621` (`15 525` charged lands, `<= 4 968` odds) | same |
| 5 | `asked::Survey::centre_of` | Linear scan of `centres[..centre_count]` (`<= 43`) across `<= 77×9 + 22×2 = 737` calls; on `<= 43` misses, `centre_squares` (`3×3 = 9` const) | `centre_scans`, `centres`; `9`/miss const | `31 691` scans, `43` misses (`387` sq) | `19 307` scans (`449×43`), `43` misses |
| 6 | `asked::Survey::settle` / `place` | `<= 77` settled places × `<= 8` neighbour `too_near` + `claim` checks | `settled`, `settle_checks` | `77` settled, `616` checks | `45` settled, `360` checks |
| 7 | `mains::Survey::is_main`, `Asked::seek` | `<= 275` `is_main` calls: `windows_holding` (`32` rects const → `<= 12` windows), `is_marked` (`<= 13 × 2 × 16`), `Asked::seek` linear scan of `windows[..<=22]` | `is_main_calls`, `window_scans`, `windows`; `32`/`16` const | `275` calls (`8 800` rects), `72 600` scans, `22` win | `132` calls (`4 224` rects), `34 848` scans, `22` win |
| 8 | `mains::Survey::seek` | `<= 22` windows (`60` sq): `Search::NEW` (`60`), Dijkstra `<= 60×60 + 232` (`<= 60` pops, `16` partner bits), predecessor backtrack `mark_main` (`<= 59`, `partner` `<= 16`) | `resets`, `main_road_work`, `predecessors_marked` | `1 320` reset, `84 304` work, `1 298` marks | same |
| 9 | `mains::Survey::lean` | `<= 50` main ends: `16` partner bits (`<= 5` links, `is_main`, `PARTNERS` `<= 16`), `C(16,2)=120` bit filter → `<= 10` angle pairs | `lean_calls`, `lean_pairs`; `16`/`120` const | `50` calls, `500` pairs | `24` calls, `240` pairs |
| 10 | `route::Survey::lay` (way lanes) | `<= 25` links, `<= 59` stages/link: `land` across `±most(i)` (`<= 1 692`/link) | `way_links`, `way_stages`, `way_lands` | `25` links, `1 475` st, `42 300` lands | `12` links, `676` st, `19 248` lands (+`84` chord-grade lands, meant Step 2) |
| 11 | `route::Routing::way` | `cost.fill` (`165`), `next.fill` (`165`/st), `5` moves/lane (`5×(way_lands - way_links)`), `<= 13` transitions (`search_steps`), `5` end moves (`const`), `side.fill` (`60`), backtrack (`stages`) | `resets`, `way_stages`, `search_steps`; `5` const | `249 000` fills, `549 900` steps, `1 475` back | `114 240` fills, `250 300` steps, `676` back (`LinkRoad::aabb` & divisors built Step 1a; bends DP, meant Step 2) |
| 12 | `route::Survey::lay` (cuts) | `roads.len() <= 3` max (`const`), `<= 25` links × `<= 473` tests: `offset(t)` + `3` `land` reads (`UNHELD` skipped) | `cut_lands`; `tests = 8×way_stages + way_links <= 11 825` | `35 475` lands (`11 825` tests) | `16 260` lands (`5 420` tests) |
| 13 | `route::Routing::profile` | `<= 25` links × `<= 3` kinds × `2` (`normal`/`lowered`): early height-gap reject OR `4` sweeps over `0..=n` (`n <= 59`) | `profile_calls`, `profile_stations`, `profile_rejected` | `150` calls, `9 000` st/sweep (`36 000` tot), `<= 150` rej | `72` calls, `4 128` st/sweep (`16 512` tot), `<= 72` rej |
| 14 | `route::Routing::within_cut` | `<= 25` links × `<= 3` kinds × `<= 473` tests (pass 1 of `heights_held`, `UNHELD` skipped, short-circuits on fail) | `heights_held`, `cut_rejected` | `35 475` held (`<= 141 900` tot), `<= 75` rej | `16 260` held (`<= 48 780` tot), `<= 36` rej |
| 15 | `tunnel::Tunnels::start` & `clear_bores` | `walls` (`473`) + `alone` (`473`) per link; `clear_bores` (`4`) per kind & on failed `bore` | `resets`, `bores_rejected` | `23 650` + `600` resets | `11 352` + `144` resets |
| 16 | `tunnel::Tunnels::load` | `<= 25` links: `bore_places` (`<= 42`) `place` + `ListPlace::of`; `bore_origins` (`<= 72`) × `16` partner bits → `<= 140` `Line::between` + `NearLink::of` (with precomputed divisors, built Step 1a) | `tunnel_places_loaded`, `tunnel_links_loaded`; `72×16` const | `1 050` pl, `3 500` nl (`1 800` orig) | `240` pl, `960` nl (`504` orig; `NearLink` divisors & lazy `stage_mask` built Step 1a) |
| 17 | `tunnel::Tunnels::measure` | `<= 25` links × `<= 472` intervals: **2** `speed` (`offset` + `isqrt`) calls per interval in today's code | `measure_speeds` | `23 600` speeds (`11 800` intervals) | `10 816` (`2` calls/interval; caching prev speed reverted: `< 1 ms` on the reference machine) |
| 18 | `tunnel::Tunnels::free` | Lazy once/test (`<= 11 825` calls): build `stage_mask` (`[u64; 3]` bitmask, `192 >= NEAR = 140`) lazily once/stage across `links[..<=140]` with threshold `CLEAR*Q + half_arc + 4*Q`, test masked links via `ends_near` + `off_at_least`, `rect.squares().count()` (`<= 42` const/call), scan `places[..<=42]` (`reserve_tests` w/ squared-distance cull) | `free_calls`, `links_looked` (once/stage), `link_tests`, `reserve_tests`; `rect.count <= 42` | `11 825` calls, `1 655 500` looked, `1 111 550` lt, `496 650` rt | `5 420` calls, `54 080` looked (`stage_mask` built Step 1a; `454 080` under simple proofs), `108 400` lt (`454 080` simple), `32 520` rt (`113 520` simple) |
| 19 | `tunnel::Tunnels::bores` | `<= 75` calls (`<= 3` kinds/link): pass 1 (`<= 473`: `heights_held`, lazy `walls` `2` lands, `Walk::test`, `near_a_mouth` `<= 8` mouths), final pass (`<= 473`: `heights_held`, `within` `<= 4`, `near_a_mouth` `<= 8`) | `heights_held`, `wall_lands`, `walk_tests`, `mouth_checks`, `bores_rejected`; `within <= 4` const | `106 425` (cap `141 900`) hh, `23 650` wl, `35 475` walk, `567 600` mouths, `<= 75` rej | `48 780` hh, `10 840` wl, `16 260` walk, `130 080` mouths, `<= 36` rej |
| 20 | `tunnel::bore_of` | `<= 300` runs (`25×3×4`): `grown` + `short` expansion loops, `2` tries (`const`) calling `covered` | `bore_runs`, `bore_grow_steps`, `bore_tries`, `cover_rejected` | `300` runs, `37 200` grow, `600` tries, `<= 600` rej | `72` runs, `17 424` grow today (`12×3×(472+2+10)`; `17 568` once Step 1b adds `+2` room steps), `144` tries, `<= 144` rej (+`lower_bore_length`/`has_room_cell`, meant Step 1b) |
| 21 | `tunnel::covers` & `strip` | `<= 600` tries (`TRIED = 1000` v/link): columns (`<= 616`/link), `while next[0] < u` (`<= 134`/link), `2` mouths (`const`), `2` directions `while (lo..=hi)` → `road.near` (`3` steps const) handed off to `Tunnels::ground_with` (`foot_with_near`: `9` pl, `0` extra `near`) | `strip_cols`, `strip_advances`, `nodes_looked`, `cover_lands`, `nodes_shaped` | `15 400` cols, `3 350` adv, `162 500` looked, `115 000` cover lands | `3 996` (`4 008`) cols, `960` adv, `45 600` looked, `31 800` cover lands (meant Step 1b; `foot_with_near` built Step 1a) |
| 22 | `list::Builder::build` (sort & places) | `roads[..<=25].sort_unstable_by_key` + `9` `ListPlace::of` (`const`) | `near_links`; `9` const | `<= 25` sort, `9` places | `<= 12` sort, `9` places |
| 23 | `lone::List::add_lone`, `clear`, `floor_of`, `ground_at` | `256` plots (`const`): **plot-country read** (`<= 256` `country`), `partition_point` (`<= 5` steps of `<= 16` kinds), `4` spots (`const`) × (`clear`: `<= 9` places + `<= 25` roads w/ `near`+`within`; `floor_of`: `6` `ground_at` × `3` `List::foot` = `18` **ground-node reads** w/ `9` places + `<= 25` roads) | `plots`, `lone_node_lands` (`lone_lands = plots + lone_node_lands`), `lone_clear_calls`/`places`/`roads`, `lone_floor_calls`/`points`, `lone_spots_rejected`, `nodes_shaped`; `256`, `<= 5`, `4`, `3` const | `256` plot-country, `18 432` ground-node (`18 688` lone lands), `1 024` clear (`9 216` pl, `25 600` rd), `1 024` floor (`6 144` pts), `<= 1 024` rej | `256` plot-country, `14 336` ground-node (`14 592` lone lands, even-corner meant Step 3; today's 3-node `ground_at` hits `14 336` nodes at `4 779` of the `6 144` floor-point cap), `12 288` clear rd (+`LoneSelector` variant/accept, meant Step 3) |
| 24 | `country::climate`/`country`/`land`/`small`, `noise::value` | Inside every land/country read (`NoiseCache` cell cache + exact `f64::sqrt` `isqrt` + Barrett `Recip`, built Step 1a): `2` slow fields (`const`), `start` fade (`2` fields), `2 × <= MAX_COUNTRIES` (`<= 8`) loops + `4` octaves (`const`); `ground::foot` loops over `9` places (squared-distance cull) + `roads` (`LinkRoad::aabb` cull, `1` or `<= 25`) + `within` (`<= 4` bores) | inside every land/country & `nodes_shaped`; `MAX_COUNTRIES = 8`, `MAX_BORES = 4` const | `8` countries (`blend <= 1024`, `start` fade), `9` pl, `<= 25` rd (`<= 4` bores) | same (`<= 12` rd, `<= 2` bores; `NoiseCache`, `LinkRoad::aabb` & place cull built Step 1a) |

**Total caps today vs Step 3 (meant):**
- **Today (proven in `tests/roads.rs`):** **`251 000`** lands (`250 638`: `15 525` places + `42 300` ways + `35 475` cuts + `23 650` walls + `115 000` covers + `256` plot-country + `18 432` lone ground-nodes), `134 000` `nodes_shaped` (`133 432`), `162 500` `nodes_looked`, `100` bores, `size_of::<List>() = 12 344 <= 12 560` (cap `19 800`), `Builder + 324 = 57 476 <= 61 494`.
- **Meant for later steps (`PLAN.md`):** Step 1a′ `135 800` lands (`73 700` shaped, `78 000` looked, `48` bores); Step 1b `112 400` lands (`50 300` shaped, `45 600` looked, `24` bores); Step 2 `112 500` lands (`+84` chord-grade); Step 3 **`108 400`** lands (`46 200` shaped, `45 600` looked, `24` bores, `14 336` lone ground-nodes).

**Not in today's code (meant for later steps, printed as `"not in this batch"` in the worst batch):**
- Step 1b: `lower_bore_length` and `has_room_cell` (`bore_of` room-cell checks).
- Step 2: `chord_max_grade_pm` (grade along the chord) and `draw_bow` / `shift + frac` bends DP search.
- Step 3: `LoneSelector` (choice of a building's variant and placement acceptance) and even-corner `ground_at`.

**Counting overhead:** every internal generator function is parameterized on `const COUNT: bool` (monomorphized inside `mork-core`). Normal builds instantiate `COUNT = false`, eliminating all counter writes at compile time. Tests and the worst batch instantiate `COUNT = true` to verify every count and `COUNT = false` to time the exact shipped code; a suite test checks bit-exact equality between both instantiations.

**Real-square cap probe (2026-12-25):** two separate probe passes checked `under_caps` across lawful adversarial 8-country `blend = 1024`, `Start { country: 0, calm: 0, fade: MAX_FADE }`, 3-road-kind, 16-lone-kind maps (spanning steep terrain, `tunnel = 36` and `tunnel = 500`, dense and wide spacing, high `push`, and steep `way` climb costs):
- **Pass 1 (`15 616` runs; `15 584` distinct squares):** `27` lawful maps × `4` seeds (`1..=4`) × `144` grid squares (`12 × 12` at `[7·i, 7·j]` in `[7..=84]²`) = `15 552` grid runs, plus `64` runs of the `32` named `costliest::CASES` (two passes). **0 passed any cap.**
- **Pass 2 (`8 064` runs; `8 064` distinct squares):** `7` lawful maps × `8` seeds (`1..=8`) × `144` grid squares (`12 × 12` in `[96..108]²`). **0 passed any cap.**

**Note on early time estimates and Step 1a:** the earlier `48–62 ms` figure in `DESIGN.md` was a local reckoning that the reference machine did not bear out (`123.7 ms` median / `144.3 ms` slowest on the first reference-machine run of the hand-built batch, and `111.70 ms` median / `120.90 ms` slowest on the real-squares batch at `d42da5e34`). After Step 1a's four bit-exact speedups and the worst-batch fix pricing `lone_near` at its full cap of `184 320` (`14 336 × 12 + 12 288`, using captured full-projection calls where `road.near(spot).is_some()`, since no cap in the generator bounds road orientation, AABB coverage of `[0, 2048]²`, or the overlap of `12` boxes; rob1, 2026-12-25, `cb867164e`, `rob1-speedups-cb867164e.txt`), both tables fit one worker (`66.67 ms`): `step 3` takes `40.62 ms` median / `43.17 ms` p99 / `43.29 ms` slowest (`W = 1`; `W = 2`: `41.06 / 44.65 / 59.94 ms`) and `step 3, simple proofs` takes `48.17 ms` median / `48.61 ms` p99 / `48.82 ms` slowest (`W = 1`; `W = 2`: `48.82 / 49.46 / 57.22 ms`), with `0` late chunks and `151 ns` per land.

**`NoiseCache` hit floor and batch gap, reckoned:** each `land()` checks `28` cached corner hashes (`climate12`: `8`, `climate11`: `8`, `land10`: `4`, `land8`: `4`, `land6`: `4`; `oct 3` is uncached), `country()` `16`, and `room()` `4` (`district13`). Cold-starting every unit (each place, link, cover try, and plot) and splitting curves into `<= 400 v` sub-arcs (diameter `< 448 v = 7 × 64 v`, zero `land6` conflict; `land8` backtracking within a `512 v` corridor `< 768 v`, zero `land8` conflict; `land10`/`climate11`/`climate12`/`district13` wrap `>= 4 096 v`), Minkowski cell packing bounds total misses across all six phases:
- Places (`621`, each inside one `[288, 1760]²` square): `<= 621 × (4 + 8 + 8 + 16 + 52 + 52) = 86 940`.
- Ways (`12` links, `688` / `720` stations): `<= 12 × (32 + 72 + 100 + 328) + stations × 56 = 44 912` (`46 704` simple).
- Cuts (`12` links, `L <= 4 255 v`, `w = 14 v`, `11` chunks): `<= 12 × (32 + 72 + 72 + 220 + 1 144) = 18 480`.
- Walls (`12` links, `w = 28 v`, `<= 12` cover breaks → `<= 23` pieces): `<= 12 × (32 + 72 + 264 + 548 + 1 640) = 30 672`.
- Covers (`12` links, `<= 12` tries, `Σ L_k <= 600 v`, `w = 56 v`, `<= 13` pieces): `<= 12 × (32 + 72 + 192 + 380 + 700) = 16 512`.
- Lone (`256` plots, cold per `128 × 128` plot): `<= 32 + 72 + 64 + 4 096 + 9 216 = 13 480`.
Summing gives at most `210 996` misses out of `2 921 536` lookups (**`>= 92.78 %`** hit) for `STEP_3` and `212 788 / 3 024 064` (**`>= 92.96 %`** hit) for `STEP_3_SIMPLE`. The timed batch already incurs `124 920` (`95.98 %` hit) / `127 036` (`96.06 %` hit) misses, leaving at most `86 076` / `85 752` missed hashes unpriced. At `<= 2.51 ns/hash` scaled to `rob1`'s `151 ns/land` (`1.73 ns/hash` local), that gap costs **`<= 0.22 ms < 0.30 ms`** (and `0.47 ms` even if every `28` missed hashes were priced as a full `151 ns` `land()`).

**These sums are a reckoning and no proof.** A cover's strip is 56 v wide, and 400 + 56 is more than the 448 v the split into pieces rests on, so the covers' row may miss more often than it says; and the numbers of cells in each row are given without their derivation. Step 4 of `PLAN.md` measures the misses instead. What hangs on it is small beside the 17.85 ms one worker has to spare.

**Reference-machine stray slow runs under the §7 pace model:** across the `160`-run reference-machine series (rob1, 2026-12-25), an occasional identical run adds up to `38 ms` of thread CPU time (`+27` to `+38 ms` on earlier commits; `cb867164e`'s `W = 2` runs saw two smaller strays of about `19 ms` on `step 3` and `8 ms` on `step 3 simple`). With `step 3 simple`'s slowest ordinary `W = 1` time `C_ord = 48.82 ms`, a `+38 ms` stray takes `C_spike = 86.82 ms`, which exceeds the steady-state pace `A = P·T = 66.67 ms` (`200/3 ms`), so spare time inside `66.67 ms` does **not** hold it; the per-square deadline `K·T = 200.0 ms` (§7) does:
- **One `+38 ms` stray** (`86.82 ms`): finishes `113.18 ms` under `200.0 ms` (`0` late), leaving `b_1 = 86.82 - 200/3 = 20.15 ms` backlog past the next release. Each ordinary square drains `A - C_ord = 17.85 ms`, so square 2 turns around in `68.97 ms` (`b_2 = 2.31 ms`), square 3 finishes at `184.46 ms < 200.0 ms` (`b_3 = 0`), and square 4 starts back on schedule — **back in step after `2` ordinary squares**.
- **Consecutive `+38 ms` strays:** each adds `20.15 ms` of backlog (`turnaround_m = 86.82 + (m - 1) × 20.153 ms`). Up to **`6` in a row** stay on time (`6`th turns around in `187.59 ms <= 200.0 ms`, back in step after `7` ordinary squares). The **`7`th consecutive stray is the first late square** (`207.74 ms > 200.0 ms`, `7.74 ms` late; the row returns to step after `ceil(m × 60.46 / 53.54) = 8` ordinary squares).
- **No guarantee:** the `160` cold runs are an empirical measurement of reference-machine jitter, not a bound against longer or clustered host stalls.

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

1. **Actual predicate:** `Tunnels::build_stage_mask` builds a `[u64; 3]` bitmask (`192 >= NEAR = 140`) keeping near link `nl` for stage `s` iff `nl.off(mid) < CLEAR * Q + half_arc + 4 * Q`, where `half_arc = (lengths[j1] - lengths[jm]).max(lengths[jm] - lengths[j0])` is the larger half-stage length from `measure_mode`'s rounded-up trapezoidal sum (NOT a fixed `206 * Q`), and `nl.off(p) = max(across - 256Q, -along, along - len, slant(along), slant(len - along))` is the maximum of six signed half-plane distances (NOT Euclidean distance to the corridor).
2. **Slack and rounded `half_arc` requirement for the Step 1a′ certificate:** `measure_mode` rounds `long` up by `+1`, each `speed` up by `+1`, and each eighth-stage part up by `(2·TESTS - 1)/(2·TESTS)`, so every test in stage `s` lies within Euclidean distance `half_arc + 4` (in 256ths) of `mid = point((8·s + 4) · 512)`, and `+ 4 * Q` covers `off`'s Lipschitz factor and floor rounding. Under round-nearest (`L_s <= 67.20` v) and `|g'| <= 0.525`, continuous half-stage arc is `<= 37.95` v while `measure_mode`'s rounded `half_arc` reaches `9 716` (`37.953` v), putting `CLEAR * Q + half_arc + 4 * Q` up to `52 724` (`205.95 * Q`; under round-down `L_s <= 70.4` v it reaches `207.77 * Q > 206 * Q`). Therefore, if Step 1a′ builds the `20`-link certificate to narrow `stage_mask` storage, its inclusion envelope MUST hold for the **rounded `half_arc`** computed by `measure_mode` (i.e. `CLEAR * Q + max_rounded_half_arc + 4 * Q`), not just the continuous arc or a fixed `206 * Q`.
3. **Exact convex 8-gon envelope of `{p : nl.off(p) < R * Q}` (checked in the earlier archive at `R = 207`, covering `205.95 * Q + 1 * Q` under round-nearest):**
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
   - **Contention caveat & reserve status:** $C_2$ is NOT proven equal to $C_1$; two active square workers share LLC and memory bandwidth with each other and with chunk workers, so `map_squares::worst_batch` measures `W = 2` directly beside chunks against `133.33 ms`. One worker (`W = 1`, `66.67 ms`) remains the plan and two workers (`W = 2`, `133.33 ms`) the reserve; the earlier `48–62 ms` figure was a reckoning that the reference machine did not bear out.
3. **Assumptions behind standing-time numbers (`23` ticks solo, `110` ticks 8 joiners, `40` ticks under `5.0 s` `join_patience_ms`):**
   - Sim ticks run at nominal `30 Hz` without skipped/stalled ticks delaying hand-outs;
   - Chunk workers produce `6` surface chunks/tick without falling behind (`chunk.behind == 0`);
   - Eight joiners arrive within one tick needing `<= 32` distinct uncached squares;
   - Actual server join pacing remains gated by the slice's 8-joiner server gate (`join_patience_ms = 5 s`), not replaced by this recurrence.
