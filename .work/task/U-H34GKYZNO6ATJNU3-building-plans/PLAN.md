# Build Plan — Building Plans (`task/building-plans`)

Each commit leaves `mise run check`, `mise run analysis`, and `mise run test` green, touches zero files in today's `core/src/world/worldgen.rs` 64 m plots (no stopgaps), and stays inside the **158 s** suite cap (`task/suite-room`). Every doorway stands open (emits air) in this first playable version while operable doors stay in `slice/doors`, so this milestone proves walking, stairs, ladders and building layout in the new world, not siege hold. Pitched roofs build in steps of ordinary blocks; slanted blocks are laid over the same steps later, in work of their own.

Commits 1–5 put the five playable buildings into the new world (`task/playable-ground` after its Line A commits A1–A4); Commits 6–8 are **Before main**.

## Cut anew on 2026-12-26
The check of the fixes (`gpc21:/opt/coding/share/mork/building-plans/verify.md`) settled nine of the review's eleven points. The two that are open are about putting the buildings into the world, so the build is two pieces now, each with its own review. Where this part and the commits below differ, this part holds.

| Piece | What | Waits on |
|---|---|---|
| **1. The format and the five** | commits 1 to 4 | nothing |
| **2. Into the world** | commit 5, as mended here | piece 1; the three lines of `task/playable-ground` joined |

**Commit 3** leaves out N20. An even floor and even storeys already make the lowest course of a roof even (C03), so no plan can break that rule alone. The rule for the overhang stays with a fixture of its own.

**Commit 5** takes `slice/buildings`' DESIGN.md §3 whole, so that nobody finds a ledge or a bank of earth at an open door:
- *Steps come with it and don't wait for commit 7.* Every outer door gets a landing of 1 m and as many steps as the ground before it asks for. They are part of the building: marked, inside its square, and with their air cleared.
- *A place that doesn't work is given up.* The ground lies at most 1.0 m over the floor and 2.0 m under it, and a player's body walks to every outer door over the real facets. Otherwise the next spot is tried, four for a lone building.
- *A lone building's variant is chosen where its place is chosen,* in `map/lone.rs`, by way of `map/list.rs`, and its entry carries it. `build_houses` picks only for places with several buildings.
- *Two more readers of a house's size change with it,* `server/src/actors.rs` and `server/src/sim/reduced.rs`: they ask the building for its whole box, overhang and landings too. `server/src/residency.rs` takes the new `MapSquares::new`.

## Part A — Playable five buildings in the new world

### Commit 1: `buildings.json` schema, `SharedContent`, `PROTOCOL_SOURCES`, and valid root packs
- **Files**: `core/src/content/buildings.rs` (`Identified`, `Structural`, `MAX_STRETCH_BANDS_PER_AXIS = 2`), `core/src/content/buildings/tests.rs`, `core/src/content/mod.rs`, `core/src/content/shared.rs` (`FILES` 7→8), `core/src/content/shared/tests.rs`, `core/src/identity.rs` (`STRUCTURAL_SOURCES` 6→7, `MorkContentIdentity::of`), `core/src/protocol.rs` (`PROTOCOL_SOURCES` 17→18), `content/lib/buildings.ts`, `content/packs/mork.test.ts`, `content/packs/mork.deadvox.ts`.
- **Made**: `BuildingsContent` (`SharedFile`, `Structural`, `Identified`), strict `named.rs` serde (`deny_unknown_fields`, externally tagged enums), capacity bounds (`D-PSG42SGCEEZ762OS`) including `MAX_STRETCH_BANDS_PER_AXIS = 2`, TS types mirroring `types.ts`, and valid minimal building content in **both root packs** (`mork.test` and `mork.deadvox`, using already-present blocks such as `stone`/`brick`/`glass` so all 77 content sets compile and pass validation immediately). Actual compiled payload as written by `tools/content/src/lib.rs` (pretty-printed JSON): `buildings.json` is **35,114 B** (*counted*) once Commit 4 lands the five plans, bringing the 8-file base payload to **44,266 B** on this branch / **49,340 B** with `worldgen.map` (*counted*, well under the **65,536 B** quarter-cap).
- **Fails first**: `protocol.rs`'s `PROTOCOL_SOURCES` / `STRUCTURAL_SOURCES` agreement test if `buildings.rs` is omitted, `shared/tests.rs` cut-short test (`"items.json: "` → `"buildings.json: "`), or any of the 77 content sets if a root pack lacks valid `buildings.json`.
- **Tests & disproof**: serde round-trip, unknown-field & bad-tag refusals, capacity & `MAX_STRETCH_BANDS_PER_AXIS` overflow refusals, `scripts/content.sh` compiling all sets, and `the_base_set_is_under_a_quarter_of_what_a_payload_holds` (`< 65,536 B`). Disproved if any `named.rs`, `protocol.rs`, `identity.rs`, or content-set check fails.
- **Suite cost**: ~**0.05 s** (*guessed*, pure `core` unit tests, zero servers).

