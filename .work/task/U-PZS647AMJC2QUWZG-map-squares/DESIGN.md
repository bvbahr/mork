# Design: map squares — bound, gentle bends, wider spacing, plants and floors

What the map is and why stands in `DESIGN-map.md` of `slice/faceted-ground`. This says how one square of it is worked out so that **even the worst square that can be built fits the pace**, how roads bend gently in flat country, what the wider spacing gives on fresh seeds, and what plants and whole-metre floors ask of a square's list.

Each claim is marked: **proven**, **counted** (a program went through all cases, or ran the rules), **seen** (sampled, so no bound), **estimated** or **guessed**.

Lengths are in metres, or in voxels of half a metre where said (`Q = 256` sub-voxels per voxel). A *land* is one reading of the ground before places and roads: seven noises (four climate, three height octaves) and the blend of countries.

## In short
- **A square costs at most 108 100 lands** (down from 251 000, −57 %), with every other kind of work tightened beside it (**proven / counted**). All cuts are square-independent: two squares sharing a road always agree.
- **Fits the pace (`P = 2, K = 6`, `W = 1` square worker)** means a worst square's build plus dispatch satisfies `S + δ ≤ 66.67 ms` so that no single square, unbounded row of squares, or burst of eight joiners ever makes the sim wait (**proven**). By primitives scaled from the reference machine's `326 ns/land`, the new bound prices to **~43 ms** (~35 % headroom; **estimated**, to be measured from 11 isolated primitives on the reference machine before closing).
- **Gentle bends** (all road kinds): one per-link C-arch folded into the DP's lanes via `shift + frac` at 1/32 m (`SUB = 16`), costing **0 extra lands and 0 extra DP steps** while preserving `R ≥ 116 m`, the octagon, tunnel clearances, endpoint agreement, and whole numbers (**proven**; DP feasibility **counted** over 61 740 cases, 0 failures). Farmland straight runs (≤ 1°) drop to **68 m median / 80 m p90** for **+1.59 %** length (**counted**, fresh seeds 71–76).
- **Wider spacing** (`450..1050 m`, `+1/3` place odds, bends and tightened bounds on): passes spacing (`92.0 %` in `450..1350 m`, worst seed `89.1 %`, thirds `27.4 / 39.6 / 25.0 %`) and every tunnel, facet, earthwork, lone and border check on fresh seeds 71–76 (**counted**); main roads broken (`17/192`), plain facet slope (`0.76 %`), and shut villages (`1/218`) fail for the same known reasons as before.
- **Plants & whole-metre floors**: `PLOT_MARGIN` grows from 4 to **12 voxels** (even, ≥ 11 for plants); lone buildings take even sides and even corners, whole-metre floors (`|ground − floor| ≤ 0.50 m`), and `2.0 m` max under-floor (`+2.88 %` lone buildings standing, `2.20 %` place buildings lost, **counted**). `List` exposes read-only accessors and `ListPlace::kind: Option<u8>` so building placement can check walkable door approaches without duplicating map rules.

## What "fits" means
One square is handed out every `P` ticks (`T = 1000/30 = 33.333 ms`), due at `D + K` (`K = 3P`), served by `W` dedicated square workers (`W = 1` today; chunks stay on other workers). Let `S` be the worst-case build time of any square (any seed, any loadable content) and `δ` the dispatch/wake overhead.

For a burst of `n` consecutive worst squares handed out at ticks `0, P, 2P, …, (n − 1)P`, the `n`-th finishes no later than `⌈n / W⌉ · (S + δ)` and is due at `((n − 1)P + K) · T`. The sim never waits iff `⌈n / W⌉ · (S + δ) ≤ ((n − 1)P + K) · T` for every `n ≥ 1` (**proven**):

| Case | Condition | Limit at `W = 1, P = 2, K = 6` | Wait until standing |
|---|---|---|---|
| One square alone (`n = 1`) | `S + δ ≤ K · T` | `200.0 ms` | 23 ticks (`0.77 s`) |
| Unbounded row (`n → ∞`) | **`S + δ ≤ W · P · T`** | **`66.67 ms`** | steady, 0 backlog |
| Eight joiners at once (`n = 32`) | `32(S + δ) ≤ (31P + K) · T` | `70.83 ms` | 110 ticks (`3.67 s`, 40 ticks under `5.0 s` `join_patience_ms`) |

