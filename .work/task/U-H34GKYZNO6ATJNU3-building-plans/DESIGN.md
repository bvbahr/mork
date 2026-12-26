# Building Plans — Format, Expansion, Checks, Ways Through, Counts and Room (`task/building-plans`)

## What would show that the format is wrong

1. Any of the five buildings (`hut`, `house`, `barn`, `shop`, `block`) requires a special case in code.
2. Two readers produce different voxels from the same `(plan, seed, turn)`.
3. Stretching, mirroring or quarter-turning breaks a stair, ladder, door, window or loft that was valid before.
4. A mod's faulty plan passes load and breaks in the world.
5. *(Added)* A shared plan leaks server-only loot (`worth`, `D-FM5HROUS7T3JWQNK`) or uses serde tags forbidden by `core/src/content/named.rs`.
6. *(Added)* Any of the five creates an unassailable safe house against ordinary zombies under `task/walls-that-hold` (2026-12-25) without an owner call.

## 1. The format (`buildings.json`, peer-shared)

One compiled JSON file emitted from TypeScript (`gpc21:/opt/coding/share/mork/building-plans/types.ts`, `buildings.ts`, `buildings.json`; **16,658 B** compact *counted*, leaving the base shared payload well under the **65,536 B** quarter-cap of `MAX_SHARED_CONTENT_BYTES = 262,144 B` *counted*). It carries `SharedFile`, `Structural`, and `Identified` in `SharedContent`; loot (`worth`) stays server-local (`server.json`, `D-FM5HROUS7T3JWQNK`).

- **Strict `named.rs` schema**: every struct uses `#[serde(deny_unknown_fields)]`; every sum type uses Rust's externally tagged enum JSON (`"pz"`, `{"column":…}`, `{"door":…}`, `{"gate":…}`, `{"stair":…}`, `{"ladder":…}`, `{"flat":…}`, `{"pitched":…}`) — zero `flatten` or `untagged`.
- **Keyed maps everywhere (`D-KXNRJ3JUHPPXMNEZ`)**: `plans` (`<pack>:<name>`), `stretches`, `letters`, `storeys`, `layouts`, `looks`, and `loft_windows` are keyed objects so `content/lib/overlay.ts` (`change` / `added`) patches one look, role block, weight, or storey without copying a plan.
- **Letters**: single printable ASCII keys mapping to one vertical column over `0..storey_height`:
  - `column`: sorted non-overlapping vertical `bands: [{from, to, role}]`; uncovered `dy` is air.
  - `door`: even `height >= 4`, perpendicular `open_toward` and `hinge_toward` (`Dir`), `role`, and `above` bands. Emits air in `0..height` until `slice/doors` adds operable blocks; open leaf (`L0, L1`, flush 180° against the 2-voxel hinge wall `W0, W1`) is checked now.
  - `gate`: explicit doorless exterior opening (`height`, `above`), separating Barn gates from accidental perimeter holes.
  - `stair`: `rise` (`1..storey_height-1`), `ascend: Dir`, `role`; fills `0..rise` solid.
  - `ladder`: `facing: Dir` (toward wall), `role` (resolving to a `shape: 'ladder'` block).
- **Bulkheads reuse storeys**: a flat roof's `bulkhead: {x, z, storey}` references a small `StoreyDef` in `plan.storeys` anchored on `top_y`, sharing one grammar and validator.
- **Pitched roofs stay agnostic to `task/roof-shape`**: a plan names only `ridge_along`, integer `rise`/`run`, `overhang`, `roof_role`, `gable_role`, `eave_role`, `accessible`, and `loft_windows`. At eave overhang tip `k = -overhang`, the slope begins at `top_y` (`h(k) = top_y + ((k + overhang) * rise) / run`), strictly above all storey openings; `task/roof-shape` swaps only the slope shell in `roof_low(k)..=h(k)`.
- **Modding**: a mod adds a plan with `added(plan)` under `<mod>:<name>`, overrides any look/weight/block with `change(...)`, and defines custom blocks in `blocks.json` referenced by role names without touching Rust.

## 2. Deterministic expansion (seed to last voxel, integer-only)