### Commit 2: Compiled `CompiledLibrary`, deterministic expander & per-voxel building sampler
- **Files**: `core/src/world/buildings/mod.rs` (`compile.rs`, `expand.rs`, `tests.rs`), `core/src/world/mod.rs`.
- **Made**: integer-only (`#![deny(clippy::float_arithmetic)]`) `CompiledLibrary` (**9,156 B / 8.94 KiB** for 5 plans *counted*) and `PlacedBuilding` (**60 B** `Copy` *counted*), with **no separate spatial index** and **no whole-column mask**. Exposes the exact seam `ground.rs` calls in Commit 5:
  - `CompiledLibrary::compile(&BuildingsContent, &BlocksContent) -> CompiledLibrary`
  - `CompiledLibrary::pick_variant(plan_idx, seed, turn_override) -> VariantSpec` — resolves layout, look, stretches (`<= 2`/axis), mirror, turn, turned footprint `(out_w, out_d)`, `overhang`, `slab_depth`, `foundation_max_depth`, `lowest_roof_y`, and **real exterior entrance approach cells** *before* placement picks `(ox, oy, oz)`.
  - `CompiledLibrary::place(spec, even_origin) -> PlacedBuilding` — binds even `(ox, oy, oz)` where `oy` is the walking floor (1 voxel above slab at `oy - 1`) and stores the overhang+approach bounding box for chunk overlap checks.
  - `CompiledLibrary::sample_voxel(&PlacedBuilding, wx, wy, wz, col_ground) -> Option<MorkBlockId>` — returns `Some(block)` for built blocks, `Some(AIR)` for cleared interior/loft/approach air, and `None` strictly outside the building's envelope (above roof, below `col_ground`/foundation bottom, outside footprint/overhang) so `ground.rs` writes `Voxel::new(block, RampMode::Off)` for `Some` and leaves natural faceted ground untouched for `None`.
- **Fails first**: inverse quarter-turn on negative overhang coordinates (`-1..-overhang`), un-stretch anchor drift on bulkheads/loft windows, or foundation returning `Some` below `col_ground`.
- **Tests & disproof**: bit-for-bit agreement between `sample_voxel` and reference `ExpandedVariant::voxel_at` across all 4 turns × mirror × stretches × slopes (including `None` above roof and below foundation), cross-run seed stability, zero-float lint. Disproved by any single-voxel mismatch.
- **Suite cost**: ~**0.08 s** (*guessed*, pure `core` unit tests, zero servers).

