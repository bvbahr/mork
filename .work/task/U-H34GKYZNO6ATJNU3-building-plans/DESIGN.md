# Building Plans — Format, Expansion, Checks, Ways Through, Counts and Room (`task/building-plans`)

## What would show that the format is wrong

1. Any of the five buildings (`hut`, `house`, `barn`, `shop`, `block`) requires a special case in code.
2. Two readers produce different voxels from the same `(plan, seed, turn)`.
3. Stretching, mirroring or quarter-turning breaks a stair, ladder, door, window or loft that was valid before.
4. A mod's faulty plan passes load and breaks in the world.
5. *(Added)* A shared plan leaks server-only loot (`worth`, `D-FM5HROUS7T3JWQNK`) or uses serde tags forbidden by `core/src/content/named.rs`.
6. *(Added)* Any of the five creates an unassailable safe house against ordinary zombies under `task/walls-that-hold` (2026-12-25) without an owner call.

## 1. The format (`buildings.json`, peer-shared)

One compiled JSON file emitted from TypeScript (`gpc21:/opt/coding/share/mork/building-plans/types.ts`, `buildings.ts`, `buildings.json`). `tools/content/src/lib.rs` writes pretty-printed JSON (`serde_json::to_string_pretty(&value)? + "\n"`), which `SharedContent::load` packs verbatim with a 4-byte length prefix per file:

- `buildings.json`: **35,114 B** pretty (*counted*; 16,042 B compact-equiv).
- Full 8-file `SharedContent` payload (*counted*, including 32 B of length headers): **44,266 B** on this branch (`base` 7 files = 9,120 B) and **49,340 B** with `task/playable-ground`'s `worldgen.map` (`base` 7 files = 14,194 B) — both under the **65,536 B** quarter-cap (`MAX_SHARED_CONTENT_BYTES = 262,144 B`).

It carries `SharedFile`, `Structural`, and `Identified` in `core/src/content/buildings.rs` (wired into both `STRUCTURAL_SOURCES` in `core/src/identity.rs` and `PROTOCOL_SOURCES` in `core/src/protocol.rs`); loot (`worth`) stays server-local (`server.json`, `D-FM5HROUS7T3JWQNK`).

- **Strict `named.rs` schema**: every struct uses `#[serde(deny_unknown_fields)]`; every sum type uses Rust's externally tagged enum JSON (`"pz"`, `{"column":…}`, `{"door":…}`, `{"gate":…}`, `{"stair":…}`, `{"ladder":…}`, `{"flat":…}`, `{"pitched":…}`) — zero `flatten` or `untagged`.
- **Keyed maps everywhere (`D-KXNRJ3JUHPPXMNEZ`)**: `plans` (`<pack>:<name>`), `stretches`, `letters`, `storeys`, `layouts`, `looks`, and `loft_windows` are keyed objects so `content/lib/overlay.ts` (`change` / `added`) patches one look, role block, weight, or storey without copying a plan.
- **Stretch band bound**: `MAX_STRETCH_BANDS_PER_AXIS = 2` is declared in both the format (`types.ts`, `core/src/content/buildings.rs`) and compiled placement (`[_; 2]` per axis); a third band on either axis is refused at load.
- **Letters**: single printable ASCII keys mapping to one vertical column over `0..storey_height`:
  - `column`: sorted non-overlapping vertical `bands: [{from, to, role}]`; uncovered `dy` is air.
  - `door`: even `height >= 4`, perpendicular `open_toward` and `hinge_toward` (`Dir`), `role`, and `above` bands. **In the first playable version every doorway stands open (emits air in `0..height`)** while operable doors stay a unit of their own (`slice/doors`); the reserved 180° flush open-leaf slot (`L0, L1` against solid backing `W0, W1`) is still checked now so doorways are ready when `slice/doors` lands.
  - `gate`: explicit doorless exterior opening (`height`, `above`), separating Barn gates from accidental perimeter holes.
  - `stair`: `rise` (`1..storey_height-1`), `ascend: Dir`, `role`; fills `0..rise` solid.
  - `ladder`: `facing: Dir` (toward wall), `role` (resolving to a `shape: 'ladder'` block).
