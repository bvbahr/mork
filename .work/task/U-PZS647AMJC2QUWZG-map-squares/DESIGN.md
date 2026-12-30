# Design: map squares — bound, gentle bends, wider spacing, plants and floors

What the map is and why stands in `DESIGN-map.md` of `slice/faceted-ground`. This says how one square is worked out so that its worst work fits the pace, how roads bend gently in flat country, what the wider spacing and tighter limits cost in main roads on fresh seeds, and what plants and whole-metre floors ask of a square's list. Detailed derivations, finite certificates, and the complete 24-row loop inventory live beside this file in `PROOFS.md`; every archived count lives as text (`< 200 KB`) under `/opt/coding/share/mork/map-squares/bends/`.

Each claim is marked: **proven** (derived here or in `PROOFS.md`, or held by an existing test), **counted** (a program ran all cases or the rules, output archived), **seen** (sampled), **estimated** or **guessed**.

Lengths are in metres, or in voxels of half a metre where said (`Q = 256` sub-voxels per voxel). A *land* is one reading of the ground before places and roads: seven noises and the blend of countries.

## In short
- **A square costs at most 116 101 lands** as the generator stands after step 4 (plain products over `MAX_NEAR_LINKS = 12`, `Targets::PROVEN`, **proven / counted**: `tests/roads.rs` and the worst batch read the same table). The ground of a lone building's spot is read at 6 points of 3 nodes. The reading at 14 nodes a spot (`112 005` lands) and the tighter joint-sum / `S_cull ≤ 20` / cover-bound caps (`108 400`) are **not built**: two threads leave room without them. All cuts are square-independent so adjacent squares sharing a road always agree.
- **Fits the pace (`P = 2, K = 6`) with two threads that make squares** (`W = 2`, `MAKERS` in `server/src/squares/table.rs`), which requires a steady end-to-end service `C_2 ≤ 133.33 ms` (`PROOFS.md` §7). Instead of summing isolated primitives, `map_squares::worst_batch` runs **one assembled worst batch** over real squares of lawful maps from cold beside a live chunk worker and a chunk-only control on `rob1`. Measured there on 2026-12-27: `94.21 ms` at its slowest with two threads and no chunk late; with one thread `99.00 ms` of `66.67`, so one is not enough. Ten rows of the batch fall short of their caps; scaled up they are reckoned, not measured, to bring it to about `121 ms`.
- **Gentle bends** (all road kinds): keep `STAGE = 64` **round-nearest** (`STATIONS = 60, HELD = 473`), fold one C-arch into DP lanes via `shift + frac` (`SUB = 16`), and linearly yield the arch on steeper chords (`80..150 ‰`, `≤ 84` lands/sq). Keeps approved flat-farmland looks (**67 m med / 80 m p90**, `+1.60 %` length), **0** extra main roads lost (`count-main-roads-ablation.txt`), and exhaustive finite DP reachability (**25 349 140** cases, `0` failures, `count-cert-dp-reach.txt`).
- **Wider spacing & tighter tunnels on fresh seeds 77–82** (`71–76` retired after rule change; `count-fresh-77-82.txt`): passes spacing (`92.2 %` in `450..1350 m`, worst `87.1 %`, thirds `28.8 / 40.3 / 23.0 %`) and every core-strength tunnel, overlap, clearance, facet-depth, cold-order, earthwork and mouth check (`0` shut villages); `600 v / 2 bores` broke `0/576` extra main roads on tuning and `+1/192` on fresh `77–82` (under the `≥ 2/192` disproof threshold).
- **Plants & whole-metre floors**: `PLOT_MARGIN = 12` (even, `≥ 11` for plants); even `sides` and `at`, whole-metre floors (`|ground − floor| ≤ 0.50 m`), `UNDER_FLOOR = 4` (`2.0 m`). `Builder::build_with(..., LoneSelector)` owns deterministic `0..4` spot replay while building placement owns variant identity, transformed front door and swept-approach `accept(&list, candidate)`, keeping one `List::lone` array (`12 B` per entry).

