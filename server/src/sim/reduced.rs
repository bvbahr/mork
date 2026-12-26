//! The reduced tier: what the sim does for a mob its full tier does not step. A mob that is in the air when its box
//! is not ready falls by the shared step, with no input, over the world's own ground, held by the sim or not, and
//! is this tier's until it lands. One that stands takes turns, on which it clears a way (`walk`) and walks it a
//! place a tick.
//!
//! The full tier takes a mob back only on a turn that finds its place passes a check against held ground: once its
//! box is ready, its body is to overlap nothing solid and something is to bear it. So is every mob that is new to
//! the sim or has landed. One that nothing bears falls; one with a block in its body stands, and is asked again.
//!
//! Falls and turns go through one round over the ids, under one allowance. An edit ends the way of each mob whose box
//! it is in and makes it due, its place to be checked again.
//!
//! The tier reads ground a voxel at a time, and its one bound is how many different voxels it reads, so that what it
//! does in a tick follows from the state alone. A voxel is the same from a held chunk, from an edited one and from
//! the generator, so where it was read from decides nothing.
//!
//! `TICK_READS` bounds what a tick reads of ground the tier cannot count on to be held. It does not bound a fall
//! or a check that reads past it: that one reads what it needs, however much that is, of held chunks alone, and is
//! the only mob served in its tick.

use std::cell::RefCell;

use mork_core::content::{MAX_BODY_METRES, MorkHabitus};
use mork_core::movement::facets::{self, ChunkGround};
use mork_core::movement::{ActorState, Ladders, MorkMovementMode, MoveInput, Solids, overlaps_solid, rests_on, step};
use mork_core::world::block::{Facing, MorkBlockTable};
use mork_core::world::chunk::{Blocks, air};
use mork_core::world::coords::{EDGE, MAX_Y, MIN_Y, VOXEL_METRES};
use mork_core::world::ground::{MapSquares, chunk_ground_from, chunk_nodes, generate_map_chunk};
use mork_core::world::plants::{ColumnPlants, PlantRemovalStore, PlantRules};
use mork_core::world::store::ChunkStore;
use mork_core::world::voxel::Voxel;
use mork_core::world::worldgen::{MorkWorldgen, PointReader};
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};

use super::Sim;
use crate::actors::{Actor, ActorHandle};
use crate::block::Shared;
use crate::mobs::{Allowance, Tier, WAY_TICKS, Way};
use crate::residency::Residency;

#[cfg(test)]
mod checks;
#[cfg(test)]
mod courses;
#[cfg(test)]
mod tests;
mod walk;
#[cfg(test)]
mod walking;

/// The most voxels the tier reads in a tick, but for a tick that serves a mob over held ground, which no count
/// bounds.
pub(crate) const TICK_READS: u32 = 500;
/// The most one mob's turn reads, a tick of its fall or a check, and what must be left of the tick's for a mob to
/// be served.
pub(crate) const SERVE_READS: u32 = 128;
/// Ticks until a standing mob's next turn is due, a check it failed among them: those a way lasts (the round may
/// serve it later).
pub(crate) const ASK_AGAIN_TICKS: u64 = WAY_TICKS as u64;

/// The voxels a turn remembers having read are told apart by their place in a span of this many voxels, across and
/// up; two that share a place are read again, and counted again. A span is wider than the widest box lies on, so
/// that the voxels a box meets in a layer are each counted once.
const SPAN_ACROSS: usize = 16;
const SPAN_UP: usize = 16;
const REMEMBERED: usize = SPAN_ACROSS * SPAN_ACROSS * SPAN_UP;

const _: () = assert!(MAX_BODY_METRES / VOXEL_METRES + 1.0 < 16.0, "a box lies on fewer voxels than a span holds");

/// A voxel a turn has read.
#[derive(Clone, Copy)]
struct Read {
    turn: u64,
    at: VoxelPos,
    voxel: Voxel,
}

/// Maximum non-resident `ChunkGround` entries kept by the reduced tier on faceted worlds.
pub(super) const FACET_CACHE_CAP: usize = 64;
/// Maximum `ColumnPlants` entries kept by the reduced tier on faceted worlds (`DESIGN-obstacles.md` §2).
pub(super) const FACET_PLANT_CACHE_CAP: usize = 64;

struct CachedGround {
    pos: ChunkPos,
    /// `None` if built from unedited terrain; `Some(version)` if built from an edited chunk in `store`.
    edited_version: Option<u32>,
    has_house: bool,
    ground: ChunkGround,
}

struct CachedPlants {
    col: ColumnPos,
    plant_version: u32,
    plants: ColumnPlants,
}

/// Result of preparing chunks and standing-plant columns for a faceted reduced-tier query.
pub(super) enum Prepared {
    Ready { chunks_built: u32, plants_built: u32 },
    Cold { chunks_built: u32, plants_built: u32 },
}

/// Faceted-ground and standing-plant cache held by [`Reduced`] on faceted worlds (`None` on non-faceted worlds).
pub(super) struct ReducedFaceted {
    squares: MapSquares,
    worldgen: MorkWorldgen,
    cache: Vec<CachedGround>,
    cursor: usize,
    plant_cache: Vec<CachedPlants>,
    plant_cursor: usize,
    scratch: Box<Blocks>,
}

impl ReducedFaceted {
    fn new(squares: MapSquares, worldgen: MorkWorldgen) -> Self {
        Self {
            squares,
            worldgen,
            cache: Vec::with_capacity(FACET_CACHE_CAP),
            cursor: 0,
            plant_cache: Vec::with_capacity(FACET_PLANT_CACHE_CAP),
            plant_cursor: 0,
            scratch: air(),
        }
    }

    const fn plant_bytes() -> usize {
        FACET_PLANT_CACHE_CAP * size_of::<CachedPlants>()
    }