Because a single worst-case row can exceed 32 squares (mobs + moving players), **fitting means `S + δ ≤ 66.67 ms`** (**proven**). At `P = 3, K = 9` (`100 ms`), eight joiners stand at 145 ticks, leaving only 5 ticks of `join_patience_ms` for everything else, so `P = 2, K = 6` is kept.

## Gentle bends

### The rule (one rule for all road kinds)
Stages round down to `STAGE = 64` voxels (`stages = (len / (STAGE * Q)).max(4)`), giving `L_s ∈ [64.0, 70.4]` v for real links (`n ∈ 10..=58`, `STATIONS = 59`, `HELD = 465`). Offsets are stored in `SUB = 16` sub-voxels (`1/32 m`, `lane_sub = LANE * SUB = 256`, `side: [i16; 59]`).

For each link (with canonical `ends[0] < ends[1]` so both ends agree):
1. **Per-link C-arch `bow[0..=n]`** (zero when `bend_reach == 0` or `n < 6`). From `draw(seed, BEND_SALT = 150, [ends[0], ends[1]])`:
   - `sign ∈ {−1, +1}` (1 bit), `mag ∈ 55..=100 %` (no flat near-zero links), `apex ∈ 40..=60 %` (asymmetric peak, never an S-curve).
   - `pad = 2`: `bow[0..=2] = bow[n−2..=n] = 0` so both ends enter and leave straight (compatible with main-road `lean` and `first ∈ −2..=2`). Over the interior `span = n − 4`, `bow[i]` follows a `C¹` piecewise-quadratic bell (`c_arch_frac(u, apex)`, peak `10 000` at `apex`, 0 and slope 0 at both ends), clamped to `±3/4 · line.most(i) · lane_sub`.
   - Amplitude scales quadratically with link length so short links bend gently and long links bend deeply without breaking radius or slope:
     - `raw_amp = (bend_reach * SUB * l_vox / bend_length * l_vox / bend_length) * mag / 100`
     - `amp = min(raw_amp, 192 * SUB, max_slope * span * 18 / 100, max_bend * span^2 / 28)`
2. **Shift + fractional offset (`shift + frac`)**: split `bow[i] = shift[i] · 256 + frac[i]` with `shift[i] = (bow[i] + 128).div_euclid(256)` and `frac[i] ∈ [−128, 128)`. Lane slot `s ∈ −line.most(i)..=line.most(i)` samples the ground and places the road at:
   - `off_of(i, s) = (s * 256 + frac[i]).clamp(-line.most(i) * 256, line.most(i) * 256)`
3. **DP transitions and hard guards**: at station `i`, move `m ∈ −2..=2` is relative to the arch shift (`next_slot = slot + to + (shift[i+1] − shift[i])`, `to = m + turn`, `turn ∈ −1..=1`, `i == 0 ⇒ turn == 0`). Every candidate edge is checked against:
   - slope: `|d1| = |next_off − curr_off| ≤ max_slope = (L_s_q * 21 / 40) / SUB_Q` (`|g'| ≤ 0.525`, `27.7°`)
   - curvature: `|d2| = |next_off − 2·curr_off + prev_off| ≤ max_bend = (L_s_q^2 / (232 * Q)) / SUB_Q` (`R ≥ 116.0 m`)
4. **Stage cost** (whole numbers, one `way` table for all kinds):
   - `STAGE + across·d1²/256² + turn·d2²/256² + steep·rise²/(100·Q²) + bend·|next_slot − shift[i+1]|.min(2)`
   - Capping the arch penalty at 2 lanes keeps `bend` linear and bounded so a road follows its gentle arch in flat farmland yet yields cleanly to hills whenever `steep` dominates.

**New content keys in `way`** (deadvox calibration): `bend_reach = 160` v (`80 m`, range `0..=192`, `0` = straight), `bend_length = 1700` v (`850 m`, range `640..=3764`), `bend = 12` (`0..=MAX_WAY_COST`).