### Commit 3: Fast compiled load validator (C01–C09) & 20 negative fixtures
- **Files**: `core/src/content/buildings/validate.rs`, `core/src/content/buildings/negatives_tests.rs`, `core/src/content/shared.rs` (calls `buildings.validate_against_blocks(&blocks)` in `SharedContent::from_payload`).
- **Made**: checks C01–C09 over compiled `u8` grids + flat `Vec<u8>` BFS visited arrays, deduplicating lattice-isometric `(mirror, turn)` and solid/opacity-equivalent looks for C08 while verifying every turn's rotated ladder facings and every look's block contracts. Includes all fix-round checks:
  - **C01/C03 stretch bound**: refuses `> MAX_STRETCH_BANDS_PER_AXIS` (3rd stretch band on one axis).
  - **C08 continuous per-flight stair check**: verifies bidirectional `2×2×4` traversal along **each stair flight's own steps and landings** (`lower_landing -> rise 1..H-1 -> upper_landing` with open door leaves solid), not merely global reachability of endpoints.
  - **C09 pitched-roof parity check**: verifies that the lowest course of every pitched roof stands at an even height (`lowest_course_y % 2 == 0`, so `oy + lowest_course_y` is even for every plan, storey count and turn) and for `1:1` roofs `(lowest_course_y + overhang) % 2 == 1` so future slanted blocks align with 1 m coarse slope detection.
  - Every refusal prints `[code] <plan> (<variant>) @ <spot>: <reason>`.
- **Fails first**: load time across **632** `mork-server` test processes if C08 allocates `BTreeSet` per variant, or a broken stair hidden behind an alternate working stair.
- **Tests & disproof**: all **20** single-fault negative fixtures (original **N01–N17** plus **N18** third stretch band on one axis → C01/C03, **N19** broken stair flight with an alternate working stair between the same storeys → C08, **N20** pitched roof whose lowest course is at an odd height → C09; each asserting exact code + plan/variant/spot). **No upper bound on wall time in any test** (`AGENTS.md`, `scripts/wall-check.sh`); print the validation duration as a figure for the measured run (`Before main`, Commit 8). Disproved if any N01–N20 slips through.
- **Suite cost**: ~**0.15 s** unit tests + **< 0.25 s** amortized across 632 server test loads (*guessed*).

