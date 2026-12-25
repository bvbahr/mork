# Plan: playable faceted ground (`task/playable-ground`)

## Settled decisions

1. **New ground beside old.** `base.content.ts` already carries `worldgen.map` (inherited by ~25 sets), so switching on `map.is_some()` would alter existing sets and break tests. Instead add `faceted: bool` (default `false`, validated to require `map.is_some()`, hashed in `WorldgenContent::feed_structural`) to `WorldgenContent` and `MorkWorldgen` (`u8`). Non-faceted sets stay bit-for-bit unchanged; only the new set sets `faceted: true` (and `ramp_cap = 0`). The two diverge at six sites: worldgen (`Generator` + `PointReader`), `ChunkGround` storage beside chunks (`Residency`, `Replica`), body step/queries (`sim.rs`, `actors.rs`, `predict.rs`, `remotes.rs`), aim/build (`build.rs`), meshing (`mesh.rs`, `terrain.c`), and multi-voxel edit dispatch. *Throwaway:* the `faceted` flag and branch (deleted with old worldgen and `world/slope/` before main); saves touching 25 sets now.
2. **Squares.** Retain `shared.map()` on both client (`capi::actors::Actors::map` / `CoreApi::content_map`) and server (`ServerOptions::map`). Hide squares behind concrete `MapSquares`, constructed with `(map, seed)` (welcomed or saved seed) and exposing `map()` + `seed()` so generation callers ask it and nothing else. `with_square<R>(&self, sq: Square, f: impl FnOnce(&BuiltSquare) -> R) -> Option<R>` never builds on the caller's thread: if `sq` is cold it queues `sq` for a worker (`take_requested`/`build_square`) and returns `None` immediately; `warm(&self, sq)` alone builds synchronously before tick 0. A chunk waiting for its square — edited chunks included — is not yet resident and goes through workers; a far mob whose square is cold stays put for that turn; `ChunkStore`'s `block_at` and `column_top` go through the same map sampler. MVP fills `MapSquares` with an on-demand `RwLock<BTreeMap<Square, Arc<BuiltSquare>>>` (heap-allocated `Builder`; `BuiltSquare` pairs `List` with deterministic stand-in `Vec<House>`). *Throwaway:* on-demand table inside `MapSquares`; saves blocking MVP on `task/square-table`.
3. **Voxel word (`D-WAOXUGTAMGD2HA2M`).** Unchanged 16-bit `Voxel`: one shared `ground::voxel_mark(voxel, table)` decodes `RampMode::Default`/`On(_)` -> `None`, solid `(block, Off)` -> `Some(Mark::Whole)` (placed solid, ground made whole, house walls/slab/window), and non-solid `(block, Off)` -> `Some(Mark::Nothing)` (air, dug ground, cleared sliver, house interior, ladders/non-solid lamps — preserving the voxel word for drawing and climbing). `chunk_ground_from(nodes, blocks, table)` and every edit/reload path use it. **Zero** wire, save codec, chunk-hash, or `Replica` slot changes (`MapContent` + `faceted` already sit in structural identity).
4. **Multi-voxel edits (<=7 voxels across <=4 chunks).** `Build` stays 1 `VoxelPos` + `Look` on the wire; both sides call pure `build::plan_faceted` for deterministic `EditPlan` (`MAX_EDIT_VOXELS = 7`, `MAX_EDIT_CHUNKS = 4`). One shared `ground::sliver_owner` (`SLIVER_SIDES`: below, `-x`, `+x`, `-z`, `+z`, above) + `sliver_block` (surface fallback when owner chunk is unloaded; never discard a sliver whose own sample is air) governs mesh colour, ray target, and edits alike. Server pre-checks all targets (bounds, held, store room) before mutating any, then commits all edits in one tick (same for mob bashing). Prediction holds owned `predict::PatchedGrounds` copies of resident `ChunkGround`s touched by active edits, patches their marks before replay, and lends `&ChunkGround` out; overlay worker jobs copy the source slot's nodes (as they carry seed 0); prediction sizes overlay records for 7 writes across 4 chunks per build and declines prediction where no room remains. *MVP cut:* keep `BuildOutcome` reporting the primary chunk's single `version`. *Rare fault:* if a cross-border edit (~1/8 of faces) drops a neighbour's `Edits` packet (2% loss -> ~0.25% of edits) while the primary lands, the neighbour shows a stale sliver for ~1–2 s until `Digests` heals it. *Throwaway:* single-version retirement in `Builds`; saves wire protocol churn in MVP.
5. **Mesh (`mesh.rs` + `terrain.c`).** Widen `Quad([u32; 3])` to `Quad([u32; 4])` (`MORK_QUAD_WORDS = 4` in `capi/src/state.rs`, all 3-word readers updated in Commit 0; GPU pages ~816 MiB <= 1 GiB assert). Built cubes, coarse faces, ladders and old `SLOPED` slopes keep words `0..3` unchanged with `w3 = 0`. Facet/cut triangles set `SLOPED` (`w1` bit 31), `face` (`w1` bits `28..31`, for crack UV projection), and `FACET = 1 << 31` in `w3` (the spare 124th payload bit, clear on all existing quads); the remaining 123 bits pack cell (6b), 3 vertices × 3 coords × 9b (1/64-voxel cell-relative `0..=256`, exact across borders), block (11b), 3×8b smooth light, and `cut` (1b) = 123b. `Mesher<S: Store>::mesh_faceted` is generic over `S: Store`, takes `&LightVolume<S>`, `&ChunkGround`, `[Option<&ChunkGround>; 6]`, `level: usize`, and `&mut impl Gather<Quad>`, reading `ChunkGround`'s exposed depths and masks. Drawn via the same 4-vertex strip (`v3 = v2` degenerate); VS computes exact flat normal `cross(p1-p0, p2-p0)` and reuses `INTERIOR` shading, while `Quad::facings()` returns all 1..3 non-zero sign bits of that normal so `pages.rs` and `terrain_cull.c` need zero changes. *Draw distance:* 64 cells/chunk emit ~40–80 natural tris, so facets render at cell resolution out to full view while buildings use existing coarse cubes (`level`). *Borders:* `ChunkGround` holds 5×5×5 nodes (0 neighbours for natural facets); cuts and light reuse `MeshJob`'s existing 6/27 neighbours. *Trial `shape.rs` fix:* drop `HashMap` welds, `f64`, ear-clipping, and per-polygon `Vec`s; skip `solid`/`open` cells by bitmask, clip convex tet faces on stack `[ [f32; 3]; 12 ]` arrays, fan-triangulate straight into `Mesher` scratch (zero heap allocs, `D-PSG42SGCEEZ762OS`).
6. **Light, sky, sight, sound, hunts.** *Keep reading sampled voxels (right enough for MVP):* `sky.rs` (`column_top`, tunnels dark inside), `light.rs` + carried lights + `cone.rs` (<=0.5 m step near steep banks), `perception.rs` (<=0.25 m crest peek), `hearing.rs` (pure distance), `nav/graph.rs` (voxel walkability + near mobs take `facets::step`). *Must change:* player/near-mob step/spawn/rejoin/promote (`facets::*`), aim/dig/place (`facets::ray` — note: **no shooting exists on main**; `facets::ray` will serve it too), far mobs `PointReader` (`reduced.rs`), `Mesher::has_faces` (sliver-only chunks), and `bashing.rs` sliver clearing.