### Ways weighed (recommended: Way 3)
| Way | Price (lands, steps, bytes) | What it looks like & risk |
|---|---|---|
| 1. Slow 2D bend-cost field | `+1` noise/lane (or cached); `+0` steps | Neighbouring roads swing in lockstep; roads crossing field boundaries make unwanted S-wiggles; amplitude hard to bound without fighting corridor walls. |
| 2. C-arch on fixed 8 m lanes (no `frac`) | `0` lands, `0` steps, `0 B` | Quantized to 8 m: gentle arches snap flat for 150–300 m or jump a full 8 m lane in one 32 m stage, creating visible 32 m kinks in farmland. |
| **3. `shift + frac` C-arch (`pad = 2`)** | **`0` lands, `0` steps**, `+59 B` on `LinkRoad` (`[i16; 59]`, more than offset by `MAX_BORES: 4 → 2`) | **Recommended.** Independent per link, smooth at `1/32 m`, never an S-curve on flat ground, yields to hills, zero search-space growth. |

### Proofs checked under bends
- **Tightest radius `≥ 116.0 m` and slope `≤ 27.7°`**: enforced directly on every DP edge by `max_bend` and `max_slope` (**proven**).
- **Octagon containment**: `off_of` clamps to `±line.most(i) · 256` and `L_s ≥ 64` v, so `|off(i)| ≤ min(0.500·x, 0.500·(L − x), 256)` — strictly inside the `0.5278` octagon slant (**proven**).
- **Crossing, nearness, tunnel clearances (`NearLink::off`, `BETWEEN = 6`, `near()` `< 0.1 v`, `MAX_TUNNEL_RISE = 22 %`, `LEAST = 36 v`, `13·rise` rock layer)**: `s ≤ 0.525` and `R ≥ 232 v` hold identically; with `STAGE = 64` round-down (`L_s ≤ 70.4 v` at `n = 10`), tests sit `≤ 9.94 v` apart along the road, so half-spacing `4.97 v + 0.05 v` rounding `< 6 v = BETWEEN` (**proven**). `near()` 3-step error is `≤ 0.050 + 0.045 = 0.095 v < 0.1 v` (**proven**).
- **Endpoint agreement & `lean`**: canonical `ends[0] < ends[1]` hash makes `bow` identical from both ends; `pad = 2` keeps `bow = 0` over the first and last two stages so `first`/`last` main-road leans work unchanged (**proven**).
- **DP reachability**: exhaustive over all `n ∈ 10..=58`, `rem ∈ {0, 63}`, `apex ∈ 40..=60`, `sign ∈ {±1}`, `amp ∈ {50, 75, 100 %}` of cap, `first ∈ −2..=2` (**counted**: `0` failures in `61 740` cases).
- **Arithmetic (`MAX_WAY_COST = 2²⁴`)**: `|d1| ≤ 592 ⇒ d1²/256² ≤ 6`, `|d2| ≤ 336 ⇒ d2²/256² ≤ 2`, `2·bend ≤ 2·MAX_WAY_COST`, still dwarfed by `steep·R²/(100·Q²)` and well inside `FAR = i64::MAX / 4` (**proven**).

### Pictures and bend numbers
Four before/after comparisons (farmland, transition, mountains overhead with elevation contours, plus a 1.5 m car-height road view):
- Folder: `gpc21:/scratch/agent1/dert-scratch/mork/20261225T061343Z-169927d4-map-bends`
- Link: http://10.11.1.21:8765/_/s/gwki7x7o3h

| Bend metric (16.384 km / seed) | Tuning 5–22 | Fresh 71–76 |
|---|---|---|
| Farmland straight run (≤ 1°): median, 90th pct | 68 m, 81 m (`n = 2763`) | 68 m, 80 m (`n = 771`) |
| All roads straight run (≤ 1°): median, 90th pct | 66 m, 81 m | 65 m, 81 m |
| Mean length increase over chord: farmland, all | +1.60 %, +1.75 % | +1.59 %, +1.75 % |
| Tightest radius seen / max slope seen | 116.0 m / 27.7° | 116.0 m / 27.7° |

## How the worst square is brought under 66.67 ms