    /// Ensures every in-world chunk in `low..=high` (unless `held_only`) and every in-world plant
    /// column in `plant_cols.0..=plant_cols.1` (when `plants` is `Some`) is resident or cached from
    /// a warm square without ever blocking. Returns [`Prepared::Cold`] if any needed square is cold
    /// (having queued it in `MapSquares`).
    #[allow(clippy::too_many_arguments, reason = "disjoint sim stores passed without allocating a wrapper")]
    pub(super) fn prepare(
        &mut self,
        low: ChunkPos,
        high: ChunkPos,
        plant_cols: (ColumnPos, ColumnPos),
        residency: &Residency,
        store: &ChunkStore,
        table: &MorkBlockTable,
        plants: Option<&PlantRules>,
        removals: &PlantRemovalStore,
        held_only: bool,
    ) -> Prepared {
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "chunk edge is 16")]
        let edge = EDGE as i32;
        let mut built_count = 0u32;
        let mut plants_built = 0u32;
        let mut cold = false;
        if !held_only {
            for cy in low.y..=high.y {
                for cz in low.z..=high.z {
                    for cx in low.x..=high.x {
                        let pos = ChunkPos::new(cx, cy, cz);
                        if !pos.in_world() || residency.chunk_ground(pos).is_some() {
                            continue;
                        }
                        let edited_version = store.edited_state(pos).map(|s| s.version);
                        if self.cache.iter().any(|entry| entry.pos == pos && entry.edited_version == edited_version) {
                            continue;
                        }
                        let sq = MapSquares::square_of(pos);
                        let low_v = pos.voxel(0);
                        let built_entry = self.squares.with_square(sq, |built| {
                            let has_house = built.houses.iter().any(|h| {
                                h.min[0] < low_v.x + edge
                                    && h.min[0] + h.size[0] > low_v.x
                                    && h.min[1] < low_v.z + edge
                                    && h.min[1] + h.size[1] > low_v.z
                            });
                            let ground = if store.copy_edited(pos, &mut self.scratch).is_some() {
                                let nodes = chunk_nodes(self.squares.map(), built, self.squares.seed(), pos);
                                chunk_ground_from(nodes, &self.scratch, table)
                            } else if has_house {
                                generate_map_chunk(
                                    &self.worldgen,
                                    table,
                                    self.squares.map(),
                                    built,
                                    self.squares.seed(),
                                    pos,
                                    &mut self.scratch,
                                )
                            } else {
                                ChunkGround::new(chunk_nodes(self.squares.map(), built, self.squares.seed(), pos))
                            };
                            CachedGround { pos, edited_version, has_house, ground }
                        });
                        let Some(entry) = built_entry else {
                            cold = true;
                            continue;
                        };
                        if let Some(slot) = self.cache.iter_mut().find(|existing| existing.pos == pos) {
                            *slot = entry;
                        } else if self.cache.len() < FACET_CACHE_CAP {
                            self.cache.push(entry);
                        } else {
                            let in_call = |p: ChunkPos| {
                                (low.x..=high.x).contains(&p.x)
                                    && (low.y..=high.y).contains(&p.y)
                                    && (low.z..=high.z).contains(&p.z)
                            };
                            let victim = (0..FACET_CACHE_CAP)
                                .map(|step| (self.cursor + step) % FACET_CACHE_CAP)
                                .find(|&idx| !in_call(self.cache[idx].pos))
                                .unwrap_or(self.cursor);
                            self.cache[victim] = entry;
                            self.cursor = (victim + 1) % FACET_CACHE_CAP;
                        }
                        built_count += 1;
                    }
                }
            }
        }
        if let Some(rules) = plants {
            let (built, hit_cold) = self.prepare_plants(plant_cols, residency, rules, removals);
            plants_built += built;
            cold |= hit_cold;
        }
        if cold {
            Prepared::Cold { chunks_built: built_count, plants_built }
        } else {
            Prepared::Ready { chunks_built: built_count, plants_built }
        }
    }

    /// Populates `self.plant_cache` for all in-world columns in `plant_cols`, returning how many
    /// cold columns were derived and whether any needed map square was cold.
    fn prepare_plants(
        &mut self,
        plant_cols: (ColumnPos, ColumnPos),
        residency: &Residency,
        rules: &PlantRules,
        removals: &PlantRemovalStore,
    ) -> (u32, bool) {
        let mut plants_built = 0u32;
        let mut cold = false;
        let (p_low, p_high) = plant_cols;
        for cz in p_low.z..=p_high.z {
            for cx in p_low.x..=p_high.x {
                let col = ColumnPos::new(cx, cz);
                if !col.in_chunk_world() {
                    continue;
                }
                let plant_version = removals.version(col);
                if self.plant_cache.iter().any(|entry| entry.col == col && entry.plant_version == plant_version) {
                    continue;
                }
                let col_plants = if let Some(held) = residency.column_plants(col, plant_version) {
                    held
                } else {
                    let sq = MapSquares::square_of(col.key());
                    let mask = removals.mask(col);
                    let Some(built) = self.squares.with_square(sq, |built| {
                        ColumnPlants::of(self.squares.map(), rules, &built.list, self.squares.seed(), col, mask)
                    }) else {
                        cold = true;
                        continue;
                    };
                    plants_built += 1;
                    built
                };
                let entry = CachedPlants { col, plant_version, plants: col_plants };
                if let Some(slot) = self.plant_cache.iter_mut().find(|existing| existing.col == col) {
                    *slot = entry;
                } else if self.plant_cache.len() < FACET_PLANT_CACHE_CAP {
                    self.plant_cache.push(entry);
                } else {
                    let in_call =
                        |c: ColumnPos| (p_low.x..=p_high.x).contains(&c.x) && (p_low.z..=p_high.z).contains(&c.z);
                    let victim = (0..FACET_PLANT_CACHE_CAP)
                        .map(|step| (self.plant_cursor + step) % FACET_PLANT_CACHE_CAP)
                        .find(|&idx| !in_call(self.plant_cache[idx].col))
                        .unwrap_or(self.plant_cursor);
                    self.plant_cache[victim] = entry;
                    self.plant_cursor = (victim + 1) % FACET_PLANT_CACHE_CAP;
                }
            }
        }
        (plants_built, cold)
    }

    #[cfg(test)]
    pub(super) fn set_cursors_for_test(&mut self, chunk: usize, plant: usize) {
        self.cursor = chunk % FACET_CACHE_CAP;
        self.plant_cursor = plant % FACET_PLANT_CACHE_CAP;
    }

    pub(super) fn view<'a>(
        &'a self,
        residency: &'a Residency,
        store: &'a ChunkStore,
        table: &'a MorkBlockTable,
        plant_rules: Option<&'a PlantRules>,
        held_only: bool,
    ) -> FacetView<'a> {
        FacetView {
            residency,
            store,
            table,
            cache: &self.cache,
            plant_rules,
            plant_cache: &self.plant_cache,
            held_only,
        }
    }
}