## Commit 0 — The seam (small, reviewed before Lines A/B/C branch)
Files: `core/src/world/map/{mod,list}.rs`, `core/src/content/worldgen*.rs`, `core/src/world/worldgen{,/reader}.rs`, `core/src/world/store.rs`, `core/src/movement/facets/{mod,chunk}.rs`, `core/src/world/ground.rs` (new), `core/src/build.rs`, `core/src/world/mesh{,.rs,/tests.rs}`, `core/src/session.rs`, `core/src/replica.rs` (`chunk_ground` stub), `core/src/predict{,.rs,/view.rs}` (`PatchedGrounds`), `capi/src/{actors,state}.rs` (`MORK_QUAD_WORDS = 4`, retained map + header regen), `server/src/{server,block,main}.rs` (`ServerOptions::map`).
```rust
// core/src/content/worldgen.rs & core/src/world/worldgen.rs
// WorldgenContent { pub faceted: bool, .. } ; MorkWorldgen { pub faceted: u8, .. }
impl MorkWorldgen { pub const fn is_faceted(&self) -> bool; }
// core/src/world/map/{mod,list}.rs
pub struct OnRoad { pub kind: usize, pub away: i64, pub height: i64 }
pub struct PlaceSpot { pub at: Spot, pub height: i64, pub level_radius: i64, pub crossroads: bool }
pub struct LoneSpot { pub at: Spot, pub sides: [i64; 2], pub before: Spot, pub floor: i64, pub door: u8 }
impl List {
    pub fn nearest_road(&self, x: i64, z: i64, within: i64) -> Option<OnRoad>;
    pub fn tread(&self, map: &Map, x: i64, z: i64) -> Option<OnRoad>;
    pub fn own_place(&self) -> Option<PlaceSpot>;
    pub fn lone_buildings<'a>(&'a self, map: &'a Map) -> impl Iterator<Item = LoneSpot> + 'a;
}
// core/src/movement/facets/chunk.rs: ChunkGround derives Clone; exposes nodes, cell_depths, depth_at, dug_mask, whole_mask, solid_cells, open_cells, holds_ground, sliver.
// core/src/world/ground.rs
pub const SLIVER_SIDES: [[i32; 3]; 6];
pub enum SliverOwner { Owned(VoxelPos), Unloaded(VoxelPos) }
pub struct AdjacentGround<'a> { pub centre: ChunkPos, pub ground: &'a ChunkGround, pub adj: [Option<&'a ChunkGround>; 6] }
pub struct House { pub min: [i32; 2], pub size: [i32; 2], pub base: i32, pub storeys: i32, pub door: u8, pub hash: u64 }
pub struct BuiltSquare { pub list: List, pub houses: Vec<House> }
#[derive(Clone)] pub struct MapSquares(/* Arc<Inner> */);
impl MapSquares {
    pub fn new(map: impl Into<Arc<Map>>, seed: u64) -> Self;
    pub fn map(&self) -> &Map;
    pub fn seed(&self) -> u64;
    pub fn square_of(pos: ChunkPos) -> Square;
    pub fn square_of_voxel(x: i32, z: i32) -> Square;
    pub fn with_square<R>(&self, sq: Square, f: impl FnOnce(&BuiltSquare) -> R) -> Option<R>; // nonblocking; queues on miss
    pub fn request(&self, sq: Square);
    pub fn take_requested(&self) -> Option<Square>;
    pub fn warm(&self, sq: Square); // synchronous build (startup/spawn before tick 0 only)
    pub fn build_square(&self, sq: Square); // worker build
}
pub fn voxel_mark(voxel: Voxel, table: &MorkBlockTable) -> Option<Mark>;
pub fn sliver_owner(ground: &impl facets::Ground, v: VoxelPos) -> SliverOwner;
pub fn sliver_block(owner: SliverOwner, read_block: impl FnOnce(VoxelPos) -> Option<MorkBlockId>, fallback_surface: MorkBlockId) -> MorkBlockId;
pub fn chunk_nodes(map: &Map, sq: &BuiltSquare, seed: u64, pos: ChunkPos) -> [i16; facets::NODES];
pub fn chunk_ground_from(nodes: [i16; facets::NODES], blocks: &Blocks, table: &MorkBlockTable) -> ChunkGround;
pub fn generate_map_chunk(wg: &MorkWorldgen, table: &MorkBlockTable, map: &Map, sq: &BuiltSquare, seed: u64, pos: ChunkPos, out: &mut Blocks) -> ChunkGround;
pub fn map_block_at(wg: &MorkWorldgen, map: &Map, sq: &BuiltSquare, seed: u64, v: VoxelPos) -> MorkBlockId;
pub fn map_column_top(wg: &MorkWorldgen, map: &Map, sq: &BuiltSquare, seed: u64, x: i32, z: i32, opaque: impl Fn(MorkBlockId) -> bool) -> i32;
// core/src/build.rs
pub const MAX_EDIT_VOXELS: usize = 7;
pub const MAX_EDIT_CHUNKS: usize = 4;
pub struct VoxelEdit { pub at: VoxelPos, pub voxel: Voxel }
pub struct EditPlan { pub edits: [Option<VoxelEdit>; MAX_EDIT_VOXELS], pub len: u8 }
pub fn aim_faceted(h: &MorkHabitus, t: &MorkBlockTable, feet: &MorkPosition, look: Look, ground: &impl facets::Ground, voxel: impl Fn(VoxelPos) -> Option<Voxel>) -> Option<Aim>;
pub fn plan_faceted<'a>(h: &MorkHabitus, t: &MorkBlockTable, build: Build, actor: &ActorState, ground: &impl facets::Ground, voxel: impl Fn(VoxelPos) -> Option<Voxel>, actors: impl Iterator<Item = (&'a MorkHabitus, &'a ActorState)>) -> Result<EditPlan, Denied>;
// core/src/world/mesh.rs, replica.rs & predict/view.rs
pub struct Quad(pub [u32; 4]);
pub const FACET: u32 = 1 << 31; // word 3 bit 31, clear on plain/coarse/ladder/old slopes
impl Quad {
    pub fn facet(cell: [usize; 3], verts: [[u16; 3]; 3], block: MorkBlockId, face: usize, lights: [u8; 3], cut: bool) -> Self;
    pub fn is_facet(self) -> bool;
}
impl<S: Store> Mesher<S> { pub fn mesh_faceted(&mut self, vol: &LightVolume<S>, ground: &ChunkGround, adj: [Option<&ChunkGround>; 6], level: usize, out: &mut impl Gather<Quad>); }
impl Replica { pub fn chunk_ground(&self, at: ChunkPos) -> Option<&ChunkGround>; }
pub struct PatchedGrounds { .. } // owned patched ChunkGround copies for Overlaid::chunk
```
*Commit 0 bodies:* map accessors, `voxel_mark`, `chunk_ground_from`, `sliver_owner`/`sliver_block`, map retention on client & server, 4-word `Quad` + `FACET` bit, and `ChunkGround` readers are real; `generate_map_chunk`/`map_block_at`/`map_column_top`/`chunk_nodes`/`aim_faceted`/`plan_faceted`/`mesh_faceted`/`chunk_ground` are simple/stubbed. `mise run check` stays green on all main sets.

