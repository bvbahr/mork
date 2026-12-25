# Building Plans — Format, Expansion, Checks and Counts (`task/building-plans`)

## What would show that the format is wrong

1. Any of the five buildings (`hut`, `house`, `barn`, `shop`, `block`) requires a special case in code.
2. Two readers produce different voxels from the same `(plan, seed, turn)`.
3. Stretching, mirroring or quarter-turning breaks a stair, ladder, door, window or loft that was valid before.
4. A mod's faulty plan passes load and breaks in the world.
5. *(Added)* A shared plan leaks server-only loot data (`worth`), violating `D-FM5HROUS7T3JWQNK`, or uses serde tags forbidden by `core/src/content/named.rs`.
6. *(Added)* Any of the five creates an unassailable safe house against ordinary zombies under `task/walls-that-hold` (2026-12-25) without an explicit owner call.

(All six are answered at the bottom after Part 2 measurements complete.)

## 1. The format (`buildings.json`, peer-shared)

One compiled JSON file emitted from TypeScript (`gpc21:/opt/coding/share/mork/building-plans/types.ts`, `buildings.ts`, `buildings.json`; 16,658 bytes compact *counted*, well inside `MAX_SHARED_CONTENT_BYTES = 256 KiB` and base set's 64 KiB cap). It carries `SharedFile`, `Structural`, and `Identified` in `SharedContent`; loot tables (`worth`) stay server-local (`server.json`, `D-FM5HROUS7T3JWQNK`).

- **Strict `named.rs` compliance**: every struct uses `#[serde(deny_unknown_fields)]`; every sum type uses Rust's externally tagged enum JSON (`"pz"`, `{"column": {…}}`, `{"door": {…}}`, `{"gate": {…}}`, `{"stair": {…}}`, `{"ladder": {…}}`, `{"flat": {…}}`, `{"pitched": {…}}`) — zero `flatten` or `untagged`.
- **Keyed maps everywhere (`D-KXNRJ3JUHPPXMNEZ`)**: `plans` (`<pack>:<name>`), `stretches`, `letters`, `storeys`, `layouts`, `looks`, and `loft_windows` are keyed objects so `content/lib/overlay.ts` patches one look, role block, odds weight, or storey without copying a plan.
- **Letters**: single printable ASCII keys mapping to one vertical column over `0..storey_height`:
  - `column`: sorted non-overlapping vertical `bands: [{from, to, role}]`; uncovered `dy` is air.
  - `door`: even `height >= 4`, perpendicular `open_toward` and `hinge_toward` (`Dir`), `role`, and `above` bands. Emits air in `0..height` until `slice/doors` adds operable blocks; open leaf (`L0, L1`, flush 180° against the 2-voxel hinge wall `W0, W1`) is validated now.
  - `gate`: explicit doorless exterior opening (`height`, `above`), separating intentional Barn gates from accidental perimeter holes.
  - `stair`: `rise` (`1..storey_height-1`), `ascend: Dir`, `role`; fills `0..rise` solid.
  - `ladder`: `facing: Dir` (toward wall), `role` (resolving to a `shape: 'ladder'` block).
- **Bulkheads reuse storeys**: a flat roof's `bulkhead: {x, z, storey}` references a small `StoreyDef` in `plan.storeys` anchored on `top_y`, so roof doors and walls share the exact same grammar and checks.
- **Pitched roofs stay agnostic to `task/roof-shape`**: a plan names only `ridge_along`, integer `rise`/`run`, `overhang`, `roof_role`, `gable_role`, `eave_role`, `accessible`, and `loft_windows`. At eave overhang tip `k = -overhang`, the slope starts at `top_y` (`h(k) = top_y + ((k + overhang) * rise) / run`), strictly above all storey doors, windows and Barn's 3 m gates; `task/roof-shape` swaps only the slope shell inside `roof_low(k)..=h(k)`.
- **Modding**: a mod adds a plan under its own `<pack>:<name>`, changes an existing plan's look/weights/blocks via `change` overlay, and introduces custom role names pointing to its own `blocks.json` entries without touching Rust.

## 2. Deterministic expansion (seed to last voxel, integer-only)

Pure `i32`/`u64` arithmetic via SplitMix64 (`mix64`), iterating `BTreeMap` keys in ASCII bytewise order — bit-for-bit identical on every machine (no floats, no `HashMap`):

1. **Pick layout & look**: weighted draw from `mix64(seed ^ SALT_LAYOUT)` and `mix64(seed ^ SALT_LOOK)` over `BTreeMap` order.
2. **Pick stretches**: for each band in `plan.stretches` key order, `r = min + mix64(seed ^ SALT_STRETCH ^ i) % (max - min + 1)`, producing stretched `(W', D')`.
3. **Pick mirror & turn**: `mirror_x = allow_mirror && (mix64(seed ^ SALT_MIRROR) & 1) == 1`; `turn = turn_override.unwrap_or((mix64(seed ^ SALT_TURN) & 3) as u8)`. All five plans face `+z` at `turn = 0` so the map generator aligns fronts to streets with `turn_override`.
4. **Evaluate any local voxel `(lx, ly, lz)`**: apply inverse quarter-turn (exact for overhang coords too: `t=1: (W'-1-rz, rx)`, `t=2: (W'-1-rx, D'-1-rz)`, `t=3: (rz, D'-1-rx)`), then inverse mirror (`sx = W'-1-mx`), then un-stretch `(sx, sz) -> (bx, bz)` in O(1).
5. **Disjoint vertical partition**: `ly < 0` gives `slab` (`-slab.depth..0`) then `foundation` down to ground (capped at `max_depth`); `0 <= ly < top_y` evaluates `storeys[ly / H]` at `dy = ly % H` (transforming ladder `facing` via `turn(mirror(f))`); `ly >= top_y` evaluates flat bulkhead/parapet or pitched roof shell (`roof_low(k)..=h(k)`), eave plate (`k == 0`), gable wall and `loft_windows`.

## 3. Load checks across every seed variant (C01–C09)

Every seed-selectable variant is checked at load (**176** total across the five plans *counted*; **389.5 ms** measured on `gpc21` in our throwaway prototype, dropping under ~40 ms *guessed* once compiled cell IDs replace char lookups). Every refusal names `[code] <plan> (<variant>) @ <spot>: <reason>`.

| Check | Rule & what it protects in play | Injected bad example (all 17/17 caught *counted*) |
|---|---|---|
| C01 | Capacities (`plans`, `storeys`, `layouts`, `looks`, `letters`, `max_footprint` post-stretch, `max_storeys`, `max_doors`, `max_variants`) and valid `<pack>:<name>` keys. Protects static arenas (`D-PSG42SGCEEZ762OS`). | N01: cap `max_footprint=18` vs 20-wide Barn/House; N02: `max_doors=20` vs 23-door Block 5-st. |
| C02 | Rectangular grids, known ASCII letters, sorted bands, every role resolved in every look with right block contract (`ladder` vs `solid` cube), framed perimeter (no accidental air hole). Protects against missing blocks/panics. | N03: unknown `'Z'` in Hut `(3,3)`; N04: nonexistent `mork.building-blocks:marble` in House brick look. |
| C03 | Even footprint/storey/stretch/bulkhead dims; non-overlapping stretches that never intersect doors, stairs or ladders; bulkhead inside roof on solid deck. Protects 1 m alignment and stretch integrity. | N05: House stretch shifted to `x=6..8` slicing doors `D`/`B`. |
| C04 | Monotonic stair flights `1..H-1`, width ≥ 2, upper storey exists, clear approach, lower landing `dy=5` OPEN (for 0.7 m body overhang onto step 2), ≥ 2.0 m step headroom, 2×2 (1.0 m) upper landing. Protects against snagged climbs. | N06: wall over House step 4; N07: stair with upper storey removed; N08: closed `dy=5` over lower landing. |
| C05 | Ladder width ≥ 2, solid opaque backing wall, clear 2×1 hatch behind rung (`0..H`), ≥ 2.0 m clear exit above top (under pitched roofs/bulkheads), ≥ 2-cell step-off landing, no ladder into `accessible=false` roof. | N09: window behind House ladder; N10: Shop bulkhead blocks hatch top; N11: House ladder moved under low eave. |
| C06 | Exact 2-voxel doorway, even `height >= 4`, perpendicular `open`/`hinge`, solid opaque 2-voxel hinge backing wall, open leaf `L0, L1` inside footprint on solid floor, clear air, no overlap with parapets/stairs/ladders/other leaves. | N12: Shop bulkhead door hinged north onto parapet; N13: pillar in Hut door leaf `(4,6)`. |
| C07 | Even horizontal & vertical exterior openings + actual 1 m (`2×2×2`) coarse-cell check verifying ZERO opaque voxels share any opening/glass cell. Protects distant visibility. | N14: Hut door shifted to odd `x=3..4`; N15: Shop window at `z=6..7` colliding with partition `z=6`. |
| C08 | Bidirectional `2×2×4` (1.0×1.0×2.0 m) flood with ALL open door leaves SOLID: every room, accessible loft and flat roof reachable both ways; every door/gate/stair/ladder individually traversable; ground/stair floors reachable without ladders. | N16: House ground interior door walled shut, sealing east room & loft. |
| C09 | Pitched slope `rise`/`run` in `1..=4`, `overhang <= 2`, loft windows strictly below `roof_low(k)` and 2 voxels from eaves; accessible loft & bulkhead have ladder + roof door. | N17: House west gable window raised to `dy=[4,6]` poking through roof slope. |

## 4. The five whole plans & `walls-that-hold` defence

**Contradiction found in `slice/buildings/DESIGN.md` §1:** it cites *"40 blows"* for a window based on pre-2026-12-25 breakable brick (`4 brick sill + 4 glass`). Under `task/walls-that-hold`, a `dy=0..1` brick/concrete sill holds forever and leaves a 1.0 m step (> 0.6 m `step_height`), making brick windows unbreachable. All five plans therefore use a **wood sill/apron** (`dy=0..1`, `sill` role) under `dy=2..3` glass: 1 m cell-aligned and restoring breach order (`door 12 < window 24 stooped / 40 upright < brick/concrete ∞`). Drawings: `http://10.11.1.21:8765/_/s/gnpcercsjq` (`gpc21:/opt/coding/share/mork/building-plans`).

- **Hut** (`4×4 m`, 1 st, 1 door, 8 variants, timber): *Horde in:* breaks door (12 hits), east window (24/40) or any wood wall (48/64). *Player out:* front door or own smashed wall/window (deliberate trap if cornered).
- **House** (`8..10×6 m`, `loft` or `two_storey`, `brick`/`timber`, 3–4 doors, 96 variants): *Horde in:* front/back doors or wood-silled windows; up west stair (2-st) or chews wood loft floor from below (loft). *Player out:* aligned front/back doors (straight sprint), ground windows, or upstairs/gable loft window drop.
- **Barn** (`10×8 m`, open double-height hall + east wood hay loft, 0 doors, 2× 3 m gates, 8 variants, timber): *Horde in:* floods straight through twin 3 m gates (0 hits) or breaks any wood wall/loft floor. *Player out:* either opposite 3 m gate or east ladder to hay loft and gable loft windows.
- **Shop** (`10×8 m`, flat roof + 1 m parapet + bulkhead, `brick`/`concrete`, 4 doors, 16 variants): *Horde in:* smashes wide glazed shopfront over wood apron (24/bay) or doors, and chews wood roof deck from inside. *Player out:* front door, sight-broken back room to offset back door, or east ladder through bulkhead onto flat roof.
- **Block** (`12×10 m`, `three`/`four`/`five` storeys, 4 rooms/floor around 3 m core, flat roof + bulkhead, `concrete`/`brick`, 15–23 doors, 48 variants): *Horde in:* front/back doors or ground window aprons, climbs concrete switchback stairs to storeys 0–2 (3/4-st) or 0–3 (5-st) and breaks wood room walls/doors; chews wood deck beneath ladder-only top floor & flat roof. *Player out:* opposite lobby doors, room windows, or staggered core ladders through bulkhead to flat roof.

## 5. Ways through, counts and room (Part 2 pending)

*(Real-step walks, `Mesher` face/page/far-cell counts, static capacities, chunk-generation ratio benchmark, falsification answers, and ≤ 3 owner questions follow in Part 2.)*