## What "fits" means
Hand-outs occur at release times `r_j = (j − 1)A` (`j ≥ 1`, `A = P·T`, `T = 1000/30 = 33.333 ms`), due at `d_j = r_j + K·T` (`K = 3P`), served by `W` dedicated square workers (`W = 1` today; chunks on other workers) with worst end-to-end service (dispatch + wake + build + reply) `C_W = S_W + δ` under concurrent chunk load. By exact release/deadline induction (`PROOFS.md` §7, **proven**):
- **`W = 1`**: `f_j = C_1 + (j − 1)·max(A, C_1)` (no queueing delay when `C_1 ≤ A`).
- **`W ≥ 1`** (job `j = qW + m`, `1 ≤ m ≤ W`): `f_{qW+m} = (m − 1)A + C_W + q·max(WA, C_W)`.

| Case | Exact condition | Limit (`W = 1, P = 2, K = 6`) | Nominal wait until standing |
|---|---|---|---|
| One square (`n = 1`) | `C_W ≤ K·T` | `200.0 ms` | 23 ticks (`0.77 s`) |
| Unbounded row (`n → ∞`) | **`C_W ≤ W·P·T`** | **`66.67 ms`** (`133.33 ms` at `W = 2`) | steady, 0 backlog |
| Eight joiners (`n = 32`) | `C_1 ≤ ((31P + K)/32)·T` | `70.83 ms` | 110 ticks (`3.67 s`, 40 ticks under `5.0 s`) |

**Assumptions for standing times:** nominal `30 Hz` sim ticks with no skipped/stalled ticks delaying hand-outs, chunk workers sustaining `6` chunks/tick with `chunk.behind == 0`, and 8 joiners arriving needing `≤ 32` distinct uncached squares; the slice's 8-joiner server gate remains required. `W = 2` is NOT proven `2×` capacity without measuring `C_2` under two-worker contention (`PROOFS.md` §7). `P = 3, K = 9` leaves only 5 ticks of `join_patience_ms` and is rejected.

## Gentle bends

### The rule (one rule for all road kinds)
Keep `STAGE = 64` **round-nearest** (`stages = ((len / Q + 32) / 64).max(4)`, `n ∈ 10..=59` for real links `640..=3764` v, `L_s ∈ [61.09, 67.20)` v, `STATIONS = 60`, `HELD = 473`). Rounding down was dropped after ablation showed it broke `+6` net main roads (`7` lost, `1` gained) for only `10` stages saved. Offsets use `SUB = 16` (`1/32 m`, `lane_sub = 256`, `side: [i16; 60]`).

For each link (canonical `ends[0] < ends[1]`):
1. **Chord-grade yield (`80..150 ‰`, `≤ 7` interior `land` reads = `≤ 84` lands/sq)**: sample `land` at `k = 1..=7` of `8` along the chord (`a` and `b` heights are already known), take `max_grade_pm = max_k |h_k − h_{k-1}| * 1000 / seg_len_q`. Linearly scale arch amplitude and `bend` cost: `scale_pct = 100` at `≤ 80 ‰`, `0` at `≥ 150 ‰`, `((150 − g) * 100) / 70` between. Flat farmland (`≤ 80 ‰`) keeps 100 % of the approved arch; steep approaches yield cleanly so bends cost `0` main roads.
2. **Per-link C-arch `bow[0..=n]`** (zero if `bend_reach == 0`, `scale_pct == 0`, or `n < 10`): from `draw(seed, BEND_SALT = 150, ends)` draw `sign ∈ {±1}`, `mag ∈ 55..=100 %`, `apex ∈ 40..=60 %`. With `pad = 2`, `bow[0..=2] = bow[n−2..=n] = 0`; interior `span = n − 4` follows a `C¹` piecewise-quadratic bell clamped to `±3/4 · line.most(i) · 256`:
   - `raw_amp = (bend_reach * SUB * l_vox / bend_length * l_vox / bend_length) * mag / 100 * scale_pct / 100`
   - `amp = min(raw_amp, 192 * SUB, max_slope * span * 18 / 100, max_bend * span^2 / 28)`
