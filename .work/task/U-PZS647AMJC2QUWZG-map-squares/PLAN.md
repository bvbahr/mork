# Plan: task/map-squares (bends, wider spacing, tighter bound, plants & floors)

Steps 1–6 of the first plan are built, measured and reviewed on `task/map-squares`. `DESIGN.md` and `PROOFS.md` hold the updated rules from the owner's 2026-12-24 map walk and the design-review fixes. Each step below is one brief and one review, leaves the branch whole, keeps total added suite time within **3 s**, and states the exact caps that hold at that step.

## Cut anew on 2026-12-25
The design had its one round of fixes, and the check of them (`/opt/coding/share/mork/map-squares/bends/fixes-check.md`) left four findings open that matter much and four that matter less. They are of one kind: a cap or a price was argued on paper, or counted on a copy of the generator, and the copy was not the generator. So **no cap is taken from paper any more.** It is a test of the core over the generator's own code, in the step that needs it, and it is reviewed there with that step. What a step cannot prove keeps the looser cap that is proven. Where `DESIGN.md` or `PROOFS.md` calls one of the open points proven, it is a claim until its step's test stands.

The order changes too: what is most likely to fail is a worst square's time, so it is measured first, on the generator as it is.

| Step | What it closes of the check |
|---|---|
| 0. Merge main (**Built**) | Merged `origin/main`, held all map content structs to named fields + test, rebuilt content; pinned hashes unchanged |
| 0b. A count of every loop, and the worst batch over the generator's own calls, measured early on the reference machine (**Built** and measured; its check's points mended in 1a) | 1, 2: zero-cost `const COUNT: bool` 56-field `Counts` + mended `PROOFS.md` §1 (24 rows, 15 616-square probe); real-squares `worst_batch` (`STEP_3` and `STEP_3_SIMPLE`, `W = 1` plan and `W = 2` reserve) + chunk-only control + suite test |
| 1a. Speedups that change no bit (**Built** and measured) | Mended batch; 4 kept bit-exact speedups + cap-priced `lone_near` (`184 320` full projections, `cb867164e`); both `STEP_3` (`43.29 ms`) and `STEP_3_SIMPLE` (`48.82 ms`) fit `66.67 ms` on `W = 1` on the reference machine, so only `MAX_NEAR_LINKS = 12` is needed for time |
| 1a′. The proofs that are then still needed (**next**) | 2 (`MAX_NEAR_LINKS = 12`; joint sums, `S_cull ≤ 20`, and the cover bound are not forced by time since `STEP_3_SIMPLE` fits) |
| 1b. Tunnel limits | 3 (or 4,600 kept a link), 7, the 576 bytes of the room's scan |
| 2. Bends and wider spacing | 8 (with lost and gained roads by pair), the cost's assertion |
| 3. Plants, floors, one list | the work of `accept`: the bound is for the map's own choice alone, and placing buildings counts its own |
| 4. The last batch and the pace | 1, on the finished rules |

**0b, in full.** `Counts` gets every loop `PROOFS.md` section 1 lists and does not count today, and what the check's point 2 adds: marking predecessors, making boxes, loading places, `Walk::test`, growing a run, the strip's real columns, `floor_of`. The batch then calls the generator's own functions, over and over, until each count stands at a row of targets handed to it, on cold caches, sent through a real queue beside a worker that makes six chunks a tick. The targets are a table of the test's, so that the same batch runs at the counts of today and at those a later step is to have. No price is scaled from another machine or taken from a copy. It is an early look at the risk: a later step's own code is not in it, and it says which.