/// Borrowed [`facets::Ground`] + [`Ladders`] view over resident chunks and [`ReducedFaceted`]'s
/// warm-square chunk and plant caches.
pub(super) struct FacetView<'a> {
    residency: &'a Residency,
    store: &'a ChunkStore,
    table: &'a MorkBlockTable,
    cache: &'a [CachedGround],
    plant_rules: Option<&'a PlantRules>,
    plant_cache: &'a [CachedPlants],
    held_only: bool,
}

impl facets::Ground for FacetView<'_> {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        if !at.in_world() {
            return None;
        }
        if let Some(ground) = self.residency.chunk_ground(at) {
            return Some(ground);
        }
        if self.held_only {
            return None;
        }
        self.cache.iter().find(|entry| entry.pos == at).map(|entry| &entry.ground)
    }

    fn plant_rules(&self) -> Option<&PlantRules> {
        self.plant_rules
    }

    fn plant_column(&self, at: ColumnPos) -> Option<ColumnPlants> {
        if !at.in_chunk_world() {
            return Some(ColumnPlants::EMPTY);
        }
        if self.plant_rules.is_none() {
            return Some(ColumnPlants::EMPTY);
        }
        self.plant_cache.iter().find(|entry| entry.col == at).map(|entry| entry.plants)
    }
}

impl Ladders for FacetView<'_> {
    fn ladder(&self, [x, y, z]: [i32; 3]) -> Option<Facing> {
        if !(MIN_Y..MAX_Y).contains(&y) {
            return None;
        }
        let at = VoxelPos::new(x, y, z);
        if let Some(voxel) = self.residency.voxel(at) {
            return self.table.ladder(voxel.block());
        }
        if self.held_only {
            return None;
        }
        if let Some(voxel) = self.store.edited_voxel(at) {
            return self.table.ladder(voxel.block());
        }
        let pos = at.chunk();
        if self.cache.iter().any(|entry| entry.pos == pos && entry.has_house) {
            return self.table.ladder(self.store.voxel(at).block());
        }
        None
    }
}

/// What the tier keeps between ticks and reads with.
pub(super) struct Reduced {
    /// The id the round goes on from: that of the first mob the last tick had no reads left for.
    next: u16,
    /// Which turn is being served; 0 is none, so that nothing is remembered from before the first.
    turn: u64,
    reader: PointReader,
    remembered: Box<[Option<Read>]>,
    /// Non-resident `ChunkGround` cache for faceted worlds (`None` on non-faceted worlds, 0 bytes).
    faceted: Option<ReducedFaceted>,
    /// Metres the tier's mobs have walked since the tick's figures were last taken.
    walked_m: f64,
    /// The voxels edited since the last pass over them: one a desk request and a player, which is what a tick has
    /// before its mobs step.
    notes: Vec<VoxelPos>,
    /// Inclusive voxel boxes of plants removed since the last pass (`0` capacity on non-faceted worlds).
    plant_boxes: Vec<([i32; 3], [i32; 3])>,
    /// Whether an edit found the list full, so that every mob is to be taken as touched.
    dropped: bool,
}

impl Reduced {
    pub(super) fn new(store: &ChunkStore, edits: usize) -> Self {
        let faceted_on = store.worldgen().is_faceted();
        let faceted = faceted_on.then(|| {
            let squares = store.squares().expect("faceted ChunkStore carries MapSquares").clone();
            ReducedFaceted::new(squares, *store.worldgen())
        });
        let reader = match store.squares() {
            Some(squares) => PointReader::with_squares(*store.worldgen(), squares.clone()),
            None => PointReader::new(*store.worldgen(), store.terrain_seed()),
        };
        Self {
            next: 0,
            turn: 0,
            reader,
            remembered: vec![None; REMEMBERED].into_boxed_slice(),
            faceted,
            walked_m: 0.0,
            notes: Vec::with_capacity(edits),
            plant_boxes: Vec::with_capacity(if faceted_on { edits.max(16) } else { 0 }),
            dropped: false,
        }
    }

    pub(super) const fn bytes(edits: usize, faceted: bool) -> usize {
        let boxes = if edits > 16 { edits } else { 16 };
        REMEMBERED * size_of::<Option<Read>>()
            + edits * size_of::<VoxelPos>()
            + if faceted { ReducedFaceted::plant_bytes() + boxes * size_of::<([i32; 3], [i32; 3])>() } else { 0 }
    }