3. **Shift + fractional offset (`shift + frac`)**: `shift[i] = (bow[i] + 128).div_euclid(256)`, `frac[i] = bow[i] − shift[i] · 256 ∈ [−128, 128)`. Lane slot `s ∈ −most(i)..=most(i)` sits at `off_of(i, s) = (s * 256 + frac[i]).clamp(−most(i) * 256, most(i) * 256)`. `bow`, `shift`, `frac`, `slot_at` live inside `Routing` (in `Builder`, **0** extra stack bytes).
4. **DP transitions, hard guards and terminal check**: move `m ∈ −2..=2` relative to `shift` (`next_slot = slot + to + shift[i+1] − shift[i]`, `to = m + turn`, `turn ∈ −1..=1`, `i == 0 ⇒ turn == 0`), checking `|d1| ≤ max_slope = (ls_q * 21 / 40) / SUB_Q` (`27.7°`) and `|d2| ≤ max_bend = (ls_q^2 / (232 * Q)) / SUB_Q` (`R ≥ 116.0 m`). Stage cost: `STAGE + across·d1²/256² + turn·d2²/256² + steep·rise²/(100·Q²) + eff_bend·|next_slot − shift[i+1]|.min(2)` (`eff_bend = bend * scale_pct / 100`; `bend_reach = 0` removes the arch, NOT terrain-driven bends). Before reading `from`, `Routing::way` checks `best_cost < FAR / 2`, returning `None` if unreachable.

**Ways weighed (kept: Way 3):** (1) 2D bend-cost field adds noise and swings neighbours in lockstep; (2) fixed 8 m lanes without `frac` snap flat or kink 8 m in one 32 m stage; **(3) `shift + frac` C-arch + chord-grade yield** costs `≤ 84` lands/sq and `0` DP steps, keeps `1/32 m` smoothness, and loses `0` main roads.