It is worth knowing early because of what follows. The earlier `48–62 ms` figure in `DESIGN.md` was a reckoning that the reference machine did not bear out (the first `rob1` run hit `123.7 ms` median / `144.3 ms` slowest on a hand-built batch that priced impossible geometry). One worker (`66.67 ms`) stays the plan and two workers (`133.33 ms`, measured in the bench only — nothing built outside the bench) the reserve; which is built goes to the owner with both reference-machine figures. If the simpler-proofs table (`STEP_3_SIMPLE`) fits the chosen limit, three of the harder proofs (joint sums, culling by stage to 20, the cover's bound) need not be built.

**What it said** (rob1, 2026-12-25, at d42da5e34; `early-batch/rob1-fixes.txt` in the share's `mork/map-squares/`), at the slowest of 160 cold runs:

| Table | One worker, of 66.67 ms | Two workers, of 133.33 ms |
|---|---|---|
| step 3 | 120.90 (median 111.70) | 153.23 (median 118.75) |
| step 3, simple proofs | 122.73 (median 121.04) | 160.11 (median 129.47) |

That is the generator as it is, at the counts a later step is to have, and without any of the speedups. The check of the batch (`early-batch/fixes-check.md` there) left three points open. They move the sum by 4 ms at most, so the verdict stands: the generator is too slow by nearly half. They would matter to a batch that fits, so 1a mends them first. The proofs lower counts, and at these counts it is the price of each call that is too high: a land costs 405 ns by itself, of which much is square roots and divisions, and a node of a cover works out the same nearest point twice. So the speedups come first and alone, and the second worker or the pace goes to the owner only with the figures of what would be built.

**What Step 1a said** (rob1, 2026-12-25, at `cb867164e`, cap-priced `lone_near` batch; `early-batch/rob1-speedups-cb867164e.txt`), median / p99 / slowest of 160 cold runs, `0` late chunks, `0` delayed flushes, one land `151 ns`:

| Table | One worker, of 66.67 ms | Two workers, of 133.33 ms |
|---|---|---|
| step 3 | 40.62 / 43.17 / 43.29 | 41.06 / 44.65 / 59.94 |
| step 3, simple proofs | 48.17 / 48.61 / 48.82 | 48.82 / 49.46 / 57.22 |

Per-commit `step 3 (W = 1)` median / slowest on the reference machine: `d42da5e34` `111.70 / 120.90` → `b3e16844c` `68.91 / 75.53` → `c711ab296` `55.09 / 60.03` → `6339ba157` `31.67 / 33.56` (`d292b86b6` `31.16 / 33.80`, `-0.51 ms < 1 ms`, reverted in `e09753a8f`) → `f6d58c304` `33.29 / 35.22` → `cb867164e` `40.62 / 43.29` (pricing all `184 320` `lone_near` calls as full projections, `+8.30 ms` CPU). Under the §7 pace model (`A = 66.67 ms`, per-square deadline `K·T = 200.0 ms`), at `48.82 ms` ordinary time a single `+38 ms` stray slow run (`86.82 ms`) exceeds `66.67 ms` but stays on time and clears after `2` ordinary squares; consecutive `+38 ms` strays stay on time through the `6`th (`187.59 ms`), the `7`th is first late (`207.74 ms`), and recovery takes `8` ordinary squares (`PROOFS.md` §1; `160` cold runs are a measurement, not a guarantee). One worker holds for **both** tables as measured, so Step 1a′ needs only the `12`-link proof for the time bound (the three harder proofs need not be built unless wanted).

**What the check of 1a left open** (`early-batch/speedups-fixes-check.md`). The generator's own code is sound and 1a closes on it. Three gaps are in what the figures prove, and each goes to the step that settles it:

- The batch pays for each look at a road by a lone building up to the nearest point, not for what follows when the look succeeds (`apply_road`, `within` with `abreast`), and it asks 7,360 calls 24 times over, sorted by road, which is kind to caches and branches. The looks paid for so far cost 8.3 ms. If the rest of the path cost as much again, the simple table would stand near 57.6 ms, so 1a′ goes on; that is a reckoning. → **Step 4** sends the whole successful path, in mixed order, and its run is what decides.
- The floor under the remembered corners' hits is a reckoning, not a proof (`PROOFS.md` section 1). At most half a millisecond hangs on it. → **Step 4** prints the batch's own misses, and pays for the gap.
- No test holds the stage mask at its own rounded limit; a wrong comparison there costs time, never a changed world. → **1a′**, which touches the mask.

## Steps
The steps as the design had them. Where the section above says otherwise, it holds.

0. **Merge `main` into `task/map-squares`** (**Built**).
   - Merged `origin/main` (resolving `core/src/content/worldgen.rs` and `core/src/content/worldgen/validate.rs`), enforced named-field deserialization for every map content struct (`content::named::tests::every_struct_of_the_map_is_refused_as_a_list`), and rebuilt content (`scripts/content.sh`).
   - Caps unchanged (`251 000` lands, `25` links, `1000 v / 4 bores`); all pinned hashes and `CASES[..3]` rows unchanged.

0b. **Count every loop and build the worst batch over the generator's own calls** (**Built** and measured; batch check's points mended in 1a).
   - Audited `Builder::build` through `country`/`noise` into `PROOFS.md` §1 (24 rows, marking the `25`-land place figure as a conservative charge of `17` lands + `4` countries + `1` room noise, reconciling `bore_grow_steps` and `lone_floor_points`, and recording `0` cap violations across `15 616` real-square runs), parameterized internal map functions on `const COUNT: bool` (`COUNT = false` in normal builds, zero runtime cost), expanded `Counts` to 56 fields separating `plots` and `lone_node_lands` (`lone_lands = plots + lone_node_lands`), and verified `build == build_uncounted` with zero allocations.
   - Rebuilt `core/src/world/map/worst_batch.rs` and `server/tests/world/map_squares.rs::worst_batch` (`--ignored --exact map_squares::worst_batch`) around real squares of lawful validated 8-country `blend = 1024` + active `start`-fade maps (zero hand-built or moved geometry), dropping Today's table and halving, and running `STEP_3` (`108 265` lands) and `STEP_3_SIMPLE` (`111 921` lands) within `+10 %` of target lands. Cheap non-land shortfalls (`third_places`, `window_scans`, `centre_scans`, `mouth_checks`, and `link_tests` in `STEP_3_SIMPLE`) are made up on distinct captured real arguments via `black_box` with verified zero growth on other rows and separate phase/make-up CPU profiles; rows that cannot be isolated without restructuring the generator are reported with their shortfall. Measures both one worker (`W = 1`, `66.67 ms` plan) and two workers (`W = 2`, `133.33 ms` reserve, hand-out every `66.67 ms`, each with its own builder and `32 MiB` cold store) beside 6 chunks/tick with exact overlapping tick attribution and a matched chunk-only control. Exhaustive map struct destructuring added to `every_struct_of_the_map_is_refused_as_a_list`.

1a. **Speedups that change no bit of the world, and no cap** (**Built** and measured).
   - Mended the batch (`d4ce1ab89`: deduplicated real-call capture for `mouth_checks`/`link_tests`, `black_box` after survey tunnel loads, `NOT KNOWN` on control late ticks, flush-delay vs overrun split + `W = 2` no-flush warm control, 3-whole-lays CPU split, two probe passes in `PROOFS.md`).
   - Landed four bit-exact speedups, each in its own commit: `a12305026` (`NoiseCache` cell corners, exact `f64::sqrt` `isqrt`/`isqrt_small`, Barrett `Recip`, caller field & tread skipping), `b3e16844c` (`foot_with_near` cover hand-off + precomputed `LinkRoad` divisors, `i16` `axis`/`floor`), `c711ab296` (`LinkRoad::aabb` & squared-distance place cull), `6339ba157` (lazy `Tunnels::stage_mask` `[u64; 3]` with `CLEAR*Q + half_arc + 4*Q`, `off_at_least`, squared-distance reserve cull). Reverted `d292b86b6` (`measure_mode` prev-speed reuse, `-0.51 ms < 1 ms` on the reference machine) in `e09753a8f`. Hardened the batch in `f6d58c304` and closed the review fixes in `cb867164e` (cap-priced `184 320` full-projection `lone_near` calls on both tables, combined `walls, bores & covers` split), independent `tunnel.rs` boundary tests, and single-pass `LinkRoad::with_line` in `route.rs`.
   - All three pinned hashes and caps unchanged; `List = 12 344 B <= 12 560`, `Builder + 324 = 57 476 B <= 61 494`, `0` allocs; 5 plain-reference equivalence tests (`0.20 s` solo).
   - *Verdict (rob1, 2026-12-25, `cb867164e`):* **FITS** on one worker (`66.67 ms`) for both `step 3` (`43.29 ms` slowest) and `step 3, simple proofs` (`48.82 ms` slowest, `48.17 ms` median), with `0` late chunks.

1a′. **The proofs that are then still needed (no change of the world)** (**next**). Twelve links near a square is needed whatever comes out, since both tables stand on it. Because `step 3, simple proofs` already fits `66.67 ms` on one worker (`48.17 ms` median, `48.82 ms` slowest), the joint sums, `S_cull ≤ 20`, and the cover's bound are no longer forced by time.
   - **Certificates (before shrinking `NearLinks`):** keep the existing `PARTNERS` (16) and `MAX_LINK ≤ 3 764` assertions, add the exact 44-pair / 312-exclusion / weighted branch-and-bound test proving `MAX_NEAR_LINKS = 12` and round-nearest joint maxima (`676` stages, `5 420` tests, `19 248` way lanes), add the exact 8-gon `off_envelope` stage-mid culling test proving `S_cull ≤ 20` (`PROOFS.md` §4 — must hold for the rounded `half_arc` computed by `measure_mode` in `CLEAR*Q + half_arc + 4*Q`, not a fixed `206*Q`), and update `most_asked` (`[621, 388, 45, 22, 43]`, `survey.spot` pattern).
   - Shrink `MAX_NEAR_LINKS` (`25 → 12`), tighten `bore_origins` (`+2`, `NEAR = 80`), `bore_places` (`+1`, `PLACES = 20`, `SETTLED = 45`) and reserves (`+0`, `≤ 6`). Keep `TRIED = 1000`, `MAX_BORES = 4`, `STATIONS = 60`, `HELD = 473`, and `PLOT_MARGIN = 4`.
   - Separate `Counts::plots` (plot-country reads, `≤ 256`) from `Counts::lone_facet_lands` (`≤ 18 432` here) in `Counts`/`Case::rows`, and update `CASES[..3]` link/reserve/stage-cull rows for the new counters (pinned world hashes MUST stay identical!).
   - **Step 1a′ caps:** **`135 800`** lands (`135 761`: `55 200` covers, `18 688` lone), `73 700` `nodes_shaped`, `78 000` `nodes_looked`, `250 300` `search_steps`, `54 080` `links_looked`, `108 400` `link_tests`, `32 520` `reserve_tests`, `48 780` `heights_held`, `48` bores, `size_of::<List>() = 7 816 ≤ 10 240`, `Builder + 324 ≤ 61 494`.
   - Tests, about `1.5 s` (replaces the old `1 s` link-bound test): the two geometric certificates, bit-exact equivalence of `List` and `foot()` against the unoptimized rules on existing pinned squares and `CASES[..3]` (plus direct test that stage-mid culling visits the same near links as brute force).

1b. **Lower tunnel limits and explicit bore checks (intentional world change).**
   - Lower `TRIED` (`1000 → 600` v) and `MAX_BORES` (`4 → 2`); add Finding 7's explicit acceptance checks in `bore_of`: `lower_bore_length ≥ 36·Q` and `has_room_cell` (`6 × 6` lattice scan around bore midpoint, `≤ 36` `near` calls, `0` lands, growing `short` by at most `+2` eighth-stages).
   - Refresh pinned hashes (`the_map_is_pinned_across_builds`), `CASES[..3]` rows, and any shifted `SET` square in `tests/tunnels.rs`.
   - **Step 1b caps:** **`112 400`** lands (`112 361`: `31 800` covers, `18 688` lone), `50 300` `nodes_shaped`, `45 600` `nodes_looked`, **`24`** bores, `size_of::<List>() ≤ 10 240`, `Builder + 324 ≤ 61 494` (other caps unchanged from Step 1a).
   - Tests, about `0.3 s`: `covers`/`strip` cap test (`cols ≤ 334`, `kept ≤ 2 650`, `looked ≤ 3 800` across extreme curved tries), `lower_bore_length` + `has_room_cell` regression test on synthetic `27.7°` `36 v` bores, and `road.near()` extreme-slope/phase/mouth error check (`|along| < 0.10 v`, `|away| < 0.05 v`).

2. **Gentle bends (with chord-grade yield) and wider-spacing content.**
   - Keep `STAGE = 64` round-nearest (`STATIONS = 60`, `HELD = 473`), switch `LinkRoad::side` to `[i16; 60]` (`SUB = 16`), store `bow/shift/frac/slot_at` inside `Routing` (`0` added stack bytes), implement `chord_max_grade_pm` (`7` chord `land` reads, `80..150 ‰` linear yield), Way 3 `shift + frac` C-arch (`pad = 2`), DP `max_slope`/`max_bend` guards, linear-capped `eff_bend` cost, and `best_cost < FAR / 2` terminal check before reading `from`.
   - Add `bend_reach` (`0..=192`), `bend_length` (`640..=3764`), and `bend` (`0..=MAX_WAY_COST`) to `WayContent`/`WayCosts`, identity hashing, and `validate.rs`.
   - Update `costliest::plain()` / `COUNTRIES` / `Content::PLAIN` to wider spacing (`least = 900, more = 1200, stretch = 16`, `+1/3` place odds, `bend_reach = 160, bend_length = 1700, bend = 12`) and refresh pinned hashes, `CASES[..3]` rows, and `tests/tunnels.rs::SET`.
   - **Step 2 caps:** **`112 500`** lands (`112 445`: `+84` chord-grade lands), all other caps unchanged from Step 1b.
   - Tests, about `0.5 s`: refused validation for `bend_reach`/`bend_length`/`bend`; `bend_reach = 0` matches the no-arch rule (NOT demanding straight roads on hills); endpoint symmetry; `R ≥ 116 m`, slope `≤ 27.7°`, octagon containment; DP reachability test (fast subset in suite; exhaustive `25 349 140`-case certificate archived in `count-cert-dp-reach.txt` and runnable `--ignored`); updated tunnel-strip & over-tunnel tests for `[i16; 60]`.

3. **Plants margin, whole-metre floors, and `LoneSelector` single-list handoff.**
   - Grow `PLOT_MARGIN` (`4 → 12`), enforce even `lone.sides` (`2..=96` even) in `validate.rs`, draw even `at` inclusively (`places = (PLOT − 2·PLOT_MARGIN − side) / 2 + 1`), round `floor` to whole metres (`(g + Q).div_euclid(2*Q) * 2`), raise `UNDER_FLOOR` (`3 → 4`), and add bit-exact even-corner `ground_at` (`≤ 14` nodes/spot).
   - Replace `ListPlace::crossroads: bool` with `kind: Option<u8>` (`16 B`), update `LoneBuilding` (`12 B`: `at`, `floor`, `kind`, `spot`, `variant: u16`), add `LoneSelector` (`variant` + `accept(&list, candidate)`) and `Builder::build_with(..., selector)` (with `Builder::build` passing the map-only default selector), and expose public read-only accessors on `List`, `ListPlace`, `LinkRoad`, `LoneBuilding`.
   - Refresh pinned hashes and `CASES[..3]` rows.
   - **Step 3 caps (final):** **`108 400`** lands (`108 349`: `256` plot-country + `14 336` lone facet nodes), **`46 200`** `nodes_shaped`, `45 600` `nodes_looked`, `size_of::<List>() = 8 344 ≤ 10 240`, `Builder + 324 ≤ 61 494`.
   - Tests, about `0.4 s`: odd `lone.sides` refused; even `at`/`floor`, `|ground(door) − floor| ≤ 0.50 m`, `[-2.0, +1.0] m`, `≥ 12 v` plot/square edge margin; even-corner `ground_at` (`≤ 14` nodes/spot, bit-exact vs 3-node facet); **single-list retry test** with a selector rejecting `spot == 0` proving `list.lone()` advances to `spot 1..3` with matching `floor`/`variant`/`at` without two lists.

4. **Reference-machine assembled maximum-work batch and real-queue pace run (`DESIGN.md`, "Measuring").**
   - Re-search `costliest::CASES` (32 slowest under Step 3 rules on `rob1`).
   - Add the **assembled maximum-work batch** harness (`--ignored`) driving the generator's own functions to every cap in `PROOFS.md` §1 (`32 MiB` cold flush, adversarial 8-country `blend = 1024` + `start`-fade map, real `mpsc` queue with `δ` inside, concurrent 6-chunk/tick worker, `160` cold runs), with the lone buildings' looks run down the whole successful path in mixed order and the corner cache's own misses printed and paid for up to their bound (the two gaps 1a's check left), and update `server/tests/world/map_squares.rs` to dispatch through the real worker queue and fail on `chunk.behind > 0`.
   - Run both gates on quiet `rob1` (performance governor, lock, release). Disproved if slowest batch wall time `> 66.67 ms`, `chunk.behind > 0`, any real case `> 66.67 ms` / finish `> 200 ms` / overrun / cap exceeded. If Gate 1 fails `W = 1`, run the `W = 2` two-worker contention measurement against `133.33 ms` and report before merging.
   - Tests, about `0.2 s` in suite (first 3 refreshed `CASES` held against Step 3 `CAPS` and `Case::rows`; full 160-run batch + 32-case pace run by hand on `rob1`).

