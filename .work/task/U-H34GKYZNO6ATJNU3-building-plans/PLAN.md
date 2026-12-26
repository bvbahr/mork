# Build Plan — Building Plans (`task/building-plans`)

Each commit leaves `mise run check`, `mise run analysis`, and `mise run test` green, touches zero files in today's `core/src/world/worldgen.rs` 64 m plots (no stopgaps), and stays inside the **158 s** suite cap (`task/suite-room`). Commits 1–4 land the five playable plans straight into `task/playable-ground` (`task/new-ground`); Commits 5–7 are **Before main**.

## Part A — Playable five buildings for `task/playable-ground`

### Commit 1: `buildings.json` schema & `SharedContent` wiring
- **Files**: `core/src/content/buildings/mod.rs` (`schema.rs`, `tests.rs`), `core/src/content/mod.rs`, `core/src/content/shared.rs`, `core/src/content/shared/tests.rs`, `content/lib/buildings.ts`, `content/packs/mork.test.ts` (minimal 1-plan test set).
- **Made**: `BuildingsContent` (`SharedFile`, `Structural`, `Identified`), strict `named.rs` serde (`deny_unknown_fields`, externally tagged enums), capacity bounds (`D-PSG42SGCEEZ762OS`), `FILES` 7→8, TS types mirroring `types.ts`.
- **Fails first**: `shared/tests.rs` payload length/file-order tests (`FILES` change) and `named.rs` tag checks if any `flatten`/`untagged` creeps in.
- **Tests & disproof**: serde round-trip, unknown-field & bad-tag refusals, capacity overflow refusals, base payload `< 64 KiB` assertion. Disproved if any `named.rs` test fails or `SharedContent::from_payload` exceeds 64 KiB on base.
- **Suite cost**: ~**0.05 s** (*guessed*, pure `core` unit tests, zero servers).

### Commit 2: Compiled `BuildingLibrary`, deterministic expander & new-map generator seam
- **Files**: `core/src/world/buildings/mod.rs` (`compile.rs`, `expand.rs`, `index.rs`, `tests.rs`), `core/src/world/mod.rs`.
- **Made**: integer-only (`#![deny(clippy::float_arithmetic)]`) `CompiledLibrary` (~9.5 KiB for 5 plans *counted*), `PlacedBuilding` (60 B `Copy` *counted*), `SpatialIndex` (64 m cells), and the exact seam `task/playable-ground` (`task/new-ground`) calls:
  - `BuildingLibrary::compile(&BuildingsContent, &BlocksContent) -> CompiledLibrary`
  - `CompiledLibrary::pick(plan_idx, seed, even_origin, turn_override) -> PlacedBuilding`
  - `SpatialIndex::lookup_chunk(ChunkPos) -> Option<&PlacedBuilding>`
  - `CompiledLibrary::column_mask(&PlacedBuilding, ChunkPos) -> [bool; AREA]` (lets the generator **skip terrain/cave sampling** on building columns — avoiding the **1.18x** overlay cost *measured* in `DESIGN.md` §7) and `fill_chunk(&PlacedBuilding, ChunkPos, &mut Blocks)` / `voxel_at(pb, wx, wy, wz, ground_y)`.
- **Fails first**: inverse quarter-turn on negative overhang coordinates (`-1..-overhang`) or un-stretch anchor drift on bulkheads/loft windows.
- **Tests & disproof**: bit-for-bit agreement between `fill_chunk` and point `voxel_at` across all 4 turns × mirror × stretches, cross-run seed stability, zero-float lint. Disproved by any single-voxel mismatch between `voxel_at` and `fill_chunk`.
- **Suite cost**: ~**0.08 s** (*guessed*, pure `core` unit tests, zero servers).

### Commit 3: Fast compiled load validator (C01–C09) & 17 negative fixtures
- **Files**: `core/src/content/buildings/validate.rs`, `core/src/content/buildings/negatives_tests.rs`, `core/src/content/shared.rs` (calls `buildings.validate_against_blocks(&blocks)` in `SharedContent::from_payload`).
- **Made**: checks C01–C09 over compiled `u8` grids + flat `Vec<u8>` BFS visited arrays, deduplicating lattice-isometric `(mirror, turn)` and solid/opacity-equivalent looks for C08 while verifying every turn's rotated ladder facings and every look's block contracts. Every refusal prints `[code] <plan> (<variant>) @ <spot>: <reason>`.
- **Fails first**: load time across **632** `mork-server` test processes (`task/suite-room`) if C08 allocates `BTreeSet` per variant (201.6 ms × 632 would add ~21 wall s *guessed* and break the 158 s cap!).
- **Tests & disproof**: all **17** single-fault negative fixtures (N01–N17, each asserting exact code + plan/variant/spot) and an assertion that `validate_against_blocks` on the base set runs fast (target **< 2 ms** *guessed*, `< 0.25 s` wall across 632 server tests). Disproved if any N01–N17 slips through or load validation adds > 1 s wall to `mork-server` tests.
- **Suite cost**: ~**0.15 s** unit tests + **< 0.25 s** amortized across 632 server test loads (*guessed*).