    /// The metres its mobs walked since this was last asked, in whole millimetres, the rest kept for the next time.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a tick's walk, never negative")]
    pub(super) fn take_walked_mm(&mut self) -> u64 {
        let whole = (self.walked_m * 1000.0) as u64;
        #[allow(clippy::cast_precision_loss, reason = "far under 2^52")]
        let taken = whole as f64 / 1000.0;
        self.walked_m -= taken;
        whole
    }

    /// Notes that the voxel at `at` was edited.
    pub(super) fn note(&mut self, at: VoxelPos) {
        if self.notes.len() < self.notes.capacity() {
            self.notes.push(at);
        } else {
            self.dropped = true;
        }
    }

    /// Notes that a standing plant occupying the inclusive voxel box `[low, high]` was removed.
    pub(super) fn note_plant(&mut self, low: [i32; 3], high: [i32; 3]) {
        if self.plant_boxes.len() < self.plant_boxes.capacity() {
            self.plant_boxes.push((low, high));
        } else {
            self.dropped = true;
        }
    }

    /// The shared point reader, reused so noise cell and plot caches carry between height lookups
    /// and voxel reads.
    pub(super) fn reader_mut(&mut self) -> &mut PointReader {
        &mut self.reader
    }

    /// Non-resident `ChunkGround` cache on faceted worlds (`None` on non-faceted worlds).
    pub(super) fn faceted_mut(&mut self) -> Option<&mut ReducedFaceted> {
        self.faceted.as_mut()
    }

    /// The world as a turn that may read `allowed` voxels sees it; with no allowance, the held chunks alone, as
    /// a full step sees them.
    pub(super) fn ground<'a>(
        &'a mut self,
        residency: &'a Residency,
        store: &'a ChunkStore,
        table: &'a MorkBlockTable,
        allowed: Option<u32>,
    ) -> Ground<'a> {
        self.turn += 1;
        let turn = Turn {
            number: self.turn,
            reader: &mut self.reader,
            remembered: &mut self.remembered,
            allowed,
            read: 0,
            refused: false,
        };
        Ground { residency, store, table, turn: RefCell::new(turn) }
    }
}

struct Turn<'a> {
    number: u64,
    reader: &'a mut PointReader,
    remembered: &'a mut [Option<Read>],
    allowed: Option<u32>,
    read: u32,
    /// Whether a voxel was asked for past what the turn is allowed, so that what was made of it is not to be kept.
    refused: bool,
}

/// Where a voxel layer falls in a span of `span` layers, which repeats across the world.
fn place_of(layer: i32, span: usize) -> usize {
    let span = i32::try_from(span).expect("a span is a few voxels");
    usize::try_from(layer.rem_euclid(span)).expect("a remainder is not negative")
}

/// The world's ground, read a voxel at a time and counted. A voxel past the allowance is solid, which ends a sweep.
pub(super) struct Ground<'a> {
    residency: &'a Residency,
    store: &'a ChunkStore,
    table: &'a MorkBlockTable,
    turn: RefCell<Turn<'a>>,
}

/// Result of checking whether a body may stand at a place over `Ground`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GroundCheck {
    /// Nothing solid overlaps the body and something bears it.
    Clear,
    /// A solid voxel overlaps the body.
    InBlock,
    /// Nothing solid overlaps the body, and nothing bears it.
    NoGround,
    /// Checking asked for more voxel reads than the allowance permitted.
    TooManyReads,
}

/// Checks whether `habitus` may stand at `state` over `ground`: nothing solid in the body and
/// something bearing it, shared by the reduced tier and herd unfolding so ground rules stay in one
/// place.
pub(super) fn check_standing(habitus: &MorkHabitus, dt: f32, state: &ActorState, ground: &Ground<'_>) -> GroundCheck {
    let inside = overlaps_solid(habitus, &state.position, ground);
    let borne = !inside && bears(habitus, dt, state, ground);
    if ground.refused() {
        GroundCheck::TooManyReads
    } else if inside {
        GroundCheck::InBlock
    } else if !borne {
        GroundCheck::NoGround
    } else {
        GroundCheck::Clear
    }
}

/// Faceted-ground [`check_standing`]: nothing solid in the body and something bearing it on
/// `ChunkGround`, shared by the reduced tier and herd unfolding so ground rules stay in one place.
pub(super) fn check_standing_faceted(
    cells: &mut facets::Cells,
    reach: &facets::Reach,
    state: &ActorState,
    view: &FacetView<'_>,
) -> GroundCheck {
    if facets::overlaps_solid(cells, reach.habitus(), &state.position, view) {
        GroundCheck::InBlock
    } else if !facets::bears(cells, reach, state, view) {
        GroundCheck::NoGround
    } else {
        GroundCheck::Clear
    }
}