Pure `i32`/`u64` arithmetic via SplitMix64 (`mix64`) over `BTreeMap` ASCII key order (inheriting `core/src/world`'s `#![deny(clippy::float_arithmetic)]` — bit-for-bit identical across machines):

1. **Layout & look**: weighted draw from `mix64(seed ^ SALT_LAYOUT)` and `mix64(seed ^ SALT_LOOK)` over sorted keys.
2. **Stretch**: for each band in `plan.stretches` key order, `r = min + mix64(seed ^ SALT_STRETCH ^ i) % (max - min + 1)` → `(W', D')`.
3. **Mirror & turn**: `mirror_x = allow_mirror && (mix64(seed ^ SALT_MIRROR) & 1) == 1`; `turn = turn_override.unwrap_or((mix64(seed ^ SALT_TURN) & 3) as u8)`. All five plans face `+z` at `turn = 0` so the map generator aligns fronts to streets via `turn_override`. World origin `(ox, oy, oz)` must be **even** (`slice/buildings` §2–§3) to align with 1 m far cells.
4. **Coordinate inverse**: for local `(lx, ly, lz)`, apply inverse quarter-turn (exact for negative overhang coords too: `t=1: (W'-1-rz, rx)`, `t=2: (W'-1-rx, D'-1-rz)`, `t=3: (rz, D'-1-rx)`), inverse mirror (`W'-1-mx`), then O(1) un-stretch `(sx, sz) -> (bx, bz)`.
5. **Disjoint vertical partition**: `ly < 0` → `slab` (`-slab.depth..0`) then `foundation` down to ground (capped at `foundation.max_depth`); `0 <= ly < top_y` → `storeys[ly / H]` at `dy = ly % H` (rotating ladder `facing` via `turn(mirror(f))`); `ly >= top_y` → flat bulkhead/parapet or pitched roof shell (`roof_low(k)..=h(k)`), eave plate (`k == 0`), gable wall and `loft_windows`.

## 3. Load checks across every seed variant (C01–C09)

All **176** seed-selectable variants across the five plans (*counted*: Hut 8, House 96, Barn 8, Shop 16, Block 48) are checked at load. Every refusal formats `[code] <plan> (<variant>) @ <spot>: <reason>`. The unoptimized string/BTreeSet prototype validates all 176 variants in **201.6 ms** *measured* (`gpc21`, `--release`). Because the suite runs at **157 / 158 s** (*measured* in `task/suite-room`) with **632** `mork-server` test processes each loading `SharedContent` (*counted*), product code must validate over compiled `u8` grids + flat visited arrays (compile itself takes **71.5 µs** *measured*) and deduplicate lattice-isometric turns/solid-equivalent looks for C08 BFS (**10** unique layouts *counted*), targeting **< 2 ms** per load (*guessed*, `< 0.25 s` wall across 632 tests).

| Check | Rule & play protection | Single-fault bad example (17/17 caught *counted*) |
|---|---|---|
| C01 | Capacities (`plans`, `storeys`, `layouts`, `looks`, `letters`, `max_footprint` post-stretch, `max_storeys`, `max_doors`, `max_variants`) + `<pack>:<name>` keys. Protects static arenas (`D-PSG42SGCEEZ762OS`). | N01: `max_footprint=18` vs 20-wide Barn/House; N02: `max_doors=20` vs 23-door Block 5-st. |
| C02 | Rectangular grids, known ASCII letters, sorted bands, every role resolved in every look with right block contract (`ladder` vs `solid` cube), framed perimeter. Protects against missing blocks/holes. | N03: unknown `'Z'` in Hut `(3,3)`; N04: missing `mork.building-blocks:marble` in House brick look. |
| C03 | Even footprint/storey/stretch/bulkhead dims; non-overlapping stretches never hitting doors, stairs or ladders; bulkhead inside roof on solid deck. Protects 1 m alignment & stretch integrity. | N05: House stretch shifted to `x=6..8` slicing doors `D`/`B`. |
| C04 | Monotonic stairs `1..H-1`, width ≥ 2, upper storey exists, clear approach, lower landing `dy=5` open (for 0.7 m overhang onto step 2), ≥ 2.0 m headroom, 2×2 upper landing. Protects against snags. | N06: wall over House step 4; N07: stair with upper storey removed; N08: closed `dy=5` over lower landing. |
| C05 | Ladder width ≥ 2, solid opaque backing wall, clear 2×1 hatch (`0..H`), ≥ 2.0 m clear exit above top (under roofs/bulkheads), ≥ 2-cell step-off landing, no ladder into `accessible=false` roof. | N09: window behind House ladder; N10: Shop bulkhead blocks hatch top; N11: House ladder under low eave. |
| C06 | Exact 2-voxel doorway, even `height >= 4`, perpendicular `open`/`hinge`, solid opaque 2-voxel hinge wall, open leaf `L0, L1` inside footprint on solid floor, clear of walls/parapets/stairs/ladders/leaves. | N12: Shop bulkhead door hinged north onto parapet; N13: pillar in Hut door leaf `(4,6)`. |
| C07 | Even exterior openings + real `2×2×2` (1 m) coarse-cell check proving zero opaque voxels share any opening/glass cell. Protects distant visibility. | N14: Hut door shifted to odd `x=3..4`; N15: Shop window at `z=6..7` colliding with partition `z=6`. |
| C08 | Bidirectional `2×2×4` (1.0×1.0×2.0 m) flood with all open leaves solid: every room, accessible loft and flat roof reachable both ways; every door/gate/stair/ladder traversable; stair/ground levels reachable without ladders. | N16: House ground interior door walled shut, sealing east room & loft. |
| C09 | Pitched `rise`/`run` in `1..=4`, `overhang <= 2`, loft windows below `roof_low(k)` and ≥ 2 vox from eaves; accessible loft & bulkhead have ladder + roof door. | N17: House west gable window raised to `dy=[4,6]` punching through roof slope. |

## 4. The five whole plans & `walls-that-hold` defence

**Discrepancy found in `slice/buildings/DESIGN.md`:** §1 cites **40 blows** (*worked out*) for a window while brick/concrete now hold forever (`task/walls-that-hold`, 2026-12-25). A `dy=0..1` brick/concrete sill would leave an unbreakable 1.0 m wall (`> 0.6 m` `step_height`), sealing windows permanently. All five plans therefore use a **wood sill/apron** (`dy=0..1`, `sill` role) under `dy=2..3` glass: 1 m aligned and restoring **40 blows** (`4 wood × 8 + 4 glass × 2`; stooped savings unmeasured until bashing traces it, matching §1). Per §1, ladder-top refuges over open hatches are a bashing/horde rule, not a building-plan choice; wood decks ensure the rooms/floors around hatches stay chewable. Plans use `foundation.max_depth = 8` vox (4.0 m cap, stopping at ground), safely exceeding §3's 2.5 m slope drop. Drawings & reports: `http://10.11.1.21:8765/_/s/gnpcercsjq` (`gpc21:/opt/coding/share/mork/building-plans`).

- **Hut** (`4×4 m`, 1 st, 1 door, 8 variants, timber): *Horde in:* door (12 *guessed*), east window (40 *counted* hits), or any wood wall (8/vox). *Player out:* front door or own broken wall/window (deliberate trap).
- **House** (`8..10×6 m`, `loft`/`two_storey`, `brick`/`timber`, 3–4 doors, 96 variants): *Horde in:* front/back doors or wood-apron windows; up west stair (2-st) or chews wood loft deck from below (loft). *Player out:* aligned front/back doors, ground windows, or upper/gable window drop.
- **Barn** (`10×8 m`, double-height hall + east wood hay loft, 0 doors, 2× 3 m gates, 8 variants, timber): *Horde in:* straight through twin 3 m gates (0 hits) or wood walls/loft deck. *Player out:* either opposite 3 m gate or east ladder to hay loft and gable windows.
- **Shop** (`10×8 m`, flat roof + 1 m parapet + bulkhead, `brick`/`concrete`, 4 doors, 16 variants): *Horde in:* wide glazed shopfront over wood apron or doors; chews wood roof deck from inside. *Player out:* front door, sight-broken back room to offset rear door, or east ladder through bulkhead onto flat roof.
- **Block** (`12×10 m`, 3/4/5 storeys, 4 rooms/floor around 3 m core, flat roof + bulkhead, `concrete`/`brick`, 15–23 doors, 48 variants): *Horde in:* front/back doors or ground aprons, climbs concrete switchback stairs to storeys 0–2 (3/4-st) or 0–3 (5-st), breaks wood room walls/doors, and chews wood deck beneath ladder-only top floor & roof. *Player out:* opposite lobby doors, windows, or staggered core ladders through bulkhead to flat roof.

## 5. Ways through: load geometry vs real movement step

- **Proven by load geometry (C04–C08) alone**: grid-level clearances, open-leaf non-collision, solid floors/backing walls, and bidirectional `2×2×4` connectivity. **Cannot prove**: AABB stepping physics, corner/chunk-seam snagging, eye-ray ladder grabbing, or stepping off a ladder onto a landing without dropping back down the hatch.
- **Proven now by real voxel `mork_core::movement::step` (@ 30 Hz, 52.2 ms *measured*)**: across 14 canonical/mirrored/turned/stretched variants at both aligned `[0,0,0]` and chunk-seam `[14,0,14]` origins, testing player (`0.6×1.8 m`), upright zombie (`0.7×1.8 m`), and stooping zombie (`0.7×1.48 m`):
  - **Doors** (isolated per door: target open with open leaf SOLID, all other doors & gates SHUT, ±0.10 m lateral offsets, both ways, 3 bodies): **3,744 / 3,744 PASS** (*counted*).
  - **Gates** (isolated, ±0.50 m, both ways, 3 bodies): **144 / 144 PASS** (*counted*).
  - **Stairs** (±0.10 m, up & down every flight, 3 bodies): **432 / 432 PASS** (*counted*).
  - **Ladders** (player eye-ray `Action::Grab`, climb up, step off onto solid landing without falling into hatch, walk back onto top, look down & grab, climb down): **26 / 26 PASS** (*counted*).
- **Cannot be proven yet (and prerequisites before the faceted-ground test is written)**: (1) walking from faceted natural ground across exterior entrance steps/landings (`slice/buildings` §3) into every exterior door/gate both ways, and (2) climbing ladders on the faceted step. Requires **`task/facet-body` steps 4b & 5** (block step-up and facet ladders), **`task/moving-zombie`** (1.48 m stooping habitus in content), and **`task/playable-ground` / `slice/buildings` §3** exterior entrance steps/landings. That test will drive the exact same isolated per-opening, per-stair, per-ladder two-way walks over the faceted step.

## 6. Counts from the same source (`mork_core::world::mesh::Mesher`, `PAGE_QUADS = 64`)

Every number below is *counted* directly from `buildings.json` through `Mesher::mesh` / `mesh_coarse` on flat ground (`counts-report.txt`):

| Layout | Vox (Roof) | FndMax | Fine (NoGls) | C1m / C2m | Pages Best / Worst (net) | Doors E/I/R (+G) | F1Fill | F1Strp (now→outer) | F2Wrng |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Hut `4×4` | 376 (152) | 512 | 844 (836) | 205 / 46 | 16 (+12) / 30 (+14) | 1/0/0 | 0 | 0→0 | 4 |
| House loft `8×6` | 1,042 (364) | 1,536 | 2,276 (2,212) | 531 / 90 | 41 (+33) / 51 (+35) | 2/1/0 | 0 | 13→0 | 14 |
| House loft `10×6` | 1,242 (428) | 1,920 | 2,700 (2,636) | 609 / 99 | 47 (+39) / 66 (+42) | 2/1/0 | 0 | 15→0 | 16 |
| House 2-st `8×6` | 1,571 (364) | 1,536 | 3,298 (3,186) | 778 / 192 | 58 (+50) / 69 (+53) | 2/2/0 | 0 | 28→0 | 20 |
| House 2-st `10×6` | 1,859 (428) | 1,920 | 3,890 (3,778) | 890 / 215 | 66 (+58) / 87 (+63) | 2/2/0 | 0 | 32→0 | 22 |
| Barn `10×8` | 1,338 (576) | 2,560 | 3,076 (2,996) | 830 / 196 | 62 (+46) / 72 (+48) | 0/0/0 (+2) | 0 | 0→0 | 21 |
| Shop `10×8` | 1,291 (242) | 2,560 | 2,240 (2,168) | 455 / 92 | 40 (+32) / 58 (+34) | 2/1/1 | 0 | 15→0 | 13 |
| Block 3-st `12×10` | 4,174 (312) | 3,840 | 7,506 (7,314) | 1,660 / 323 | 131 (+115) / 157 (+121) | 2/12/1 | 0 | 38→0 | 30 |
| Block 4-st `12×10` | 5,300 (312) | 3,840 | 9,648 (9,392) | 2,108 / 378 | 166 (+150) / 194 (+158) | 2/16/1 | 0 | 64→0 | 34 |
| Block 5-st `12×10` | 6,436 (312) | 3,840 | 11,788 (11,468) | 2,604 / 484 | 200 (+184) / 229 (+193) | 2/20/1 | 0 | 130→0 | 46 |

- **What each count shows / cannot show**: *Fine / NoGls* bounds worst-case static quad supply (with & without `slice/buildings` §4 invisible glass panes) but cannot show frustum culling, GPU frame ms, overdraw, or future cover/roof-shape geometry. *Pages Best (`[oh_even,2,oh_even]`) / Worst (`[14,2,14]`)* bounds chunk-straddling page overhead (separating ladder pages) but not whole-town streaming pressure. *Doors* sizes `slice/doors` state/wire capacity (up to 23/Block) but not open-door churn. *F1Fill = 0* proves no 1 m coarse cell plugs an opening; *F1Strp* (`0..130` today → `0` under outer-half, refining §5's `48..980` on older boxes) proves the outer-half rule removes floor/partition stripes; *F2Wrng* (`4..46`) proves §5's rule banning 2 m meshes on built chunks. None predicts client visual readability or frame pacing.

## 7. Room: capacities & chunk-generation cost

All arenas are sized at load (`D-PSG42SGCEEZ762OS`). Five-plan usage vs declared capacities (*counted*): `plans` **5 / 16**, `storeys` **16 / 64**, `layouts` **8 / 32**, `looks` **8 / 32**, `letters_per_plan` max **23 / 48**, `max_footprint` **24 / 32** vox (Block 12 m), `max_storeys` **5 / 8**, `max_doors` **23 / 32**, `max_variants_per_plan` **96 / 256** (House), `max_placed_buildings` **4,096**. Memory (*counted*): `CompiledLibrary` = **9,702 B (9.47 KiB)** for the 5 plans (**~140 KiB** full-capacity bound); `PlacedBuilding` = **60 B** (`Copy`); `SpatialIndex` (4,096 buildings over 64×64 cells of 64 m) = **264 KiB**. Compile time: **71.5 µs** (*measured*).

**Chunk-gen benchmark (`gpc21`, `--release`, 41 alternating rounds, `loadavg 55.7..66.4`, *measured*):** pre-declared disproof bound: built chunk **<= 1.0x** today's `Generator::generate_chunk` (disproved if **> 1.10x**); open-country lookup **<= 1.05x**.
- **Today open / built (`worldgen.rs`)**: **75.60 µs** `[71.35..86.02]` / **69.53 µs** `[64.23..94.11]` (built is faster because `worldgen.rs` skips `terrain()` inside building columns).
- **New open + `SpatialIndex` miss**: **73.23 µs** (**0.97x** today open — **PASSES `<= 1.05x`**; miss is one shift + table read).
- **New pure lookup + slice/column-hoisted `fill_chunk`**: **7.10 µs/chunk** `[6.59..7.78]` (Hut `3.11`, Shop `7.40`, House `8.93`, Barn `10.23`, Block `15.41 µs`).
- **Conservative post-terrain overlay** (full 3D terrain + lookup + `fill_chunk`): **81.90 µs** `[77.24..91.45]` (**1.18x** today built — **DISPROVES naive overlay**). **Design consequence:** `task/playable-ground` must **skip terrain/cave sampling inside building columns** (matching `worldgen.rs` today) rather than overlaying after full terrain; pure fill (`7.10 µs`) then projects to **~1.0x** (*guessed*) of today's built chunk. Final confirmation runs on the quiet measuring host (`deb19.lan`, Commit 7).

## 8. Answers to "What would show that the format is wrong"

1. **No special case**: all 5 plans (stretching, twin gates, pitched lofts, concrete/wood mixed blocks, flat-roof bulkheads) expand and validate through one generic schema and compiler.
2. **Identical across readers**: integer-only `i32`/`u64` math + `BTreeMap` order; `CompiledLibrary::fill_chunk` matched `ExpandedVariant::voxel_at` bit-for-bit across **50** seed builds (*counted*).
3. **Transforms preserve validity**: all **176** stretch/mirror/turn variants passed C01–C09 and **4,346 / 4,346** real-step walks including mirrored/turned/chunk-seam placements (*counted*).
4. **Faulty mod plans caught at load**: **17 / 17** injected faults caught by C01–C09 naming plan, variant and spot (*counted*).
5. **No loot leak / strict serde**: `worth` stays in `server.json`; every JSON enum uses `named.rs`-compatible external tagging with `deny_unknown_fields`.
6. **No unassailable safe house**: wood sills, doors, gates and wood loft/roof decks give ordinary zombies a breakable path into every room; only ladder-top hatch standing remains, explicitly deferred to horde/bashing (`slice/buildings` §1).

## 9. Questions for the owner (taste & scope, recommendation first)

1. **Block top-floor & flat-roof decks (`wood` vs `concrete`)**: *Recommend `wood`* — ordinary zombies can chew through from the storey below (`2.5 m` ceiling is within `1.48 + 1.5 m` reach), preventing permanent concrete bunkers; *alternative:* `concrete` makes the ladder-only top floor permanently safe from below.
2. **Brick/concrete window aprons (`dy=0..1`)**: *Recommend `wood` apron* — keeps §1's 40-blow window breach working under `task/walls-that-hold`; *alternative:* `brick`/`concrete` sill seals windows permanently, forcing hordes onto doors only.
3. **Hut single exit**: *Recommend keeping 1 door* — preserves §1's "trap while something stands at its door" (timber walls still break in 8 hits/vox); *alternative:* add a second exit.