### Commit 4: Five base-pack plans (`mork.deadvox`) & voxel `movement::step` traversal tests
- **Files**: `content/packs/mork.building-blocks.ts` (adds `wood` if `task/walls-that-hold` has not landed it), `content/packs/mork.deadvox.buildings.ts`, `content/packs/mork.deadvox.ts`, `core/src/world/buildings/walk_tests.rs`.
- **Made**: all five whole plans (`hut`, `house`, `barn`, `shop`, `block`; 176 variants *counted*, 16,658 B JSON *counted*) compiled into `base` and `measured`, plus real-step traversal tests using `mork_core::movement::step` (isolated doors with solid open leaf, gates, stairs, full ladder+hatch UP/step-off/return/DOWN, aligned & chunk-seam `[14,0,14]`, player + upright + stooping `0.7×1.48 m` bodies).
- **Fails first**: `wood` block missing before `task/walls-that-hold` merges, or `content.sh` failing a set overlay that overrides `buildings.json`.
- **Tests & disproof**: `scripts/content.sh` compiles & validates every content set; all **4,346** voxel real-step walks pass in **~55 ms** (*measured* 52.2 ms in prototype). Disproved if any door/gate/stair/ladder snags, drops into a hatch, or fails at chunk seam `[14,0,14]`.
- **Suite cost**: ~**0.10 s** (*measured* 52 ms walks + TS compile; zero servers; `servers.txt` untouched).

---

## Before main

*(Playable world on `task/playable-ground` can start without Commits 5–7; each lists its play cost if deferred.)*

### Commit 5: Counting & drawing CLI (`tools/buildings-count`)
- **Files**: `tools/buildings-count/Cargo.toml`, `tools/buildings-count/src/{main.rs, counts.rs, draw.rs}`, `Cargo.toml` (workspace member).
- **Made**: standalone tool reading compiled `buildings.json` + `blocks.json` to emit `Mesher` fine/coarse faces, best/worst pages, door totals, `F1Fill`/`F1Strp`/`F2Wrng`, and to-scale SVG storey/section drawings.
- **Play cost if deferred**: no automated regression report for page budgets, 1 m far-cell stripes, or visual storey audits when new plans or mods are added.
- **Tests & disproof**: unit test asserting `F1Fill == 0` and `F1Strp_outer_half == 0` across all 10 base layouts. Disproved if any layout reports `F1Fill > 0`.
- **Suite cost**: ~**0.20 s** (*guessed*, 10 layouts meshed in `core` without servers).

### Commit 6: Faceted-ground real-step traversal tests *(gated on `task/facet-body` steps 4b & 5, `task/moving-zombie`, and `slice/buildings` §3 entrance steps)*
- **Files**: `core/src/world/buildings/facet_walk_tests.rs`.
- **Made**: drives the exact same isolated two-way walks (every exterior door/gate from sloped faceted ground over entrance steps/landings, every stair, and every ladder+hatch) through the faceted movement step for both player (`0.6×1.8 m`) and content-driven stooping zombie (`0.7×1.48 m`).
- **Play cost if deferred**: snags at facet-to-slab entrances, exterior steps, or facet-step ladders are only caught manually during playtests.
- **Tests & disproof**: catches snags at facet-to-slab entrances, steps, or facet ladders; disproved if any exterior door/gate is unreachable from a `±1.0 m / -2.0 m` sloped plot or any ladder climb fails on facets.
- **Suite cost**: ~**0.15 s** (*guessed*, pure `core` test, zero servers).

### Commit 7: Measuring-host chunk-gen ratio & `suite-measure` gate *(gated on `task/suite-room`)*
- **Files**: `tools/harness/src/scenarios/` (or `core` bench harness), `STATE.md` / evidence update.
- **Made**: runs side-by-side integrated chunk generation (skipping terrain on `column_mask`) vs today's `Generator::generate_chunk` on quiet `deb19.lan` / reference machine (`rob1`), plus `mise run suite-measure`.
- **Play cost if deferred**: chunk-gen throughput on quiet reference hardware and final 158 s suite headroom remain unverified before merging to main.
- **Tests & disproof**: catches chunk-gen regressions or suite overruns on quiet hardware; disproved if integrated built-chunk ratio **> 1.05x** (bound `<= 1.0x`), open lookup **> 1.05x**, or `suite-measure` **> 158 s**.
- **Suite cost**: **0.00 s** (*counted*; measured bench / CI gate only, not in ordinary `mise run test`).