/// Drops `state` from its starting voxel height onto the smooth faceted surface below (within
/// `drop_m` metres), refusing spots that overlap a solid/plant or land on a plant top or steep
/// face. Used by herd unfolding so mobs stand flush on slanted facets instead of floating at
/// integer voxel heights.
pub(super) fn stand_faceted(
    cells: &mut facets::Cells,
    reach: &facets::Reach,
    state: &ActorState,
    drop_m: f32,
    view: &FacetView<'_>,
) -> (GroundCheck, ActorState) {
    let habitus = reach.habitus();
    if facets::overlaps_solid(cells, habitus, &state.position, view) {
        return (GroundCheck::InBlock, *state);
    }
    let body = facets::BodyBox::new(habitus.radius, habitus.height).at(facets::feet_of(&state.position));
    let radius = (body.high[0] - body.low[0]) / 2;
    #[allow(clippy::cast_possible_truncation, reason = "drop_m is at most a metre")]
    let drop_u = ((f64::from(drop_m) * f64::from(facets::METRE)).floor() as i32).clamp(1, 2 * facets::VOXEL);
    let mut bounds = body;
    bounds.low[1] -= drop_u;
    let origin = ChunkPos::new(state.position.chunk[0], state.position.chunk[1], state.position.chunk[2]);
    if cells.gather(view, origin, &bounds).is_err() {
        return (GroundCheck::NoGround, *state);
    }
    let sweep = cells.sweep_actor(&body, radius, facets::Axis::Y, -drop_u);
    match sweep.met {
        None | Some(facets::Face::Unread) => (GroundCheck::NoGround, *state),
        Some(facets::Face::PlantSide(_, _) | facets::Face::PlantTop) => (GroundCheck::InBlock, *state),
        Some(_) => {
            #[allow(clippy::cast_precision_loss, reason = "drop is at most a metre")]
            let dy = sweep.moved as f32 / facets::METRE as f32;
            let Some(pos) = state.position.moved([0.0, dy, 0.0]) else {
                return (GroundCheck::NoGround, *state);
            };
            let landed = ActorState { position: pos, ..*state };
            (check_standing_faceted(cells, reach, &landed, view), landed)
        }
    }
}

impl Ground<'_> {
    /// The voxel at `at`; `None` above and below the world, which is not read, past the allowance, and, for a
    /// turn with none, where no chunk is held.
    fn voxel(&self, at: [i32; 3]) -> Option<Voxel> {
        let [x, y, z] = at;
        if !(MIN_Y..MAX_Y).contains(&y) {
            return None;
        }
        let at = VoxelPos::new(x, y, z);
        let turn = &mut *self.turn.borrow_mut();
        let place =
            place_of(x, SPAN_ACROSS) + SPAN_ACROSS * (place_of(z, SPAN_ACROSS) + SPAN_ACROSS * place_of(y, SPAN_UP));
        if let Some(read) = turn.remembered[place].filter(|read| read.turn == turn.number && read.at == at) {
            return Some(read.voxel);
        }
        if turn.allowed == Some(turn.read) {
            turn.refused = true;
            return None;
        }
        let voxel = match self.residency.voxel(at) {
            Some(voxel) => voxel,
            None if turn.allowed.is_none() => return None,
            None => self
                .store
                .edited_voxel(at)
                .unwrap_or_else(|| Voxel::bare(turn.reader.block(at)).expect("worldgen places the palette's blocks")),
        };
        turn.read += 1;
        turn.remembered[place] = Some(Read { turn: turn.number, at, voxel });
        Some(voxel)
    }

    /// Whether a voxel has been asked for past what the turn is allowed.
    pub(super) fn refused(&self) -> bool {
        self.turn.borrow().refused
    }

    /// How many voxels the turn read, and whether it asked for more than it was allowed.
    pub(super) fn end(self) -> (u32, bool) {
        let turn = self.turn.into_inner();
        (turn.read, turn.refused)
    }
}

impl Solids for Ground<'_> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        self.voxel(voxel).is_none_or(|voxel| self.table.solid(voxel.block()))
    }
}

impl Ladders for Ground<'_> {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        self.voxel(voxel).and_then(|voxel| self.table.ladder(voxel.block()))
    }
}

/// What the round's mobs did in a tick.
#[derive(Default)]
pub(super) struct Served {
    reads: u32,
    held_reads: u32,
    falls: u64,
    fall_waits: u64,
    moved: u64,
    held_back: u64,
    longest_wait: u64,
    turns: u64,
    full_care_checks: u32,
}

impl Sim {
    /// Ends the way of each standing mob of the tier whose box holds a voxel edited since the last pass, and makes
    /// it due: its turn checks its place before anything else. A falling one with such a voxel about its body looks
    /// on its next tick of fall whether it is in it, and so does a walker of the full tier in the air, which may be a
    /// faller before this tick ends.
    pub(super) fn touch_reduced(&mut self, shared: &Shared) {
        if self.reduced.notes.is_empty() && self.reduced.plant_boxes.is_empty() && !self.reduced.dropped {
            return;
        }
        for id in 0..self.actors.capacity() {
            let id = u16::try_from(id).expect("actor id fits");
            let Some((handle, actor)) = self.actors.occupant(id) else { continue };
            let Some((mob, way)) = self.mobs.with_way(handle) else { continue };
            let touched = |about: &Way| {
                self.reduced.dropped
                    || self.reduced.notes.iter().any(|at| about.bounds([at.x, at.y, at.z]))
                    || self.reduced.plant_boxes.iter().any(|&(low, high)| about.overlaps(low, high))
            };
            match mob.tier {
                Tier::Full if actor.state.mode != MorkMovementMode::Walk || actor.state.grounded => {}
                Tier::Standing { ref mut ask_at, .. } => {
                    if touched(way) {
                        way.drop_places();
                        way.checked = false;
                        *ask_at = (*ask_at).min(self.ran);
                    }
                }
                Tier::Full | Tier::Falling(_) => {
                    let habitus = shared.options.habitus_table.of(actor.kind).expect("a kind the content has");
                    let mut body = Way::NONE;
                    body.bound(actor.state.position, habitus.radius, habitus.height, 0.0);
                    way.look |= touched(&body);
                }
            }
        }
        self.reduced.notes.clear();
        self.reduced.plant_boxes.clear();
        self.reduced.dropped = false;
    }