- **Bulkheads reuse storeys**: a flat roof's `bulkhead: {x, z, storey}` references a small `StoreyDef` in `plan.storeys` anchored on `top_y`, sharing one grammar and validator.
- **Pitched roofs — stepped first, slanted later (`roof-shape` alignment)**: a plan names only `ridge_along`, integer `rise`/`run`, `overhang`, `roof_role`, `gable_role`, `eave_role`, `accessible`, and `loft_windows`. At eave overhang tip `k = -overhang`, the lowest course stands at `top_y` (`h(k) = top_y + ((k + overhang) * rise) / run`), strictly above all storey openings. The first playable version builds pitched roofs in **steps of ordinary blocks**; slanted blocks are laid 1 voxel over the same steps later, in work of their own. Because the roof trial (`/opt/coding/share/mork/roof-shape/report.md`, `06-far-offset.png`) showed that a slanted roof half a metre off the 1 m (`2×2×2`) coarse grid drops every 1 m slope cell back to cubes, the lowest course of every pitched roof must stand at an **even height in the world** (`(oy + lowest_course_y) % 2 == 0`) for every plan, storey count and turn, and for 45° (`1:1`) roofs an odd `overhang` (`overhang = 1` on Hut, House, Barn) aligns every interior and ridge 1 m coarse cell with `Cell::detect_slope` when slants are laid over the steps later.
- **Modding**: a mod adds a plan with `added(plan)` under `<mod>:<name>`, overrides any look/weight/block with `change(...)`, and defines custom blocks in `blocks.json` referenced by role names without touching Rust.

## 2. Deterministic expansion & world placement (integer-only)