## Parallel lines (suite budget: < 1.5 s added total; no new `servers.txt` entries; `mise run check` green per commit)

### Line A — World & Server
- **A1 (Map chunks & columns):** `core/src/world/ground.rs`, `core/src/world/worldgen{,/reader}.rs`, `core/src/world/store.rs`. Implement `MapSquares` (nonblocking `with_square` + worker `build_square`/`take_requested`, `warm`), `chunk_nodes` (25-column `Foot` cache, `i16` clamp), `generate_map_chunk` (sampled voxels, surface/subsurface/rock from `worldgen.roles`, road treads from `Map::roads`, open tunnels, stand-in houses with `Off` marks per `look_map.rs` decoded via `voxel_mark`), `map_block_at`, `map_column_top`, `PointReader` nonblocking map path, and `ChunkStore` seeded reads routed through the same map sampler. *Try:* unit dump of chunk nodes + houses. *Tests (~0.2 s):* `chunk_nodes` matches `Foot::depth` across chunk borders; tunnel bore is open & house interior/ladder decode to `Mark::Nothing`. *Risk:* `i64`->`i16` depth overflow or house door/floor height mismatch vs `Foot`.
- **A2 (Server residency & generation):** `server/src/{residency.rs,generation.rs,storage.rs,desk.rs,sim.rs}` (wiring only). Store `ChunkGround` beside resident chunks (`impl facets::Ground`), feed `Option<MapSquares>` to generation workers + `SkyStore` + `ChunkStore`, warm spawn squares before tick 0, queue chunks (including edited chunks loaded from store) through workers whenever their square is cold so residency never stalls the sim thread, update `ChunkGround` marks via `voxel_mark` on `edit`, and rebuild from `chunk_ground_from(..., &table)` on disk load. *Try:* start `mork-server --content new-ground`, client connects (voxel view). *Tests (~0.2 s):* `Residency` refreshes `ChunkGround` mark bits on edit; saved dug/built chunk reloads identical `ChunkGround` on rejoin; cold square never blocks residency. *Risk:* `Builder` (61 KiB) placed on worker stack -> heap-box it; stale `ChunkGround` after edit.
- **A3 (Server body, mobs & multi-edit):** `server/src/{actors.rs,sim.rs,sim/bashing.rs,sim/reduced.rs,residency/step_box.rs}`. Switch `spawn_state`, `rejoin_state`, mob promotion (`promote` checks `facets::overlaps`/`rests_on`), `step_player` (walk via `facets::step`, climb/fly keep fallback until `task/facet-body` merges in), `step_mob` (`step_jumping`), `reduced.rs` (`PointReader::try_block` — far mob stays put for that turn when its square is cold), atomic multi-voxel `Sim::build` (`plan_faceted`), and `bashing.rs` sliver clear (`sliver_owner`). *Try:* walk, jump, dig, build, save/rejoin, and get chased on server. *Tests (~0.3 s):* server multi-voxel dig clears owned slivers atomically; far-mob `reduced` height matches `ChunkGround` surface and holds on cold square. *Risk:* spawn/rejoin `overlaps` loop failing on steep road bank; mob promotion drop.
- **A4 (Content set & launcher):** `content/sets/new-ground.content.ts`, `scripts/play-new-ground.sh`, `mise.toml`. Overlay `base` with `faceted: true`, `ramp_cap: 0`, spawn on a scenic road near village + tunnel, zombies nearby; one command builds, serves, opens 1 or 2 clients (`--player-dir` per client). *Try:* `mise run play-new-ground 2`. *Tests (~0.1 s):* `mise run check` validates `new-ground` pack. *Risk:* spawn coordinates landing inside a stand-in house -> pick open road spot from `spots.rs` logic.