    /// Serves the mobs of the reduced tier that are due, falls and checks alike, in one round over the ids that goes
    /// on where the reads last ran out: a mob is served while the tick has its allowance left, and one that is not
    /// stays as it is, a faller where it is with its speed kept. One that reads past `SERVE_READS` is not taken, and
    /// is tried again as the only one served in a tick, with the whole of `TICK_READS`; one past that waits until the
    /// ground it reads is held, and takes a tick over that, alone too.
    pub(super) fn serve_reduced(&mut self, shared: &Shared) {
        let capacity = self.actors.capacity();
        let from = usize::from(self.reduced.next);
        let (mut left, mut served) = (TICK_READS, Served::default());
        let (mut stopped, mut any) = (None, false);
        for turn in 0..capacity {
            let id = u16::try_from((from + turn) % capacity).expect("actor id fits");
            let Some((handle, &actor)) = self.actors.occupant(id) else { continue };
            let Some(tier) = self.mobs.get(handle).map(|mob| mob.tier) else { continue };
            let (allowance, asked) = match tier {
                Tier::Full => continue,
                Tier::Standing { ask_at, .. } if ask_at > self.ran => continue,
                Tier::Standing { ask_at, allowance } => (allowance, Some(ask_at)),
                Tier::Falling(allowance) => (allowance, None),
            };
            // One whose ground is still to come holds nobody up.
            if allowance == Allowance::Held && self.not_stepped(actor.kind, &actor.state.position).is_some() {
                served.fall_waits += u64::from(asked.is_none());
                continue;
            }
            let alone = allowance != Allowance::Turn;
            let needed = if alone { TICK_READS } else { SERVE_READS };
            if stopped.is_some() || left < needed || (alone && any) {
                stopped.get_or_insert(id);
                match asked {
                    Some(ask_at) => served.longest_wait = served.longest_wait.max(self.ran + 1 - ask_at),
                    None => served.fall_waits += 1,
                }
                continue;
            }
            any = true;
            let read = match asked {
                Some(ask_at) => self.turn_mob(shared, handle, &actor, ask_at, allowance, &mut served),
                None => self.fall_mob(shared, handle, &actor, allowance, &mut served),
            };
            match allowance {
                Allowance::Turn => (served.reads, left) = (served.reads + read, left - read),
                Allowance::Alone => (served.reads, left) = (served.reads + read, 0),
                Allowance::Held => (served.held_reads, left) = (served.held_reads + read, 0),
            }
        }
        self.reduced.next = stopped.unwrap_or(self.reduced.next);
        shared.stats.reduced_served(
            u64::from(served.reads),
            u64::from(served.held_reads),
            served.falls,
            served.fall_waits,
        );
        shared.stats.reduced_checked(served.moved, served.held_back, served.longest_wait);
        shared.stats.reduced_turns(served.turns);
        self.laps.note_full_care_checks(served.full_care_checks);
    }

    /// One tick of a falling mob's fall, within what `allowance` allows it; what it read. A fall that asks for more
    /// is not taken. One with a block in its body does not fall: it stands until the block is dug.
    fn fall_mob(
        &mut self,
        shared: &Shared,
        handle: ActorHandle,
        actor: &Actor,
        allowance: Allowance,
        served: &mut Served,
    ) -> u32 {
        if self.store.worldgen().is_faceted() {
            return self.fall_mob_faceted(shared, handle, actor, allowance, served);
        }
        let habitus =
            shared.options.habitus_table.of(actor.kind).expect("a mob is only spawned of a kind the content has");
        let input = no_input(&actor.state);
        let ground = self.reduced.ground(&self.residency, &self.store, &shared.options.blocks, reads_of(allowance));
        // A step stops a body at the faces it comes to, not at a block that is already in it, which only an edit
        // puts there.
        let look = self.mobs.with_way(handle).expect("mob exists").1.look;
        let stuck = look && overlaps_solid(habitus, &actor.state.position, &ground);
        let stepped = if stuck {
            in_a_block(&actor.state)
        } else {
            step(habitus, self.step_seconds, &actor.state, input, &ground)
        };
        let (read, refused) = ground.end();
        let after = if refused {
            Tier::Falling(more_than(allowance))
        } else if stuck {
            Tier::Standing { ask_at: self.ran + ASK_AGAIN_TICKS, allowance: Allowance::Turn }
        } else if stepped.grounded {
            Tier::Standing { ask_at: self.ran + 1, allowance: Allowance::Turn }
        } else {
            // The next tick of a fall that waited for held ground may fit the allowance.
            Tier::Falling(if allowance == Allowance::Held { Allowance::Alone } else { Allowance::Turn })
        };
        let (mob, way) = self.mobs.with_way(handle).expect("mob exists");
        mob.tier = after;
        *way = Way::NONE;
        // A look that ran out of reads is taken again.
        way.look = look && refused;
        if stuck {
            // So that the edit that digs it out gives it a turn.
            way.bound(actor.state.position, habitus.radius, habitus.height, habitus.step_height + VOXEL_METRES);
        }
        if !refused && let Some(actor) = self.actors.get_mut(handle) {
            actor.state = stepped;
            served.falls += u64::from(!stuck);
        }
        read
    }