### Commit 4: Five base-pack plans (`mork.deadvox`) & voxel `movement::step` traversal tests
- **Files**: `content/packs/mork.building-blocks.ts` (adds `wood` if `task/walls-that-hold` has not landed it), `content/packs/mork.deadvox.buildings.ts`, `content/packs/mork.deadvox.ts`, `core/src/world/buildings/walk_tests.rs`.
- **Made**: all five whole plans (`hut`, `house`, `barn`, `shop`, `block`; 176 variants *counted*, **35,114 B** pretty JSON *counted* — with Block 4- and 5-storey stairs reaching the last inhabited floor and Barn's east loft window moved beside the hatch at `span: [10, 12]`) compiled into `base` and `measured`, plus real-step traversal tests using `mork_core::movement::step` (isolated doorways with reserved leaf solid, gates, stairs, full ladder+hatch UP/step-off/return/DOWN, aligned & chunk-seam `[14,0,14]`, player + upright + stooping `0.7×1.48 m` bodies). Doorways stand open in play; tests prove walking/climbing geometry only.
- **Fails first**: `wood` block missing before `task/walls-that-hold` merges, or `content.sh` failing a set overlay that overrides `buildings.json`.
- **Tests & disproof**: `scripts/content.sh` compiles & validates every content set (base payload **< 65,536 B**); all **4,448** voxel real-step walks pass in **~55 ms** (*measured* 50.8 ms in prototype). Disproved if any doorway/gate/stair/ladder snags, drops into a hatch, or fails at chunk seam `[14,0,14]`.
- **Suite cost**: ~**0.10 s** (*measured* 50.8 ms walks + TS compile; zero servers; `servers.txt` untouched).

### Commit 5: Put the five buildings into the new world *(after `task/playable-ground` Line A commits A1–A4; owned by the buildings' coder)*
- **Files**: `core/src/world/ground.rs` (`BuiltSquare`, `MapSquares`, `build_houses`, `Plots::room`, `ChunkHouses` → `ChunkBuildings`, `generate_map_chunk`, `map_voxel_at`, `map_block_at`, `map_column_top`), `core/src/world/map/{mod,list,lone}.rs`, `server/src/{block,server,main}.rs`, `capi/src/{actors,state}.rs`.
- **Made**: replaces `ground.rs`'s stand-in `Vec<House>` with `Vec<PlacedBuilding>` compiled from `SharedContent::buildings()` (handed to `MapSquares::new` as `Arc<CompiledLibrary>`):
  - **Variant before placement**: `build_houses` (for towns, villages, hamlets, and lone buildings) calls `CompiledLibrary::pick_variant` first so the turned footprint `(out_w, out_d)`, `overhang`, and **real exterior entrance positions** are known before choosing a plot spot.
  - **Even origin, walking floor above slab, square containment**: snaps `(ox, oz)` to **even** world coords, keeps the **entire building including roof overhang and exterior door approaches** strictly inside `[sq_min..sq_max)` (no overlap across map-square boundaries or between neighbouring buildings' envelopes), samples natural ground at the real exterior entrance(s), and picks an **even** walking floor `oy` (slab at `oy - 1`, one voxel below walking floor; pitched-roof lowest course `oy + top_y` even).
  - **Multiple buildings per chunk**: extends `ChunkHouses::collect` (`ChunkBuildings`) to enumerate **every** building whose overhang+approach AABB overlaps chunk `pos`, clipping each building to the chunk.
  - **Per-voxel `RampMode::Off` override**: `generate_map_chunk`, `map_voxel_at`/`map_block_at`, and `map_column_top` all query `CompiledLibrary::sample_voxel(pb, wx, wy, wz, col_ground)` — writing `Voxel::new(block, RampMode::Off)` (decoded via `voxel_mark` to `Mark::Whole` for solid blocks and `Mark::Nothing` for cleared interior/approach air and ladders) where `Some`, and leaving natural faceted ground untouched where `None` (above roof, below foundation bottom / natural ground, outside envelope).
- **Fails first**: building overhang clipped at a map square edge, `map_voxel_at` / `map_column_top` disagreeing with `generate_map_chunk` on a slope because `col_ground` differed, or an exterior door opening into a dirt bank when placed on a slope.
- **Tests & disproof**:
  1. **Outer entrance reachability**: every exterior door and gate of every placed building across sample town/village/lone squares is reachable from natural ground (on sloped ground too).
  2. **Several buildings in one chunk**: synthetic/world test placing two buildings overlapping the same chunk and verifying both emit complete, clipped voxels.
  3. **Overhang beside a square boundary**: test verifying a pitched-roof building placed near a square edge keeps its full overhang and door approach strictly inside its owning square.
  4. **Chunk / point / column-top agreement on a slope**: test asserting `generate_map_chunk`, `map_voxel_at`/`map_block_at`, and `map_column_top` agree on every voxel of a sloped built column (including roof overhang, interior air, slab, foundation, and untouched natural earth beneath).
  5. **Even pitched-roof lowest course**: test asserting `origin` and `origin[1] + lowest_course_y` are even across all placed pitched buildings, storey counts, and turns.
- **Suite cost**: ~**0.25 s** (*guessed*, pure `core` unit tests, zero servers; `servers.txt` untouched).

---

## Before main

*(Playable world on `task/playable-ground` can start after Commit 5; each item below lists its play or author cost if deferred.)*

### First-pass limits before scanning (`piece1-verify.md`)
*(Cut out of piece 1; must land with its own review before the branch merges to main, when a client joins unknown servers.)*
- Three findings from `piece1-verify.md` share one fault: hostile or broken content is measured while already being scanned and copied (unbounded bulkhead grid copied into every compiled roof before the 1 MiB library cap is counted; loft window far outside the building reported and still scanned; unbounded stretch name copied into every repeat).
- **Fix**: one first pass over the parsed file that bounds every count, text length, and coordinate and refuses before any other check runs, letting later checks trust those bounds and dropping redundant one-off early exits.
- How it can be shown wrong: for each count, length and coordinate in the schema, a file with the greatest value that the format can hold is refused in the first pass, with no memory taken beyond the parsed file.

### Validator edge cases for mod authors (`F5`, `F6`, `F8`, `F9` from piece 1 format review)
*(None of the five shipped plans hits any of these; each matters when mod authors author custom plans.)*
- **F5 (ladder landing connectivity)**: two isolated 1-voxel landing cells on opposite sides of a hatch currently satisfy C05, and C08 marks the hatch top reached before requiring a usable `2×2` step-off. *Author cost*: a mod ladder that ends on two lone cells with no real step-off passes load when another route reaches the upper room, only trapping players in play.
- **F6 (open flat-roof ladder with parapet 0 or 2)**: a ladder climbing straight onto a flat roof with no bulkhead and `parapet_height` 0 or 2 is refused because the BFS grid stops at `roof_max_y + 2` before a 2 m body on the deck can clear. *Author cost*: a mod author cannot build an unenclosed roof hatch onto a low-parapet flat roof without adding a taller parapet or bulkhead.
- **F8 (stacked windows in one wall column)**: C07 stores one window vertical range per `(x, z)` wall column, so an upper window overwrites a lower window in the same column. *Author cost*: a mod wall with two windows stacked vertically can pass load while its odd-aligned lower pane silently vanishes from afar.
- **F9 (stair headroom on tall storeys)**: C04 requires clearance over every stair step up to 4 voxels above the *upper floor* rather than 4 voxels above that step's own rise. *Author cost*: a valid overhead beam high above the lower steps of a tall storey is refused as too low, preventing lawful stair layouts that meet the walking-clearance rule.

### Commit 6: Counting & drawing CLI (`tools/buildings-count`)
- **Files**: `tools/buildings-count/Cargo.toml`, `tools/buildings-count/src/{main.rs, counts.rs, draw.rs}`, `Cargo.toml` (workspace member).
- **Made**: standalone tool reading compiled `buildings.json` + `blocks.json` to emit `Mesher` fine/coarse faces, best/worst pages, door totals, `F1Fill`/`F1Strp`/`F2Wrng`, and to-scale SVG storey/section drawings. Stays after the playable version.
- **Play cost if deferred**: no automated regression report for page budgets, 1 m far-cell stripes, or visual storey audits when new plans or mods are added.
- **Tests & disproof**: unit test asserting `F1Fill == 0` and `F1Strp_outer_half == 0` across all 10 base layouts. Disproved if any layout reports `F1Fill > 0`.
- **Suite cost**: ~**0.20 s** (*guessed*, 10 layouts meshed in `core` without servers).

### Commit 7: Faceted-ground real-step traversal tests *(gated on `task/moving-zombie` and `slice/buildings` §3 entrance steps)*
- **Files**: `core/src/world/buildings/facet_walk_tests.rs`.
- **Made**: drives the exact same isolated two-way walks (every exterior door/gate from sloped faceted ground over entrance steps/landings, every stair, and every ladder+hatch) through `facets::step` for both player (`0.6×1.8 m`) and content-driven stooping zombie (`0.7×1.48 m`).
- **Play cost if deferred**: subtle snags at sloped facet-to-slab entrances or stooping-zombie exterior approaches are only caught manually during playtests.
- **Tests & disproof**: disproved if any exterior doorway/gate is unreachable from a sloped plot or any stair/ladder walk fails on facets.
- **Suite cost**: ~**0.15 s** (*guessed*, pure `core` test, zero servers).

### Commit 8: Integrated faceted chunk-gen measurement, validation timing & `suite-measure` gate *(gated on Commit 5 & `task/suite-room`)*
- **Files**: `tools/harness/src/scenarios/` (or `core` bench harness), `STATE.md` / evidence update.
- **Made**: measures actual integrated `ground.rs` chunk generation (with `BuiltSquare` + `ChunkBuildings` + per-voxel `sample_voxel` overrides) and printed `SharedContent` load validation time on the quiet measuring host (`deb19.lan`) / reference machine (`rob1`), plus `mise run suite-measure` against the 158 s budget. Decides from measured data whether any extra indexing or optimization is even needed.
- **Play cost if deferred**: integrated faceted chunk-gen throughput on reference hardware and final 158 s suite headroom remain unverified before merging to main.
- **Tests & disproof**: disproved if integrated built-chunk time breaches the reference scenario budget or `suite-measure` exceeds `TEST_PERFORMANCE_BUDGET_SECONDS` (158 s).
- **Suite cost**: **0.00 s** (*counted*; measured bench / CI gate only, not in ordinary `mise run test`).