### Levers weighed (all kept levers are square-independent)
| Lever | Saving (est. `rob1` ms) | Cost in roads | Certainty | Decision |
|---|---|---|---|---|
| 1. `MAX_NEAR_LINKS = 12` + joint 12-link sum (`673` stages, `5 396` tests, `19 149` way lanes) via exact 1D-separable branch-and-bound over all 44 pairs | `~90 ms` | **0** | **proven** | **Take** |
| 2. Tunnel limits: `TRIED = 600 v` (`300 m`, was `500 m`) and `MAX_BORES = 2` (was `4`) → covers `4 600 → 2 650`/link (`115 000 → 31 800` total with lever 1) | `~20 ms` | **0** main roads (`−1/576` tuning, `0/192` fresh vs `1000 v/4 b`) | **proven / counted** | **Take** |
| 3. Tighter bore boxes (`bore_origins = +2` → `NEAR = 80`, `bore_places = +1` → `PLACES = 20, SETTLED = 45`, reserves in `+0` → `≤ 6`) + stage-mid culling (`off(mid) < (CLEAR + 42)·Q`, continuous bound `≤ 21` links/stage) | `~32 ms` | **0** | **proven** | **Take** |
| 4. Bit-exact fast paths: `Cache2x2` (9 grid noise layers × 4 parity slots, cleared per `build`), `cover_ground` (box/`d²` + reuse `near`), `FastNearLink` (precomputed `denom`), `LinkRoad::aabb`, even-corner `lone::ground_at` (`≤ 14` nodes/spot vs `18`) | `~25 ms` | **0** (bit-exact on all 32 `CASES`) | **estimated** (pending `rob1` microbench) | **Take** |
| 5. Mutual exclusion: long links vs many links (folded into lever 1: `673` vs `696` stages, `19 149` vs `19 908` lanes); covers vs ways do not strictly exclude | included in 1 (`0 ms` for cover/way) | **0** | **proven** | **Take (via 1)** |
| 6. Per-square total-work cap giving up roads/tunnels past a budget | large | breaks border agreement between adjacent squares sharing a road | **proven** | **Reject** |
| 7. Split over hand-outs (`0 ms` for a row, rejected) vs **`W = 2` square workers** (doubles budget to `133.3 ms`, `+53 KB` scratch, zero pace/world change) | `2×` budget | **0** | **proven** | **Reserve** if `rob1` microbench fails `W = 1` |
| 8. Slower pace `P = 3, K = 9` (`100 ms` budget) | `+33 ms` budget | leaves only 5 ticks of `join_patience_ms` for 8 joiners | **proven** | **Reject** |

### Why the new geometric bounds hold (**proven**)
- **`MAX_NEAR_LINKS = 12` and joint sums**: exact branch-and-bound over all 44 shaping pairs around `(0, 0)` (eliminating pairs whose places cannot both lie within the octagon/RNG rules, then solving the maximum independent set of compatible pairs weighted by count, stages, and lanes) proves **at most 12 links** can shape a square simultaneously, with **`Σ stages ≤ 673`**, **`Σ tests ≤ 5 396`**, and **`Σ way_lanes ≤ 19 149`** (**counted**, verified by a core test).
- **Bore boxes (`+2`, `+1`, `+0`)**:
  - Every point of a link's road stays `≥ 64 v` inside `Rect::spanning(a, b, 0)` (`MARGIN = 320 v`, corridor `≤ 256 v`). Any place outside `spanning(a, b, 2)` lies `≥ 2·2048 + 320 + 64 = 4 480 v` away; subtracting `MAX_LINK = 3 764 v` and `256 v` corridor leaves `≥ 460 v ≫ CLEAR = 164 v`. So `bore_origins = Rect::spanning(a, b, 2)` (`≤ 7 × 6 = 42` squares, plane triangle-free graph `NEAR ≤ 2·42 − 4 = 80` links) misses nothing (**proven**).
  - Every cover node stays `≤ 28 v` from the road (`≥ 36 v` inside `spanning(a, b, 0)`), whose `±1` neighbours are `Rect::spanning(a, b, 1)` (`≤ 5 × 4 = 20` squares). So `bore_places = Rect::spanning(a, b, 1)` drops `SETTLED` from `77` to **`45`** (**proven**).
  - Any place outside `spanning(a, b, 0)` lies `≥ 64 + 320 = 384 v` from the road (`> MARGIN + FOOTPRINT + BETWEEN = 320 + 30 + 6 = 356 v`). So tunnel reserves need only `Rect::spanning(a, b, 0)` (`≤ 3 × 2 = 6` places) (**proven**).