    /// The turn of a standing mob that has been due it since the tick `ask_at`, within what `allowance` allows; what
    /// it read. Its place is checked where its box is ready or nobody has checked it: it is the full tier's again
    /// where the box is ready, its body overlaps nothing solid and something bears it, one with a block in its body
    /// is asked again, and one that nothing bears falls. One that stays clears its way for the ticks to come. A check
    /// that asks for more reads decides nothing.
    fn turn_mob(
        &mut self,
        shared: &Shared,
        handle: ActorHandle,
        actor: &Actor,
        ask_at: u64,
        allowance: Allowance,
        served: &mut Served,
    ) -> u32 {
        if self.store.worldgen().is_faceted() {
            return self.turn_mob_faceted(shared, handle, actor, ask_at, allowance, served);
        }
        let habitus =
            shared.options.habitus_table.of(actor.kind).expect("a mob is only spawned of a kind the content has");
        let ran = self.ran;
        let (mob, way) = self.mobs.with_way(handle).expect("mob exists");
        let ready = mob.ready;
        let verify = ready || !way.checked;
        way.drop_places();
        let mut state = actor.state;
        let ground = self.reduced.ground(&self.residency, &self.store, &shared.options.blocks, reads_of(allowance));
        let check =
            if verify { check_standing(habitus, self.step_seconds, &state, &ground) } else { GroundCheck::Clear };
        let mut waited = ran - ask_at;
        let again = ran + ASK_AGAIN_TICKS;
        served.full_care_checks += u32::from(ready);
        match check {
            GroundCheck::TooManyReads => {
                waited += 1;
                mob.tier = Tier::Standing { ask_at, allowance: more_than(allowance) };
            }
            GroundCheck::InBlock => {
                served.held_back += u64::from(ready);
                // One that was walking when the block was laid is not told walking while it stands in it.
                (state.velocity[0], state.velocity[2]) = (0.0, 0.0);
                way.checked = false;
                mob.tier = Tier::Standing { ask_at: again, allowance };
            }
            GroundCheck::NoGround => {
                served.held_back += u64::from(ready);
                *way = Way::NONE;
                state.grounded = false;
                mob.tier = Tier::Falling(Allowance::Turn);
            }
            GroundCheck::Clear if ready => {
                served.moved += 1;
                *way = Way::NONE;
                mob.tier = Tier::Full;
            }
            GroundCheck::Clear => {
                way.checked = true;
                // A turn given more than a turn's reads checks and no more; a piece that does not fit a turn's is not
                // taken.
                let walks = allowance == Allowance::Turn && state.mode == MorkMovementMode::Walk;
                let next = if walks {
                    let hunt = shared.options.hunt_table.of(actor.kind);
                    walk::clear(
                        mob,
                        way,
                        habitus,
                        hunt,
                        self.herds.as_ref(),
                        &state,
                        self.step_seconds,
                        shared.options.content.tick_hz,
                        &ground,
                    )
                } else {
                    ASK_AGAIN_TICKS
                };
                mob.tier = Tier::Standing { ask_at: ran + next, allowance: Allowance::Turn };
            }
        }
        served.turns += 1;
        served.longest_wait = served.longest_wait.max(waited);
        let (read, _) = ground.end();
        way.bound(state.position, habitus.radius, habitus.height, habitus.step_height + VOXEL_METRES);
        if let Some(actor) = self.actors.get_mut(handle) {
            actor.state = state;
        }
        read
    }

    /// Faceted-ground [`Self::fall_mob`]: prepares `ChunkGround` nonblockingly, holding the mob in
    /// place and waking a worker when any required map square is cold.
    pub(super) fn fall_mob_faceted(
        &mut self,
        shared: &Shared,
        handle: ActorHandle,
        actor: &Actor,
        allowance: Allowance,
        served: &mut Served,
    ) -> u32 {
        let reach = self.facet_reaches[usize::from(actor.kind)].expect("mob kind has facet reach");
        let step_box = self.step_boxes[usize::from(actor.kind)].expect("mob kind has step box");
        let habitus = reach.habitus();
        let (low, high) = step_box.chunks(&actor.state.position);
        let plant_cols = step_box.plant_columns(&actor.state.position);
        let held_only = allowance == Allowance::Held;
        let plants = self.plants.as_deref();
        let faceted = self.reduced.faceted.as_mut().expect("faceted world carries ReducedFaceted");
        let (chunks_built, plants_built) = match faceted.prepare(
            low,
            high,
            plant_cols,
            &self.residency,
            &self.store,
            &shared.options.blocks,
            plants,
            &self.plant_removals,
            held_only,
        ) {
            Prepared::Cold { chunks_built, plants_built } => {
                shared.jobs.wake_one();
                return (chunks_built * 16 + plants_built * 4).clamp(1, SERVE_READS);
            }
            Prepared::Ready { chunks_built, plants_built } => (chunks_built, plants_built),
        };
        let view = faceted.view(&self.residency, &self.store, &shared.options.blocks, plants, held_only);
        let input = no_input(&actor.state);
        let look = self.mobs.with_way(handle).expect("mob exists").1.look;
        let stuck = look && facets::overlaps_solid(&mut self.facet_cells, habitus, &actor.state.position, &view);
        let stepped = if stuck {
            in_a_block(&actor.state)
        } else {
            facets::step_actor(&mut self.facet_cells, &reach, &actor.state, input, &view).state
        };
        let after = if stuck {
            Tier::Standing { ask_at: self.ran + ASK_AGAIN_TICKS, allowance: Allowance::Turn }
        } else if stepped.grounded {
            Tier::Standing { ask_at: self.ran + 1, allowance: Allowance::Turn }
        } else {
            Tier::Falling(if allowance == Allowance::Held { Allowance::Alone } else { Allowance::Turn })
        };
        let (mob, way) = self.mobs.with_way(handle).expect("mob exists");
        mob.tier = after;
        *way = Way::NONE;
        if stuck {
            way.bound(actor.state.position, habitus.radius, habitus.height, habitus.step_height + VOXEL_METRES);
        }
        if let Some(actor) = self.actors.get_mut(handle) {
            actor.state = stepped;
            served.falls += u64::from(!stuck);
        }
        (chunks_built * 16 + plants_built * 4).clamp(1, SERVE_READS)
    }