**What the slice still owes:** one dedicated square worker (`W = 1`, or `W = 2` if Step 4 triggers the reserve) beside chunk workers, giving joiners six chunks a tick, and the slice's 8-joiner server gate.

## Verification
- *Bound*: Step 1a′'s certificates (`12` links, `676` stages, `19 248` lanes, `20` stage links, `most_asked`), Step 1b's cover/bore/near checks, and `under_caps` at every step (`135 800 → 112 400 → 112 500 → 108 400` lands, `10 240 B` list, `61 494 B` scratch, `0` allocs).
- *Bends*: Step 2's radius/slope/octagon/symmetry/no-arch/DP tests; flat-farmland look unchanged from approved stills.
- *Content*: one refused load test per new key (`bend_reach`, `bend_length`, `bend`, odd `lone.sides`).
- *Plants & floors*: Step 3's `tests/lone.rs` checks (`≥ 12 v` margin, even `at`/`floor`, `[-2.0, +1.0] m`, `≤ 0.50 m` door, `≤ 14` nodes/spot, reject-`spot=0` single-list handoff).
- *Time*: Step 4's `160`-run assembled maximum-work batch (`max_wall ≤ 66.67 ms`, `chunk.behind == 0`) and real-queue pace run on quiet `rob1`.
- *Same everywhere*: pinned hashes near start, at world's end, and in hills, checked in debug and release on Linux and Windows by CI.