- **Stage-mid culling (`≤ 21` links/stage)**: a stage's arc length is `≤ 70.4 · √(1 + 0.525²) = 79.52 v`, so every test point in stage `s` lies `≤ 39.76 v < 42 v` from the stage midpoint `point((s << 12) + 2048)`. Testing `nl.off(mid) < (CLEAR + 42) * Q` once per stage (at most `80` `FastNearLink`s) keeps every link that any test in stage `s` can hit. Continuous branch-and-bound over all `[0, 2048]²` (covering every point in a `128 v` cell with `octagon + 126 v ⊇ corridor + 206 v`) proves **at most 21 links** pass per stage (**counted**, verified by a core test).
- **Covers (`2 650` kept, `3 800` looked at per link)**: with `MAX_BORES = 2`, 3 kinds and 2 tries/bore give at most `12` bore tries totalling `≤ 600 v`. Area bound: `(600 + 12 · 6.74) · 62.2 / 16 = 2 647 ≤ 2 650` kept; adding `≤ 282` column exits (`× 2`) and `24` mouth pre-cuts (`× 16`) gives `≤ 3 598 ≤ 3 800` looked at (**proven**).
- **Even-corner `lone::ground_at` (`≤ 14` nodes/spot)**: because `at` and `sides` are even and `NODE = 4`, every corner has `(f, g) ∈ {0, 2}²`: `(0, 0)` reads 1 node, `(2, 0)` and `(0, 2)` read 2, and `(2, 2)` reads 2 because `(b − a)·2 + (c − b)·2 == 2·(c − a)` identically in integers. Middle and door take `≤ 3` each → `4·2 + 3 + 3 = 14` nodes/spot vs `18`, saving `4 096` lone lands and `4 096` `nodes_shaped`, bit-exact (**proven**).

### Rules kept from before (unchanged, **proven**)
- **Octagon and `ROAD_REACH = 127 v`**: a road does nothing (height or depth) at `≥ 127 v`; bank steepens via `R / (R − s)` to meet any land inside `127 v`; place bank steepens past `176 m` to meet any land inside `256 m`.
- **Link tie order**: length squared, then farther square (`x² + z²`, `x`, `z`), then nearer square — terminates everywhere, both ends agree, no triangles, `> 60°` between links, `MAX_LINK = 3 764 v` (`1 882 m`), 16 partners in 24 squares.
- **Tunnels**: whole layer of 2 m rock cells `floor4(h + 12 + 13·rise) + 8` plus 4 m cover, `LEAST = 36 v` (`18 m`), `MAX_TUNNEL_RISE = 22 %`, `MAX_CUT = 54 v` (`27 m`), `TRIED` deducted in 256ths before each test; cover reads one road + 9 places (other corridors are `≥ 158 v > 28 + 127` away).
- **Overlapping level parts**: weighted blend by distance inside each edge; measured on game content, not proven steepness-bounded for arbitrary content.

### Work, for the worst square (**proven / counted**)
`most_asked = [621 places, 388 origins, 45 settled, 22 windows, 43 centres]`, `bores ≤ 24`.

| Land part | Cap | Lands | Est. `rob1` ms |
|---|---|---|---|
| Places | `621 × 25` (`Cache2x2`, reuse `mix`) | 15 525 | 2.9 |
| Ways | joint 12-link cap | 19 149 | 3.8 |
| Cuts | `5 396 tests × 3` | 16 188 | 3.0 |
| Tunnel walls | `5 396 tests × 2` | 10 792 | 2.0 |
| Tunnel cover | `12 links × 2 650` kept | 31 800 | 11.6 |
| Lone buildings | `256 × (1 + 4 × 14)` | 14 592 | 11.2 |
| **Sum** | `108 046`, **rounded up** | **108 100** | **34.5** |

| Other work | Cap | Est. `rob1` ms |
|---|---|---|
| Nodes shaped | `31 800` covers + `256 × 56` lone (`46 136`, rounded) | **46 200** | (in cover & lone) |
| Nodes looked at for covers | `12 × 3 800` (`13 800` rejects) | **45 600** | 1.7 |
| Search steps | `19 149 × 13` (`248 937`, rounded) | **249 000** | 2.0 |
| Links looked through (stage cull) | `673 stages × 80` | **53 840** | 0.8 |
| Tests against links near a tunnel | `5 396 × 21` | **113 316** | 1.8 |
| Tests against reserves | `5 396 × 6` | **32 376** | 0.1 |
| Heights held against land | `5 396 × 3 × 4` | **64 752** | 0.4 |
| Third places for links | `388 × 16 × 24` | **148 992** | 0.9 |
| Main roads | `22 × (60² + 232)` | **84 304** | 0.6 |
| **Total worst square** | | | **~43 ms** (vs `66.67 ms`, **estimated**) |