### Line B — Client Mesh & Drawing
- **B1 (4-word `Quad` & shader):** `core/src/world/mesh.rs`, `client/src/terrain.c`. Implement `Quad::facet` bit-packing, `Quad::facings` returning all 1..3 normal sign bits (keeps `pages.rs` & `terrain_cull.c` unchanged), and `terrain.c` VS unpacking (`FACET` branch: 9b coords -> cell+chunk pos, `cross` normal, smooth light, crack UV on `cut`). *Try:* synthetic facet triangle renders lit in client. *Tests (~0.1 s):* `Quad::facet` round-trips coords/block/lights/face & `facings` bits; `static_assert` GPU budget passes. *Risk:* winding order flipped (back-face culled) or crack UV orientation on vertical cuts.
- **B2 (Facet mesher & client `ChunkGround`):** `core/src/world/mesh/facets.rs` (new), `core/src/world/mesh.rs`, `core/src/{replica.rs,workers.rs,session.rs}`, `capi/src/state.rs`. Port `look_ground/shape.rs` to zero-alloc stack-clipped cell mesher (`mesh_faceted` + `has_faces_faceted` sliver check, using shared `sliver_owner`/`sliver_block` so slivers never drop on air samples or unloaded owners); attach `MapSquares` in `CoreApi`/`Workers` from `content_map()` + welcomed seed (dropped cleanly on `end_session`, never raw-leaked inside `Session` arena), build `ChunkGround` on core workers (overlay jobs copy the source slot's nodes because they carry seed 0), store in `Replica`, update marks via `voxel_mark` on chunk edits/overlays. *Try:* **FIRST MOMENT TO LOOK (with A1+A2+A4+B1+B2)** — walk/fly over roads, tunnels, and stand-in houses in faceted terrain! *Tests (~0.3 s):* zero-alloc facet mesh emits closed surface with no cracks across cell/chunk borders; sliver-only chunk passes `has_faces_faceted`. *Risk:* T-junction pinholes where marked voxel meets unmarked cell (mitigate: clip at exact 1/64 grid) or `ChunkGround` missing when worker races `Replica` edit.
- **B3 (Aim outline & pipelines polish):** `client/src/block_mark.c`, `core/src/world/mesh/facets.rs`. Ensure highlight box, cracks on cut faces, and ladders beside facets draw cleanly without z-fighting. *Try:* aim at sloped ground, dug cuts, and ladders. *Tests (~0.0 s):* manual visual check + `mise run check`. *Risk:* `block_mark` clipped inside steep slope (keep existing voxel wireframe for MVP).

### Line C — Body in Prediction, Digging & Building
- **C1 (Facet ray & edit rules):** `core/src/movement/facets/ray.rs` (new), `core/src/build.rs`. Exact ray-vs-tet/cube hit (`aim_faceted`) + `plan_faceted` (port `look_ground/rules.rs`: dig + <=6 owned slivers, place + <=2 unmarked filled voxels, actor-overlap check via `facets::overlaps`). *Try:* unit ray hits match drawn facets. *Tests (~0.2 s):* ray hits slope + sliver + tunnel roof; dig clears slivers & place makes natural ground whole across chunk border. *Risk:* ray/mesh disagreement on `depth == 0` tie (both strictly use `i16` `ChunkGround`, `depth > 0`).
- **C2 (Client prediction on facets):** `core/src/predict{,.rs,/view.rs}`, `capi/src/walking.rs`. Implement `facets::Ground` on `ReplicaTerrain`/`Overlaid`; `Predictor` uses `facets::step` (matching server A3), `aim_faceted`, and `plan_faceted`. *Try:* walk/jump on faceted ground with zero server correction rubberband. *Tests (~0.1 s):* server & client `facets::step` produce identical feet on sloped chunk. *Risk:* `Replica` chunk absent during early prediction -> hold velocity as today.
- **C3 (Multi-voxel build prediction & remotes):** `core/src/predict/{builds.rs,view.rs}`, `core/src/replica/shown.rs`, `core/src/session.rs`, `capi/src/{walking.rs,remotes.rs}`. Widen `Builds::Entry` to `[Option<VoxelEdit>; MAX_EDIT_VOXELS]`, size overlay voxel records for 7 writes per build and chunk-state reservations for 4 chunks (declining prediction when no room remains), populate owned `PatchedGrounds` copies before replay so `Overlaid` lends `&ChunkGround` out, sync overlays across up to 4 chunks, retire on primary chunk version; wire `remotes.rs` `carry_fallen` to `facets::Ground`. *Try:* dig/place across chunk border with instant visual + zero flicker for 2 players. *Tests (~0.1 s):* predicted 7-voxel border dig overlays and retires cleanly. *Risk:* overlay chunk missing in `Replica` -> skip gracefully, remesh on arrival.

## Coordination, visuals hook-in & performance guards
- **First moment one can look:** after **A1 + A2 + A4 + B1 + B2** (standing/flying in `play-new-ground` seeing roads, tunnels, houses, even before A3/C1–C3).
- **Shared files:** `ground.rs` (C0 sigs, Line A impl); `build.rs` (C0 sigs, Line C impl, Line A calls); `replica.rs` (C0 stub, Line B owns storage, Line C reads); `capi/src/state.rs` (Line B `session_begin`/`end`, Line C `aim`/`pump`).
- **Next-version visuals hook-in:** haze & sun shadows -> `client/src/terrain.c` FS + `sky.c`; rough-hewn cuts -> `mesh/facets.rs` vertex perturbation before 1/64 quantize; trees/rocks -> `BuiltSquare` placement + instanced pass; models/zombie -> asset pack + `actors_render.c`.
- **Likely slow paths (counts & cheap fixes):** (1) 20 ms first square on hot thread -> build on workers + warm spawn; (2) `List::foot` called 125×/chunk -> compute `5×5 = 25` columns once/chunk (5× less work); (3) `tread` per voxel (4096/chunk) -> query only exposed surface columns (<=256/chunk); (4) heavily dug chunks (~3k tris) -> skip `solid`/`open` cells via bitmasks & enforce `MAX_QUADS`.

## Before main
- Squares table & pace (`task/square-table`): hitch or unbounded RAM on long walks -> `task/square-table`.
- Worst square & map step 1b fixes: 20+ ms square spikes & edge-case layouts -> `task/map-squares`.
- Gully, long runs, edit agreement, body gate & ladders/flight on facets: steep gully snags, rare edit drift, climb/fly parity -> `task/facet-body`.
- Horde measured runs (ask horde lead) & `nav` walkability on facets: mobs pick routes a steep facet refuses -> `slice/horde`.
- Terrain 7 ms budget with cracks & lamps (`D-CBCY4M2MH23FPM7A`): 4-word `Quad` adds 33% SSBO bandwidth -> `slice/faceted-ground`.
- Multi-chunk `BuildOutcome` wire atomicity: ~0.25% cross-border edits under 2% loss show ~1 s sliver until digest repair -> `slice/faceted-ground`.
- Light, `perception` & `cone` against facets vs sampled voxels: <=0.5 m light leak or crest sight peek -> `slice/faceted-ground`.
- Delete `faceted` seam flag, old worldgen, and `world/slope/`: temporary dual-path code -> `slice/faceted-ground`.
- Next-version visuals (haze, sun shadows, rough-hewn cuts, trees, models, new zombie): plain stand-in look only -> look/visuals units.