Pure `i32`/`u64` arithmetic via SplitMix64 (`mix64`) over `BTreeMap` ASCII key order (inheriting `core/src/world`'s `#![deny(clippy::float_arithmetic)]` — bit-for-bit identical across machines):

1. **Variant picked before placement**: `CompiledLibrary::pick_variant(plan_idx, seed, turn_override)` resolves layout, look, stretches (`<= 2` bands/axis), mirror, turn, turned footprint `(out_w, out_d)`, `overhang`, and **real exterior entrance coordinates** (every ground-storey exterior door and gate) *before* choosing a plot spot.
   - Weighted layout/look draws use `mix64(seed ^ SALT_LAYOUT)` and `mix64(seed ^ SALT_LOOK)` over sorted keys.
   - Stretch repeats use `r = min + mix64(seed ^ SALT_STRETCH ^ i) % (max - min + 1)` → `(W', D')`.
   - `mirror_x = allow_mirror && (mix64(seed ^ SALT_MIRROR) & 1) == 1`; `turn = turn_override.unwrap_or((mix64(seed ^ SALT_TURN) & 3) as u8)`. All five plans face `+z` at `turn = 0`.
2. **Even origin, walking floor above slab, and square containment**: world origin `(ox, oy, oz)` is **even** on all three axes (`oy` is the ground walking floor, **one voxel above the slab** at `oy - 1`), so `oy + top_y` (the lowest course of every pitched roof) is even too. Every building — including its roof overhang (`-overhang..+overhang`) and exterior door approach/landing — lies **wholly inside its owning map square** (`[sq_min..sq_max)`) so independent square builds never clip a neighbour's eaves or entrance.
3. **Coordinate inverse**: for local `(lx, ly, lz)`, apply inverse quarter-turn (exact for negative overhang coords: `t=1: (W'-1-rz, rx)`, `t=2: (W'-1-rx, D'-1-rz)`, `t=3: (rz, D'-1-rx)`), inverse mirror (`W'-1-mx`), then O(1) un-stretch `(sx, sz) -> (bx, bz)`.
4. **Per-voxel ground override (no whole-column mask)**: `sample_voxel(pb, wx, wy, wz, col_ground) -> Option<MorkBlockId>` partitions vertically:
   - `ly < 0` → `Some(slab)` on `-slab.depth..0`, `Some(foundation)` down to `col_ground` (capped at `foundation.max_depth`), and `None` below natural ground so subterranean earth stays untouched.
   - `0 <= ly < top_y` → `Some(block)` for built blocks and `Some(AIR)` for cleared interior/approach air (rotating ladder `facing` via `turn(mirror(f))`).
   - `ly >= top_y` → `Some(block)` for flat bulkhead/parapet or pitched roof shell (`roof_low(k)..=h(k)`), eave plate (`k == 0`), gable wall and `loft_windows`; `Some(AIR)` for cleared loft/flat-roof cavity inside the envelope; `None` strictly above the roof and outside the footprint/overhang.
   - `ground.rs` encodes every `Some(block)` as `Voxel::new(block, RampMode::Off)` (decoded via `voxel_mark` to `Mark::Whole` for solid blocks and `Mark::Nothing` for cleared `AIR` and non-solid ladders), and leaves `None` untouched as natural faceted ground. `generate_map_chunk`, `map_voxel_at`/`map_block_at`, and `map_column_top` all query the same function so chunk, point, and column-top reads agree bit-for-bit, including on slopes.

## 3. Load checks across every seed variant (C01–C09)

All **176** seed-selectable variants across the five plans (*counted*: Hut 8, House 96, Barn 8, Shop 16, Block 48) are checked at load. Every refusal formats `[code] <plan> (<variant>) @ <spot>: <reason>`. The unoptimized string/BTreeSet prototype validates all 176 variants in **211.2 ms** *measured* (`gpc21`, `--release`). Because the suite runs near the **158 s** budget with **632** `mork-server` test processes each loading `SharedContent` (*counted*), product code validates over compiled `u8` grids + flat visited arrays (compile itself takes **66.4 µs** *measured*) and deduplicates lattice-isometric turns/solid-equivalent looks for C08 BFS (**10** unique layouts *counted*), targeting **< 2 ms** per load (*guessed*). In line with repo rules (`AGENTS.md`, `scripts/wall-check.sh`), tests never assert an upper bound on wall time; validation time is printed and judged in the measured run (`Before main`), while all **20** deterministic rejection fixtures (N01–N17 verified in the prototype, N18–N20 added in Commit 3) stay in the suite.

| Check | Rule & play protection | Single-fault bad examples (N01–N17 caught in prototype *counted*; N18–N20 in Commit 3) |
|---|---|---|
| C01 | Capacities (`plans`, `storeys`, `layouts`, `looks`, `letters`, `max_footprint` post-stretch, `max_storeys`, `max_doors`, `max_variants`, **`MAX_STRETCH_BANDS_PER_AXIS = 2`**) + `<pack>:<name>` keys. Protects static arenas (`D-PSG42SGCEEZ762OS`). | N01: `max_footprint=18` vs 20-wide Barn/House; N02: `max_doors=20` vs 23-door Block 5-st; **N18**: 3 non-overlapping stretch bands on one axis (refused). |
| C02 | Rectangular grids, known ASCII letters, sorted bands, every role resolved in every look with right block contract (`ladder` vs `solid` cube), framed perimeter. Protects against missing blocks/holes. | N03: unknown `'Z'` in Hut `(3,3)`; N04: missing `mork.building-blocks:marble` in House brick look. |
| C03 | Even footprint/storey/stretch/bulkhead dims; non-overlapping stretches (`<= 2` per axis) never hitting doors, stairs or ladders; bulkhead inside roof on solid deck. Protects 1 m alignment & stretch integrity. | N05: House stretch shifted to `x=6..8` slicing doors `D`/`B`. |
| C04 | Monotonic stairs `1..H-1`, width ≥ 2, upper storey exists, clear approach, lower landing `dy=5` open (for 0.7 m overhang onto step 2), ≥ 2.0 m headroom, 2×2 upper landing. Protects against snags. | N06: wall over House step 4; N07: stair with upper storey removed; N08: closed `dy=5` over lower landing. |
| C05 | Ladder width ≥ 2, solid opaque backing wall, clear 2×1 hatch (`0..H`), ≥ 2.0 m clear exit above top (under roofs/bulkheads), ≥ 2-cell step-off landing, no ladder into `accessible=false` roof. | N09: window behind House ladder; N10: Shop bulkhead blocks hatch top; N11: House ladder under low eave. |
| C06 | Exact 2-voxel doorway, even `height >= 4`, perpendicular `open`/`hinge`, solid opaque 2-voxel hinge wall, open leaf `L0, L1` inside footprint on solid floor, clear of walls/parapets/stairs/ladders/leaves. | N12: Shop bulkhead door hinged north onto parapet; N13: pillar in Hut door leaf `(4,6)`. |
| C07 | Even exterior openings + real `2×2×2` (1 m) coarse-cell check proving zero opaque voxels share any opening/glass cell. Protects distant visibility. | N14: Hut door shifted to odd `x=3..4`; N15: Shop window at `z=6..7` colliding with partition `z=6`. |
| C08 | Bidirectional `2×2×4` (1.0×1.0×2.0 m) flood with all open leaves solid: every room, accessible loft and flat roof reachable both ways; every door, gate and ladder traversable; **every stair flight checked continuously along its own steps and landings** (`lower_landing -> rise 1..H-1 -> upper_landing`); stair/ground levels reachable without ladders. | N16: House ground interior door walled shut, sealing east room & loft; **N19**: broken stair flight beside a second working stair connecting the same storeys (refused). |
| C09 | Pitched `rise`/`run` in `1..=4`, `overhang <= 2`, **lowest course at even height** (`lowest_course_y % 2 == 0`, so `oy + lowest_course_y` is even for every plan, storey count and turn; for `1:1` roofs `(lowest_course_y + overhang) % 2 == 1` aligns future 1 m slants), loft windows below `roof_low(k)` and ≥ 2 vox from eaves; accessible loft & bulkhead have ladder + roof door. | N17: House west gable window raised to `dy=[4,6]` punching through roof slope; **N20**: pitched roof whose lowest course stands at an odd height (refused). |

## 4. The five whole plans & first-playable scope

**First playable version — open-door traversal, not siege balance:** doors stay their own unit (`slice/doors`), so **every doorway stands open** in the first playable version. This playtest checks walking, stairs, ladders, entrances and room layout through the five buildings, not how long a building holds against a horde.

**Break-out windows (`slice/buildings` §1 & `task/walls-that-hold`):** all windows have 1.0 m of glass (`dy=2..3`) over a 1.0 m wood sill/apron (`dy=0..1`). Breaking glass alone does not let a standing actor walk through; a window is a way in or out only where its **wood sill is broken too** (4 wood + 4 glass = 40 hits to clear the full 1×2 m opening; stooped savings unmeasured). Under `task/walls-that-hold` (2026-12-25), brick and concrete hold against ordinary zombies while wood (8 hits/vox), glass (2 hits/vox) and ladders (4 hits/vox) break. Plans cap foundations at `max_depth = 8` vox (4.0 m, stopping at natural ground).

Drawings & reports: `http://10.11.1.21:8765/_/s/gnpcercsjq` (`gpc21:/opt/coding/share/mork/building-plans`, 8 SVGs + PNGs including `block-4-storey` and `block-5-storey`).

- **Hut** (`4×4 m`, 1 st, 1 doorway, 8 variants, timber): *Ways in:* front doorway stands open; east window (glass + wood sill) or any timber wall breaks. *Player out:* front doorway, or breaking out through the east window (glass + wood sill) or timber wall (single-door trap if cornered).
- **House** (`8..10×6 m`, `loft`/`two_storey`, `brick`/`timber`, 3–4 doorways, 96 variants): *Ways in:* front/back doorways stand open; wood-silled ground windows break; climbs west stair (2-st) or chews wood loft deck from below (loft). *Player out:* aligned front/back doorways (straight sprint), or breaking out through ground/upper/west-gable windows (breaking wood sill too).
- **Barn** (`10×8 m`, double-height open hall + east wood hay loft, 0 doors, 2× 3 m open gates, 8 variants, timber): *Ways in:* twin 3 m open gates (intentional) or any wood wall/loft deck. *Player out:* either opposite 3 m gate, or up east ladder to hay loft and breaking out through the east gable window beside the hatch (`span: [10, 12]`, breaking glass + wood sill). The west gable opening overlooks the empty hall and is daylight only, **not a way out**.
- **Shop** (`10×8 m`, flat roof + 1 m parapet + bulkhead, `brick`/`concrete`, 4 doorways, 16 variants): *Ways in:* front/back doorways stand open; glazed shopfront over breakable wood sill; chews wood roof deck from beneath. *Player out:* front doorway, sight-broken back room to offset rear doorway, or east ladder through bulkhead onto flat roof.
- **Block** (`12×10 m`, 3/4/5 storeys, 4 rooms/floor around 3 m core, flat roof + bulkhead, `concrete`/`brick`, 15/19/23 doorways, 48 variants): switchback concrete stairs climb **all the way to the last inhabited floor** (`0→1→2`, `0→1→2→3`, `0→1→2→3→4`); **only the flat roof has a ladder** (north ladder into bulkhead, over a breakable wood roof deck) so 4- and 5-storey blocks give no free roof refuge (pending owner question in §9). *Ways in:* lobby doorways stand open, ground windows have breakable wood sills, concrete stairs reach every inhabited floor, wood room walls and wood roof deck break. *Player out:* opposite lobby doorways, breaking out through room windows (glass + wood sill), or stairs + roof ladder through bulkhead onto flat roof.

## 5. Ways through: load geometry vs real movement step

- **Proven by load geometry (C04–C08) alone**: grid-level clearances, open-leaf non-collision, solid floors/backing walls, continuous stair flights along their own steps/landings, and bidirectional `2×2×4` connectivity. **Cannot prove**: AABB stepping physics, corner/chunk-seam snagging, eye-ray ladder grabbing, or stepping off a ladder onto a landing without dropping back down the hatch.
- **Proven now by real voxel `mork_core::movement::step` (@ 30 Hz, 50.8 ms *measured*)**: across 14 canonical/mirrored/turned/stretched variants at both aligned `[0,0,0]` and chunk-seam `[14,0,14]` origins, testing player (`0.6×1.8 m`), upright zombie (`0.7×1.8 m`), and stooping zombie (`0.7×1.48 m`):
  - **Doors** (isolated per doorway: target open with reserved leaf SOLID, all other doorways & gates SHUT, ±0.10 m lateral offsets, both ways, 3 bodies): **3,744 / 3,744 PASS** (*counted*).
  - **Gates** (isolated, ±0.50 m, both ways, 3 bodies): **144 / 144 PASS** (*counted*).
  - **Stairs** (±0.10 m, up & down every flight, 3 bodies): **540 / 540 PASS** (*counted*; +108 over the pre-fix 432 after extending Block 4-st and 5-st stairs to the last inhabited floor).
  - **Ladders** (player eye-ray `Action::Grab`, climb up, step off onto solid landing without falling into hatch, return, grab down): **20 / 20 PASS** (*counted*; −6 after removing Block `mid_south_ladder`).
- **Cannot be proven yet (and prerequisites before the faceted-ground test is written)**: walking from sloped faceted ground across exterior entrance approaches into every exterior door/gate both ways, and full stooping-zombie traversal on faceted terrain. Basic exterior-entrance reachability from natural ground is tested in **Commit 5** when the five plans enter `ground.rs`; full faceted real-step traversal across sloped entrances with the content-driven stooping zombie (`task/moving-zombie`) and exterior entrance steps (`slice/buildings` §3) follows in **Commit 7** (`Before main`).

## 6. Counts from the same source (`mork_core::world::mesh::Mesher`, `PAGE_QUADS = 64`)

Every number below is *counted* directly from updated `buildings.json` through `Mesher::mesh` / `mesh_coarse` on flat ground (`counts-report.txt`):

| Layout | Vox (Roof) | FndMax | Fine (NoGls) | C1m / C2m | Pages Best / Worst (net) | Doors E/I/R (+G) | F1Fill | F1Strp (now→outer) | F2Wrng |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Hut `4×4` | 376 (152) | 512 | 844 (836) | 205 / 46 | 16 (+12) / 30 (+14) | 1/0/0 | 0 | 0→0 | 4 |
| House loft `8×6` | 1,042 (364) | 1,536 | 2,276 (2,212) | 531 / 90 | 41 (+33) / 51 (+35) | 2/1/0 | 0 | 13→0 | 14 |
| House loft `10×6` | 1,242 (428) | 1,920 | 2,700 (2,636) | 609 / 99 | 47 (+39) / 66 (+42) | 2/1/0 | 0 | 15→0 | 16 |
| House 2-st `8×6` | 1,571 (364) | 1,536 | 3,298 (3,186) | 778 / 192 | 58 (+50) / 69 (+53) | 2/2/0 | 0 | 28→0 | 20 |
| House 2-st `10×6` | 1,859 (428) | 1,920 | 3,890 (3,778) | 890 / 215 | 66 (+58) / 87 (+63) | 2/2/0 | 0 | 32→0 | 22 |
| Barn `10×8` | 1,338 (576) | 2,560 | 3,072 (3,000) | 830 / 196 | 62 (+46) / 72 (+48) | 0/0/0 (+2) | 0 | 0→0 | 20 |
| Shop `10×8` | 1,291 (242) | 2,560 | 2,240 (2,168) | 455 / 92 | 40 (+32) / 58 (+34) | 2/1/1 | 0 | 15→0 | 13 |
| Block 3-st `12×10` | 4,174 (312) | 3,840 | 7,506 (7,314) | 1,660 / 323 | 131 (+115) / 157 (+121) | 2/12/1 | 0 | 38→0 | 30 |
| Block 4-st `12×10` | 5,310 (312) | 3,840 | 9,646 (9,390) | 2,109 / 378 | 164 (+148) / 192 (+156) | 2/16/1 | 0 | 44→0 | 34 |
| Block 5-st `12×10` | 6,446 (312) | 3,840 | 11,786 (11,466) | 2,604 / 484 | 199 (+183) / 228 (+192) | 2/20/1 | 0 | 130→0 | 46 |

- **What each count shows / cannot show**: *Fine / NoGls* bounds worst-case static quad supply (with & without `slice/buildings` §4 invisible glass panes) but cannot show frustum culling, GPU frame ms, overdraw, or future slanted-roof geometry. *Pages Best / Worst* bounds chunk-straddling page overhead (separating ladder pages) but not whole-town streaming pressure. *Doors* sizes `slice/doors` state/wire capacity (up to 23/Block) but not open-door churn. *F1Fill = 0* proves no 1 m coarse cell plugs an opening; *F1Strp* (`0..130` today → `0` under outer-half) proves the outer-half rule removes floor/partition stripes; *F2Wrng* (`4..46`) proves §5's rule banning 2 m meshes on built chunks. None predicts client visual readability or frame pacing.

## 7. Room: capacities & world integration cost

All arenas are sized at load (`D-PSG42SGCEEZ762OS`), with code-enforced upper ends that no file's `capacities` can raise (`plans` 256, `layouts` 64, `looks` 64, `letters_per_plan` 64, `max_footprint` 128, `max_storeys` 16, `max_doors` 64, `max_variants_per_plan` 1,024, height 256). Five-plan usage vs declared capacities (*counted*): `plans` **5 / 16**, `storeys` **15 / 64**, `layouts` **8 / 32**, `looks` **8 / 32**, `letters_per_plan` max **22 / 48**, `max_footprint` **24 / 32** vox (Block 12 m), `max_storeys` **5 / 8**, `max_doors` **23 / 32**, `max_variants_per_plan` **96 / 256** (House), `MAX_STRETCH_BANDS_PER_AXIS` **1 / 2**, `max_placed_buildings` **4,096**. Memory (*counted*): `CompiledLibrary` = **9,156 B (8.94 KiB)** for the 5 plans (hard code cap **1 MiB**, counted over actual allocated capacities and refusing the plan that crosses it); `PlacedBuilding` = **64 B** (`Copy`, carrying per-side overhang and outer-door approach bounds). Compile time: **66.4 µs** (*measured*).

**No separate spatial index and no second terrain path:** buildings live directly inside `ground.rs`'s `BuiltSquare` (replacing stand-in `Vec<House>`), and chunk generation reuses `ChunkHouses::collect` (generalized to `ChunkBuildings` over overhang+approach AABBs) to enumerate and clip every building overlapping a chunk — zero duplicate 264 KiB spatial index, zero second placement border system, and zero `column_mask` terrain-skip path. The prototype tool's chunk-gen benchmark only timed legacy `worldgen.rs` (where pure lookup+fill took **4.39 µs/chunk** *measured*); the real chunk-gen cost on faceted `ground.rs` is measured once Commit 5 integrates the plans into `ground.rs`, and verified on the quiet measuring host under **Before main** (Commit 8).

## 8. Answers to "What would show that the format is wrong"

1. **No special case**: all 5 plans (stretching, twin gates, pitched lofts, concrete/wood mixed blocks, flat-roof bulkheads) expand and validate through one generic schema and compiler.
2. **Identical across readers**: integer-only `i32`/`u64` math + `BTreeMap` order; `CompiledLibrary::fill_chunk` matched `ExpandedVariant::voxel_at` bit-for-bit across **50** seed builds (*counted*).
3. **Transforms preserve validity**: all **176** stretch/mirror/turn variants passed C01–C09 and **4,448 / 4,448** real-step walks including mirrored/turned/chunk-seam placements (*counted*).
4. **Faulty mod plans caught at load**: **17 / 17** existing injected faults caught in the prototype (*counted*), plus **3** new refusal fixtures (N18 third stretch band, N19 broken stair with working alternate, N20 odd pitched-roof lowest course) specified for Commit 3.
5. **No loot leak / strict serde**: `worth` stays in `server.json`; every JSON enum uses `named.rs`-compatible external tagging with `deny_unknown_fields`; `core/src/content/buildings.rs` enters both `PROTOCOL_SOURCES` and `STRUCTURAL_SOURCES`.
6. **No unassailable safe house**: Block 4- and 5-storey stairs now reach the last inhabited floor with a ladder only to the wood-decked flat roof; wood sills, open doorways/gates and wood loft/roof decks give ordinary zombies a path into every room (ladder-top hatch balancing remains a horde/bashing rule, `slice/buildings` §1).

## 9. Question for the owner (taste & scope, recommendation first)

1. **Four- and five-storey block roofs — no free roof refuge (recommended) vs ladder-only top floor / concrete roof deck**: *Recommend keeping stairs to the last inhabited floor, a single ladder only onto the flat roof, and a wooden flat-roof deck* (built this way in the plans until you rule) — two successive ladder climbs would leave the entire roof 5.5 m above zombie reach as permanent shelter for free; *alternative:* keep a ladder-only top floor or use a concrete roof deck if you want tall blocks to offer an unassailable roof refuge.

*(Settled without needing a new owner ruling: wood sills beneath brick/concrete windows stay wood so windows remain a breakable path, and the Hut keeps 1 door as a single-exit trap.)*