Even without `Cache2x2`, adding `~14 ms` for uncached lands gives `~57 ms` (still `< 66.67 ms`, **estimated**); `Cache2x2` provides the ~35 % headroom.

### Memory (**proven / measured**)
- **`List`**: `square` (16 B) + `9 × ListPlace` (144 B, `16 B` each with `kind: Option<u8>`) + `12 × LinkRoad` (`5 040 B`, `420 B` each: `side: [i16; 59]`, `height: [i32; 59]`, `bores: [[i32; 2]; 2]`, `aabb: [i16; 4]`) + `256 × LoneBuilding` (`3 072 B`, `12 B` each) + 3 counts (`24 B`) = **`8 296 B`** (cap **`10 240 B`**, down from `19 800 B`). `1 059` lists take **`8.8 MB`** (down from `13.3 / 21 MB`).
- **`Builder` scratch**: drops `NearLinks` (`25 → 12`, `−416 B`), `STATIONS` (`60 → 59`) & `HELD` (`473 → 465`, `−441 B`), `Tunnels::links` (`140×24 → 80×28`, `−1 120 B`), `Tunnels::places` (`42 → 20`, `−352 B`), and adds `stage_links: [[u8; 21]; 58] + [u8; 58]` (`+1 276 B`), `res_places: [u8; 6]` (`+6 B`), and `Cache2x2` (`9 × 4 × 24 B = +864 B`, `[i64; 2]` cell keys so valid at any world coordinate). Total `Builder ≈ 52.7 KB` + `324 B` stack = **`~53.1 KB`** (well under the `61 494 B` cap, zero allocations after start).

## Wider spacing on fresh seeds
Rules tested: `spacing = { least: 900, more: 1200, stretch: 16 }`, deadvox `sizes` `+1/3` (`[166, 90]`, `[193, 47]`, `[92, 8]`, `[111, 9]`, `[40, 0]`), gentle bends, tightened bounds (`12` links, `600 v / 2 bores`), `PLOT_MARGIN = 12`, whole-metre floors. Seeds 23–34 were used up earlier; seeds 65–70 were retired after prototype transcription bugs were found before freezing. **Fresh seeds 71–76** were named in the disproof record beforehand and run once (**counted**):

- **Spacing**: `92.0 %` inside `450..1350 m` (worst seed `89.1 %`; tuning 5–22: `91.0 %`, worst `85.8 %`), `0` under `450 m` (nearest `452 m`), thirds `27.4 / 39.6 / 25.0 %` (tuning `27.5 / 36.8 / 26.7 %`), p10–p90 `608–1295 m` (tuning `606–1325 m`), median `908 m` (tuning `920 m`). All spacing bounds **hold**.
- **Bounds that fail** (same three as on the narrower spacing):
  1. **Main roads broken** (`1 in 16`): `17/192` fresh, `69/576` tuning (`13/96` on 5, 9, 14; `56/480` on the other 15) — bridges absent. All `768/768` pairs remain reachable by detour (`1.25–1.41` median ratio).
  2. **Road facets steeper than plain limit** (`0`): `0.76 %` up to `+0.95 %` fresh (`+1.02 %` tuning) — `0` over `1.06 × limit + 0.5 %` (`10.60 M` fresh, `31.17 M` tuning).
  3. **Villages shut on > 8/16 uphill straight rays** (`0`): `1/218` fresh (seed 76), `2/755` tuning (seed 20) — nothing stops a village landing beside steep ground. Towns: `0/96` fresh, `0/288` tuning.