**Proofs under bends (`PROOFS.md` §§3, 5):** `R ≥ 116.0 m` and `≤ 27.7°` hold on the continuous quadratic spline by direct edge guards (**proven**); octagon containment (`≤ 0.500` vs `0.5278`) and endpoint agreement hold (**proven**); `|d1| ≤ 564 ⇒ d1²/256² ≤ 4.85`, **`|d2| ≤ 311`** (`d2²/256² < 2`), staying inside `FAR = i64::MAX / 4` (cost assertion updated in Step 2). **Exhaustive finite DP reachability** over all `n ∈ 10..=59`, all integer `amp_abs ∈ 0..=max_amp(n)` at tightest `ls_q`, all `apex ∈ 40..=60`, both signs and all `first ∈ −2..=2`: **25 349 140** cases, **0 failures** (**counted**, `count-cert-dp-reach.txt`). **Tunnel acceptance (built Step 1b)**: `bore_of_mode` checks `has_room_cell` (the cell at the bore's middle, then the `8 × 8` window round it; `512 B` `Tunnels::room` scratch in `Builder`, `0` stack growth, `0` lands), skipping cover/debit on bores without a cell, growing `short` by at most `+2` single-test steps and never asking the same bore twice (`≤ 4` checks/`bore_of`, `≤ 288` checks/sq, counted in `Counts::room_checks`); `every_bore_has_a_whole_cell_of_room` repairs `147/147` failing `27.7° / 36 v` bores in `+1` step and sees `0` accepted bores below `36.0 v` (`min_true_len = 36.5843 v`), so `lower_bore_length` is **not built**. `road.near()`'s along-error after 3 steps is under `0.10 v` as **measured** (`0.0386 v` seen across `54 576` samples), not proven: the room window relies on it (`≤ 0.4 v`), the cover bounds do not. Half-spacing `4.793 < 6 = BETWEEN` (**proven / counted**).

**Pictures & bend metrics** (approved flat-farmland look preserved; `04-car-view` is `23 ‰ ≤ 80 ‰`, 100 % identical; folder `gpc21:/scratch/agent1/dert-scratch/mork/20261225T061343Z-169927d4-map-bends`, http://10.11.1.21:8765/_/s/gwki7x7o3h): farmland `≤ 1°` straight run **67 m med / 80 m p90** (`+1.60 %` length; `+2.05 %` all), min `R = 116.0 m`, max slope `27.7°` on fresh `77–82` (**counted**, `count-fresh-77-82.txt`).

## Main roads by cause and fresh seeds 77–82
Paired ablation on tuning seeds `5..=22` (`576` town pairs, exact `mains.rs::seek` predecessor paths, `count-main-roads-ablation.txt`):

| Step | Change on `5..=22` | `5,9,14` (/96) | `rest15` (/480) | Total (/576) | Lost / Gained vs prev | Causes of lost pairs |
|---|---|---|---|---|---|---|
| `0` | Old narrow spacing, straight, `1000 v / 4 b` | 6 | 53 | 59 | baseline | — |
| `0→1` | **Wider spacing** (owner's choice) | 11 | 50 | 61 | **14 lost / 12 gained** | 5 fill/bridge, 4 no-bore, 3 end-res, 1 place-res, 1 steep |
| `1→2d` | `STAGE = 64` round-down *(rejected)* | 11 | 56 | 67 | 7 lost / 1 gained | 2 fill/bridge, 2 bore `< 18 m`, 1 `TRIED`, 1 cover/rock, 1 no-bore |
| `1→2b` | Raw bends without yield *(rejected)* | 13 | 56 | 69 | 11 lost / 3 gained | 4 fill/bridge, 5 bore `< 18 m`, 1 `TRIED`, 1 cover/rock |
| `1→3` | **Bends + `80..150 ‰` chord-grade yield** | 11 | 50 | 61 | **0 lost / 0 gained** | none |
| `3→4` | **`TRIED = 600 v, MAX_BORES = 2`** | 11 | 50 | 61 | **0 lost / 0 gained** | none (`+1/192` on fresh `77–82`) |
| `4→5` | **Explicit `lower_bore_length` + `has_room_cell`** | 11 | 50 | 61 | **0 lost / 0 gained** | none |

Wider spacing alone shifted `5,9,14` from `6/96` to `11/96` (`59 → 61` overall); dropping round-down and adding chord-grade yield completely removed the bend regression (`0` lost, `0` gained).

**Core-strength verification on tuning `5–22` (`count-tuning-5-22-fixed.txt`) and fresh `77–82` (`count-fresh-77-82.txt`):**
All seven weak checks from `review.md` were replaced with exact core predicates (SAT 6-gon corridor overlap, full `List == List` cold check, `part_of_s` 25 pts/m clearance, exact `foot.depth(y) == near.height − y·Q` tunnel facet check, independent `16 v` lone mouth margin, exact `seek` path, disproof threshold `≥ 2/192` extra broken main roads). Seeds `71–76` were retired; **fresh `77–82`** were named beforehand and run once (**counted**):
- **Spacing**: `92.2 %` in `450..1350 m` (worst `87.1 %`, `0` `< 450 m` min `452 m`, thirds `28.8 / 40.3 / 23.0 %`, p10–p90 `600–1289 m`, med `898 m`, towns `≥ 1558 m`).
- **Main roads**: `19/192` broken (`158` asph / `15` lesser, `192/192` detour `1.28–1.37`, `21` no-tunnels); `600 v / 2 b` vs `1000 v / 4 b` = `19` vs `18` (**`+1/192`**, passes `< 2/192`).
- **Tunnels, geometry, earthworks, lone**: `26` tunnels (`19.8–196.4 m`, med `52 m`), `0` clearance (`75 325`), `0` facet (`8 738`), `0` rock-layer (`4 795`), `0` cover/room/mouth/cold/overlap/border/fill/cut/`>50°` errors; plain facet excess `0.75 %` (`+0.89 %` worst, `0` over `1.06×+0.5 %`); shut villages **`0/241`** (`2/755` tuning), towns `0/96`; lone `17.5–19.0 / km²`, max door `0.50 m`, `0` edge `< 11 v`.

**The tunnel limits of step 1b, per link (seeds `5..=22`, both spacings; counted).** Before: today's generator with `TRIED = 1000` v, `MAX_BORES = 4` and no room check, as before `ee0dbc72f` and `8d9749b7e` (made by hand in a scratch copy of the tree). After: the generator with the room window of `PROOFS.md` §5. Squares `[-9, 12]²`; a link is written once, by its two ends, from whichever of its squares is in the sample, so those that come from outside are listed too.

| | today's spacing | wider spacing |
|---|---|---|
| Main roads broken (of 576), before → after | 59 → 59 (0 newly) | 61 → 61 (0 newly) |
| Villages that lost their last road | 0 | 0 |
| Links with a tunnel, before → after | 182 → 176 | 191 → 184 |
| Tunnels gone / shortened / new, by link | 6 / 3 / 0 | 8 / 2 / 1 |
| Squares changed / of them without a changed link | 18 / 0 | 19 / 0 |
| Squares with no tunnel before or after that changed | 0 of 8 359 | 0 of 8 348 |

- **Today's spacing, gone:** `s=5 [4,-7]-[4,-6]`, `s=6 [12,-5]-[13,-5]`, `s=7 [-6,-8]-[-5,-8]`, `s=17 [7,10]-[8,10]`, `s=21 [6,-4]-[7,-4]`, `s=21 [7,1]-[8,1]`. **Shortened:** `s=9 [8,-1]-[9,-2]` (`315.1 → 237.7` v), `s=10 [3,-6]-[4,-6]` (`306.7 → 99.5`), `s=21 [11,-10]-[11,-9]` (`375.2 → 95.1`).
- **Wider spacing, gone:** `s=6 [12,-5]-[13,-5]`, `s=7 [-6,-8]-[-5,-8]`, `s=17 [1,-7]-[2,-7]`, `s=19 [12,-3]-[12,-2]`, `s=20 [-1,12]-[-1,13]`, `s=21 [0,9]-[0,10]`, `s=21 [6,-4]-[7,-4]`, `s=21 [7,1]-[8,1]`. **Shortened:** `s=12 [-8,-9]-[-8,-8]` (`493.1 → 485.0`), `s=21 [11,-10]-[11,-9]` (`375.2 → 95.1`). **New:** `s=22 [5,-3]-[5,-2]` (`85.0`).

## How the worst square is brought under 66.67 ms

### Levers weighed (all kept levers are square-independent)
| Lever | Effect | Cost in roads | Status |
|---|---|---|---|
| 1. `MAX_NEAR_LINKS = 12` (plain products; joint sums `676` st / `5 420` tests / `19 248` lanes **not built**) | `−52 %` link caps | **0** | **Built (Step 1a′)** |
| 2. `bore_origins = +2` (`NEAR = 80`), `bore_places = +1` (`PLACES = 20, SETTLED = 45`), `stage_mask: [u64; 2]` (reserves `+0` and `S_cull ≤ 20` **not built**) | `−43 %` loaded links, `−52 %` reserves | **0** | **Built (Step 1a′)** |
| 3. Bit-exact fast paths (`NoiseCache`, `NearLink` divisors & `stage_mask`, `foot_with_near`, `LinkRoad::aabb`) | `~70 ms` saved on `rob1` | **0** (bit-exact) | **Built (Step 1a)** |
| 4. `TRIED = 600 v, MAX_BORES = 2` + `has_room_cell` (per-try cover bounds `L/4+15.25 / 4L+25 / 5L+75` → `370 / 2 760 / 3 900` per link; tighter `2 650 / 3 800` **not built**) | `−22 080` cover lands | `0/576` both spacings, `+1/192` fresh | **Built (Step 1b)** |
| 5. Even-corner `lone::ground_at` (`≤ 14` nodes/spot vs `18`) | `−4 096` lone lands | **0** (bit-exact) | **Not built** (two threads leave room) |
| 6. Per-square work cap / `P = 3, K = 9` | breaks border / join patience | high | **Reject** |
| 7. `W = 2` square workers (`133.33 ms`, `+54 KB` scratch, contention-measured) | `~2×` budget | **0** | **Built (Step 4)** |

### Certificates and rules (`PROOFS.md` §§2–6, **proven / counted**)
- **12 links & `most_asked` (built Step 1a′, `PROOFS.md` §6)**: `tests.rs::links_and_what_a_square_asks_for_keep_their_bounds` preserves `PARTNERS` (16) and `MAX_LINK ≤ 3 764` v, enumerates the 44 shaping pairs over `octagon` and `meets`, proves **`MAX_NEAR_LINKS = 12`** under three load-bearing exclusions (`no_triangles`, `crossing`, `endpoint_dominance`; ablations `16 / 16 / 36`), and checks **`most_asked = [621, 388, 45, 22, 43]`**. **Joint sums (`676` stages, `5 420` tests, `19 248` lanes) are not built**; caps stay at plain products over 12 links (`708` stages, `5 676` tests, `20 304` lanes).
- **Tunnel bore boxes (`+2 / +1`, built Step 1a′) & stage mask at its rounded limit**: `tunnel.rs` holds `bore_origins (+2, NEAR = 80)` and `bore_places (+1, PLACES = 20)` by `const` assertions over the generator's constants (`MARGIN`, `SIDE_LANES`, `LANE`, `STAGE`, `CLEAR`, `FOOTPRINT`, `BETWEEN`, `MAX_HALF_WIDTH`, `STRIP_REACH`), shrinks `stage_mask` to `[u64; 2]` (`128 ≥ 80`), and tests `CLEAR·Q + half_arc + 4·Q` at `measure_mode`'s rounded `half_arc` (`stage_mask_holds_at_its_own_rounded_limit`). **`S_cull ≤ 20` and `+0` reserve boxes are not built** (fallback only if Step 4 needs them; `link_tests` stays `5 676 × 80 = 454 080`, `reserve_tests` stays `5 676 × 20 = 113 520`).
- **Covers (`TRIED = 600`, built Step 1b, `PROOFS.md` §2)**: Minkowski-sum per-try bounds (`cols ≤ L/4 + 15.25`, `kept ≤ 4 L + 25`, `looked ≤ 5 L + 75`) tested over the generator's own `strip_mode` on 792 worst lawful bores, `covers_mode` asked too on 139 of them (`a_cover_try_keeps_its_per_length_bounds`), summed by `const` assertions in `tunnel::link_cover_bounds` (`333 ≤ 370`, `2 700 ≤ 2 760`, `3 900 ≤ 3 900` per link → `4 440` cols, `33 120` kept, `46 800` looked across 12 links). **Tighter `2 650 / 3 800` cover cap is not built** (fallback only).
- **Even-corner `ground_at` (`≤ 14` nodes/spot, Step 3)**: exact from `(b−a)·2 + (c−b)·2 = 2(c−a)` (**proven**). Unchanged rules (`ROAD_REACH = 127`, link tie order, `13·rise` whole rock-cell layer, `MAX_TUNNEL_RISE = 22 %`, `MAX_CUT = 54 v`, overlapping-level blend) stand as before.

### Complete work caps by step (`PROOFS.md` §1 holds all 24 loop rows)
`most_asked = [621 places, 388 origins, 45 settled, 22 windows, 43 centres]`. All rows are plain products over `MAX_NEAR_LINKS = 12` from one shared `worst_batch::work_caps`; tighter joint-sum / `S_cull ≤ 20` / `+0`-reserve / cover-bound rows are **not built**. `Counts` separates the `256` **plot-country reads** (`plots`) from the **lone ground-node reads** (`lone_node_lands`, `18 432` today and Steps 1a′–2, `14 336` Step 3; `Case::rows` keeps their sum `lone_lands`).

| Work row | Step 1a′ (prior) | Step 1b (today, `600 v/2 b`) | Step 2 (bends) | Step 3 (final) |
|---|---|---|---|---|
| Places (`621 × 25`) + Ways + Cuts + Walls | `15 525 + 20 304 + 17 028 + 11 352` | same | `+84` chord | same |
| Tunnel cover lands (`12 × 4 600` → `12 × 2 760`) | `55 200` | `33 120` | `33 120` | `33 120` |
| Lone lands (`256` plot-country + facet nodes) | `256 + 18 432 = 18 688` | `18 688` | `18 688` | **`256 + 14 336 = 14 592`** |
| **Total lands (exact → rounded cap)** | `138 097` → **`138 100`** | `116 017` → **`116 100`** | `116 101` → **`116 200`** | `112 005` (`111 921` pre-chord) → **`112 100`** |
| Nodes shaped / looked at | `73 632` / `78 000` | `51 552` / `46 800` | `51 552` / `46 800` | **`47 456`** / `46 800` |
| Search steps / `links_looked` / `link_tests` | `263 952` / `56 640` / `454 080` | same | same | same |
| `reserve_tests` / `heights_held` / `bores` | `113 520` / `51 084` / `48` | `113 520` / `51 084` / **`24`** | same | same |
| `third_places` / `main_road_work` | `148 992` / `84 304` | same | same | same |
| Non-land loops (`clear`, `profile`, `room_checks`, resets…) | `resets ≤ 133 341`, `mouth_checks ≤ 272 448` | `room_checks ≤ 288`, `bore_grow_steps ≤ 17 568`, `mouth_checks ≤ 136 224`, `resets ≤ 133 197` | same | same |

### Memory (**proven**)
- **`List` today (Step 1b)**: `16` (`square`) + `144` (`9 × 16 B` `ListPlace`) + `8` (`place_count`) + `4 416` (`12 × 368 B` `LinkRoad`, `−16 B` from `MAX_BORES = 2`) + `8` (`road_count`) + `2 560` (`256 × 10 B` `LoneBuilding`) + `8` (`lone_count`) = **`7 160 B`** (asserted `≤ 7 352 B`, down from `7 352 B`). **As built in Step 2**, `LinkRoad` grows `368 → 432 B` with `[i16; 60]` `side` and `List` `7 160 → 7 928 B`. The Step 3 figure was reckoned as `LinkRoad` `368 → 424 B` with `[i16; 60]` `side`, `LoneBuilding` `10 → 12 B`): **`8 344 B`** (cap **`10 240 B`**; `1 059` lists = **`8.84 MB`**).
- **`Builder` + stack today (Step 1b)**: `Tunnels::room` (`[[[i32; 2]; 8]; 8]`, `512 B`) moves the room scan into `Builder` → **`54 512 B`** (up from `53 992 B`) + unchanged `324 B` stack = **`54 836 B`** (asserted `≤ 61 494 B`, zero allocations after start). `stage_links` (`S_cull ≤ 20`) and `res_places` (`+0` reserves) are **not built**; Step 2's `Routing` bends fields (`+480 B`) leave `Builder + 324` around `55.1 KB ≤ 61 494 B`.

## Plants, whole-metre floors and building handoff
- **Plants (`U-ZHQ2VL5S4A7ORC6J`)**: road octagons (`127 v`) and 9 neighbouring places (`256 m`) already cover cross-edge clearance (**proven**). `PLOT_MARGIN` grows `4 → 12` v (even, `≥ 11 = 8 + 3`); with even corners and `places = (PLOT − 2·PLOT_MARGIN − side) / 2 + 1`, every lone building stays `≥ 12 v` inside its square (`5` positions at `MAX_LONE_SIDE = 96`, **proven**).
- **Whole-metre floors (`building-kinds` §3)**: even `lone.sides` (`2..=96` even, odd refused at load), even corner `at`, `floor = (ground(door) + Q).div_euclid(2 * Q) * 2` (`|ground − floor| ≤ 0.50 m`), `OVER_FLOOR = 2` (`1.0 m`), `UNDER_FLOOR = 4` (`2.0 m`). **Exploratory counts** on bent roads (`5–22`, `8.192 km/seed`; simplified place footprints & mid-side doors, NOT final swept approaches; `count-floors-exploratory.txt`): lone **`21 562 → 22 189` (`+2.91 %`, `16.6–19.2/km²`, max door `0.50 m`)**; exploratory places `2/1 071 (0.19 %) → 5/1 075 (0.47 %)` rejected.
- **Single-list handoff for walkable door approaches**: `LoneBuilding` (`12 B`) stores `{ at: [u16; 2], floor: i32, kind: u8, spot: u8, variant: u16 }`. `Builder::build_with(..., selector: &impl LoneSelector)` keeps deterministic `0..4` spot replay in `lone.rs`, while `selector` (building placement; default map-only selector when no building plans are loaded) owns:
  1. `variant(kind, drawn_bits) -> LoneVariant { variant: u16, sides: [i64; 2], front_door: [i64; 2] }` (variant identity + even transformed sides + transformed front-door offset before `floor_of`);
  2. `accept(&list, candidate) -> bool` (swept `0.7 × 1.8 m` approach/landing check over 2 m facets via `List`'s read-only accessors `foot()`, `places()` with `ListPlace::kind: Option<u8>`, `roads()`, `lone()`).
  On `accept == false`, `lone_of` advances to `spot + 1` in the same build (replay test: `95.3 %` recover on `spot 1..3`, `count-floors-exploratory.txt`). Both `List` and placement share the single `list.lone` array; never two lists, never `> 4` spots/plot.

## What content can raise, and what is refused
All prior limits in `core/src/content/worldgen/map/validate.rs` stand, plus: **`way`**: `bend_reach ∈ 0..=192`, `bend_length ∈ 640..=3764`, `bend ∈ 0..=2²⁴`; **`lone.sides`**: `2..=96` **and even** (odd refused by name). Fixed in the generator: `SQUARE = 2048`, `MARGIN = 320`, `STAGE = 64` (round-nearest), `LANES = 33`, `MAX_NEAR_LINKS = 12`, `TRIED = 600`, `MAX_BORES = 2`, `SPOTS = 4`, `PLOT_MARGIN = 12`, octagon.

## Measuring (on the reference machine, Step 4)
Drop the 11-part primitive sum and the `1.10` factor. Step 4 runs **two gates** on quiet `rob1` (release, performance governor, measurement lock):
1. **Assembled maximum-work batch**: a harness calling the generator's **own functions** (not copies) in one contiguous batch driven to the caps in `PROOFS.md` §1 (`Targets::PROVEN`; the log names each row that falls short and why), on an adversarial 8-country `blend = 1024` + `start`-fade map (`3` road kinds, `16` lone kinds), every branch taken (all 9 places + 12 open/bored roads active in `foot`, conflicting banks, `LoneSelector::accept = false` forcing all 4 spots, `within_cut` failing at last test, all 80 near links & 20 reserves at plain-product caps), after a `32 MiB` cold cache flush per run, sent over the real `mpsc` queue (hand-out + wake + reply `δ` inside the timed span) while a concurrent worker runs `6` chunk jobs/tick.
   - **Loops no single legal square drives to cap**: `third_places`, `window_scans`, `centre_scans`, `mouth_checks`, `links_looked`, `link_tests`, `reserve_tests`, and `lone_near` made up by calling the inner generator function on distinct real arguments captured during calibration.
   - **Runs & disproof**: `160` cold runs after 2 warmups; **disproved if the slowest run's wall time `> 66.67 ms` (`W = 1` plan) or `> 133.33 ms` (`W = 2` reserve, hand-outs every `66.67 ms`) or any overlapping chunk tick is late that is not late in the matched chunk-only control**. (The earlier `~48–62 ms` local scaling reckoning from `count-worst-batch-local.txt` was not borne out on `rob1`, where the first hand-built batch hit `123.7 ms` med / `144.3 ms` max; the revised real-squares batch in step 0b is judged directly on `rob1` for both `W = 1` and `W = 2`.)
   - **It is a measurement of a made worst case and not a mathematical guarantee.**
2. **The costliest real squares**: `map_squares::bench` makes the 32 slowest `CASES` one after the other beside the chunk worker and judges each square's own time; it has no queue. The queue is exercised by the server's `square_table::bench`, on other squares, and the pace follows from the batch by `PROOFS.md` §7.

## Not proven
- **The time of the ten rows the worst batch does not bring to their caps** (search steps, strip columns, survey centres, growth steps and others): reckoned at about 27 ms together, against 39 ms of room.
- **Mathematical worst-case wall-time guarantee**: OS/microarchitectural effects are measured on a made worst case, not mathematically proven.
- **Steepness of road banks and overlapping level parts** in arbitrary content steeper than deadvox's (`19 / 403 208` nodes seen).
- **Nearest-point accuracy far out (`> 30.84 v`)** for lone buildings (`≤ 0.077 v` seen up to `127.5 v`, not analytically proven).
- **Realizability of 12 links / `112 100` lands** on one real seed (only upper bounds are proven).
- **Final place-building loss** under real `building-kinds` swept approaches (current `0.47 %` is exploratory).
- **Feel of gentle bends in live play** (approved in stills; owner judges in play).