    /// Faceted-ground [`Self::turn_mob`]: verifies bearing/overlap against `ChunkGround` (promoting
    /// cleanly when `mob.ready` holds) and clears reduced walk waypoints via `facets::step_actor`,
    /// staying put and waking a worker whenever any needed map square is cold.
    pub(super) fn turn_mob_faceted(
        &mut self,
        shared: &Shared,
        handle: ActorHandle,
        actor: &Actor,
        ask_at: u64,
        allowance: Allowance,
        served: &mut Served,
    ) -> u32 {
        let reach = self.facet_reaches[usize::from(actor.kind)].expect("mob kind has facet reach");
        let step_box = self.step_boxes[usize::from(actor.kind)].expect("mob kind has step box");
        let (ran, held_only, plants) = (self.ran, allowance == Allowance::Held, self.plants.as_deref());
        let (low, high) = step_box.chunks(&actor.state.position);
        let faceted = self.reduced.faceted.as_mut().expect("faceted world carries ReducedFaceted");
        let (mut chunks_built, mut plants_built) = match faceted.prepare(
            low,
            high,
            step_box.plant_columns(&actor.state.position),
            &self.residency,
            &self.store,
            &shared.options.blocks,
            plants,
            &self.plant_removals,
            held_only,
        ) {
            Prepared::Cold { chunks_built, plants_built } => {
                shared.jobs.wake_one();
                if let Some((mob, _)) = self.mobs.with_way(handle) {
                    mob.tier = Tier::Standing { ask_at: ran + 1, allowance };
                }
                return (chunks_built * 16 + plants_built * 4).clamp(1, SERVE_READS);
            }
            Prepared::Ready { chunks_built, plants_built } => (chunks_built, plants_built),
        };
        let (mob, way) = self.mobs.with_way(handle).expect("mob exists");
        let ready = mob.ready;
        way.drop_places();
        let mut state = actor.state;
        let check = if ready || !way.checked {
            let view = faceted.view(&self.residency, &self.store, &shared.options.blocks, plants, held_only);
            check_standing_faceted(&mut self.facet_cells, &reach, &state, &view)
        } else {
            GroundCheck::Clear
        };
        served.full_care_checks += u32::from(ready);
        match check {
            GroundCheck::TooManyReads => unreachable!("faceted standing check uses prepared ChunkGround"),
            GroundCheck::InBlock => {
                served.held_back += u64::from(ready);
                (state.velocity[0], state.velocity[2]) = (0.0, 0.0);
                way.checked = false;
                mob.tier = Tier::Standing { ask_at: ran + ASK_AGAIN_TICKS, allowance };
            }
            GroundCheck::NoGround => {
                served.held_back += u64::from(ready);
                *way = Way::NONE;
                state.grounded = false;
                mob.tier = Tier::Falling(Allowance::Turn);
            }
            GroundCheck::Clear if ready => {
                served.moved += 1;
                *way = Way::NONE;
                mob.tier = Tier::Full;
            }
            GroundCheck::Clear => {
                way.checked = true;
                let next = if allowance == Allowance::Turn && state.mode == MorkMovementMode::Walk {
                    let hunt = shared.options.hunt_table.of(actor.kind);
                    let (next_ticks, wb, wp, hit_cold) = walk::clear_faceted(
                        mob,
                        way,
                        &reach,
                        step_box,
                        hunt,
                        self.herds.as_ref(),
                        &state,
                        self.step_seconds,
                        shared.options.content.tick_hz,
                        faceted,
                        &mut self.facet_cells,
                        &self.residency,
                        &self.store,
                        &shared.options.blocks,
                        plants,
                        &self.plant_removals,
                    );
                    chunks_built += wb;
                    plants_built += wp;
                    if hit_cold {
                        shared.jobs.wake_one();
                    }
                    if hit_cold && way.ahead().is_empty() { 1 } else { next_ticks }
                } else {
                    ASK_AGAIN_TICKS
                };
                mob.tier = Tier::Standing { ask_at: ran + next, allowance: Allowance::Turn };
            }
        }
        served.turns += 1;
        served.longest_wait = served.longest_wait.max(ran - ask_at);
        let h = reach.habitus();
        way.bound(state.position, h.radius, h.height, h.step_height + VOXEL_METRES);
        if let Some(actor) = self.actors.get_mut(handle) {
            actor.state = state;
        }
        (chunks_built * 16 + plants_built * 4).clamp(1, SERVE_READS)
    }
}

/// What a turn with `allowance` may read; `None` for as much held ground as it needs.
fn reads_of(allowance: Allowance) -> Option<u32> {
    match allowance {
        Allowance::Turn => Some(SERVE_READS),
        Allowance::Alone => Some(TICK_READS),
        Allowance::Held => None,
    }
}

/// What a mob is tried with after `allowance` was too little for it.
fn more_than(allowance: Allowance) -> Allowance {
    if allowance == Allowance::Turn { Allowance::Alone } else { Allowance::Held }
}

/// How a body with a block in it is left while it waits for the block to be dug: still, and told standing, so that
/// nothing takes it for one in the air.
pub(super) fn in_a_block(state: &ActorState) -> ActorState {
    ActorState { velocity: [0.0; 3], grounded: true, ..*state }
}

/// The input of a body nothing steers, which looks on the way it did.
fn no_input(state: &ActorState) -> MoveInput {
    MoveInput { yaw: state.yaw, pitch: state.pitch, ..MoveInput::default() }
}

/// Whether something bears a body where `state` has it: ground under it, or for a climber the ladder a step of `dt`
/// seconds goes on holding it by. A flier hangs.
pub(super) fn bears<S: Solids + Ladders>(habitus: &MorkHabitus, dt: f32, state: &ActorState, ground: &S) -> bool {
    let held = || step(habitus, dt, state, no_input(state), ground).mode == MorkMovementMode::Climb;
    match state.mode {
        MorkMovementMode::Walk => rests_on(habitus, &state.position, ground),
        MorkMovementMode::Climb => held() || rests_on(habitus, &state.position, ground),
        MorkMovementMode::Fly | MorkMovementMode::FlyThrough => true,
    }
}