- **Tunnels & tighter cap**: `30` tunnels fresh (`20.3–178.3 m`, med `50 m`), `130` tuning (`20.4–248.2 m`, med `70 m`). Zero failures across clearance (`0/14 220` fresh), tunnel/mouth facets (`0/9 047`), whole rock-cell layer (`0/4 633`), 4 m cover, room rock, corridor distance (`≥ 82.1 m`), and cold-start. Tightening `1000 v/4 b → 600 v/2 b` broke **0** extra main roads (`0/192` fresh, `−1/576` tuning).
- **Geometry, earthworks, lone**: `0` unjoined, `≤ 1/144` off net fresh (`7/144` tuning), `0` overlaps, `0` fills `> 18.7 m`, `0` cuts `> 18.7 m` past `64 m` (farthest `44 m` fresh / `57 m` tuning) or `> 26.7 m` (max `24.1 m` / `23.6 m`), `0` borders/cold diffs, `0` facets `> 50°`, lone density `17.6–18.3 / km²` fresh (`16.5–19.3` tuning), max door offset `0.50 m`, `0` edge violations `< 11 v`.

## What else needs a square's list

### Plants (`U-ZHQ2VL5S4A7ORC6J-woods-and-rocks`, section 2)
Plants ask for roads, places and lone buildings near a spot, and their clearance can reach across a square's edge.
- **Roads and places need nothing**: a road's octagon still covers every point within `127 v` (including bends and wider spacing, **proven**), and `List` still holds the 9 neighbouring places (`±1` square, reach `256 m`, **proven**).
- **Lone buildings**: `PLOT_MARGIN` grows from `4` to **`12` voxels** (even, `≥ 11 = 8` clearance `+ 3` max large-plant radius). With even corners and inclusive placement `places = (PLOT − 2·PLOT_MARGIN − side) / 2 + 1`, every lone building lies `≥ 12 v` (`6 m`) inside its plot and square, so no plant in an adjacent square can clear against it (**proven**). Even at `MAX_LONE_SIDE = 96 v` (`48 m`), `5` even positions remain along each plot side (`12, 14, 16, 18, 20`).

### Whole-metre floors (`building-kinds/design-after-fixes.md`, section 3)
So every building's blocks sit on the ground's 1 m grid:
- **Lone `sides`** must be **even** voxels (`2..=96` even, refused at load if odd; all four deadvox kinds are already even: `[6, 8], [10, 16], [12, 20], [10, 12]`).
- **Corner `at`** is drawn on even voxels (`PLOT_MARGIN = 12` + `2 · (drawn % places)`).
- **Floor**: whole metre nearest to the ground before the door, `floor = (ground(before_door) + Q).div_euclid(2 * Q) * 2` (in voxels, always even; `|ground − floor| ≤ 0.50 m`, **proven**).
- **Foundation tolerance**: ground at corners and middle at most `OVER_FLOOR = 2` v (`1.0 m`, unchanged) over the floor, and at most **`UNDER_FLOOR = 4` v** (`2.0 m`, was `1.5 m`) under it.
- **Counts** (18 tuning seeds, wider spacing, **counted**):

| Set | Rule | Stood / Tried | Change / Lost | Door offset (p50 / p90 / max) |
|---|---|---|---|---|
| Lone (`8.192 km/seed`) | Old (`m=4`, `0.5 m` fl, `−1.5/+1`) | `21 571` | baseline (`15.7–18.8/km²`) | `0.123 / 0.225 / 0.250 m` |
| Lone (`8.192 km/seed`) | **Proposed (`m=12`, even, `1 m` fl, `−2/+1`)** | **`22 192`** | **`+621 (+2.88 %)`, `16.5–19.3/km²`** | **`0.244 / 0.447 / 0.500 m`** |
| In places (`farm/vill/town`) | Old (`0.5 m` fl, `−1.5/+1`) | `3 144 / 3 189` | `1.41 %` lost | `0.121 / 0.225 / 0.250 m` |
| In places (`farm/vill/town`) | **Proposed (even, `1 m` fl, `−2/+1`)** | **`3 118 / 3 188`** | **`2.20 %` lost** | **`0.242 / 0.445 / 0.500 m`** |

### What `List` must hold for walkable door approaches
Checking that a `0.7 × 1.8 m` body can walk to every door belongs to building placement, not to `List` construction. To let building placement do that without re-implementing map geometry, `List` exposes:
- **`ListPlace::kind: Option<u8>`** (replaces `crossroads: bool`; `ListPlace` stays `16 B`) so placement knows which places are farms/villages/towns vs crossroads.
- **Public read-only accessors** on `List` (`square()`, `places()`, `roads()`, `lone()`, beside `foot()`), `ListPlace` (`at`, `height`, `level_radius`, `kind`), `LinkRoad` (`kind`, `near`, `within`, `bores`, `point`), and `LoneBuilding` (`at`, `floor`, `kind`, `turned`, `door`). From these, placement can interpolate any 2 m facet via `List::foot` and check door approaches against treads, tunnel mouths and place radii using the generator's own functions.

## What content can raise, and what is refused
All prior limits in `core/src/content/worldgen/map/validate.rs` stand, with two additions:
- **`way`**: `bend_reach` in `0..=192` v (`0` = straight), `bend_length` in `640..=3764` v, `bend` in `0..=MAX_WAY_COST` (`2²⁴`).
- **`lone` `sides`**: `2..=96` **and even** (odd sides refused at load by name).
- Fixed in the generator (factors of the bound): `SQUARE = 2048`, `MARGIN = 320`, `STAGE = 64` (round-down), `LANES = 33`, `MAX_NEAR_LINKS = 12`, `TRIED = 600`, `MAX_BORES = 2`, `SPOTS = 4`, `PLOT_MARGIN = 12`, octagon.

## Measuring (on the reference machine, Step 4)
Because the old linear-regression prices were rough (assigning zero to `nodes_shaped`, `reserve_tests` and `third_places`), **the worst square's time is measured from its isolated parts**, not guessed. Written down before the run:

1. **11 isolated microbenchmarks** on the reference machine (`rob1`, release, performance governor, quiet lock, 8-country worst-case map, `Cache2x2` warm/cold as each loop runs it):
   - `t_place` (one `place::drawn`: 20 spot candidates + 1 mix/height + spacing)
   - `t_land_way` (one cached `land` on a lane sweep; worst-case L2 miss mix)
   - `t_land_road` (one cached `land` along a road test sweep, cuts & walls)
   - `t_cover_node` (`road.near()` + `cover_ground` for 1 kept cover node, 9 places)
   - `t_cover_reject` (`road.near()` for 1 rejected strip-boundary node)
   - `t_lone_node` (`foot` with 12 roads + 9 places + `Cache2x2`, 1 lone facet node)
   - `t_dp_step` (one bent-road DP transition with `max_slope`/`max_bend` guards)
   - `t_near_link` (one `FastNearLink::off` call) + `t_reserve` (one box/`d²` reserve test)
   - `t_height_pass` (one `heights_held` pass step)
   - `t_links_mains` (worst-case `third_places` + `main_road_work` + `octagon` batch)
   - `t_dispatch` (queue hand-out + worker wake + completion signal overhead `δ`)
2. **Assembled worst-square time**:
   `T_worst = 621·t_place + 19 149·t_land_way + 26 980·t_land_road + 31 800·t_cover_node + 13 800·t_cover_reject + 14 336·t_lone_node + 256·t_land_road + 249 000·t_dp_step + 167 156·t_near_link + 32 376·t_reserve + 64 752·t_height_pass + t_links_mains + t_dispatch`.
3. **Full pace run** (`P = 2, K = 6`, 1 square worker + 1 chunk worker at 8-joiner rate) over the refreshed 32 slowest `CASES` (re-searched under the new rules), holding each case's 15 counts against `Case::rows` outside the timed span.
4. **Disproved if any of three fails** on a non-void run:
   - `T_worst > 66.67 ms` (bound does not fit `P = 2, W = 1` — then evaluate `W = 2` square workers, `133.3 ms` budget);
   - any of the 32 slowest real squares has `actual_time > 1.10 · Σ(count_k · t_k)` (unaccounted overhead invalidates the additive model);
   - any real square takes `> 66.67 ms` alone, finishes `> 200 ms` after hand-out, or triggers an overrun.

## Not proven
- **Actual `rob1` time of `T_worst`**: `~43 ms` is **estimated** by scaling local ratios to `rob1`'s measured `326 ns/land`; proven only once Step 4 runs the 11 microbenchmarks on `rob1`.
- **Steepness of road banks and overlapping level parts** in arbitrary content steeper than deadvox's (`19 / 403 208` nodes seen on game content).
- **Nearest point far out (`> 30.83 v`) for lone buildings**: measured (`≤ 0.08 v` error up to `127 v`), not analytically proven.
- **That 12 links or `108 100` lands can actually be realized simultaneously** on a real seed (only upper bounds are proven; real squares stay far below).
- **Feel of gentle bends in live play** (seen in overhead & car-height renders; owner judges in play).
