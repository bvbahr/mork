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
//! What follows is the old ground's round. On faceted ground the round is `far`'s, which counts its work and reads
//! no voxel.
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
use mork_core::world::coords::{MAX_Y, MIN_Y, VOXEL_METRES};
use mork_core::world::ground::{chunk_ground_from, chunk_nodes, generate_map_chunk};
use mork_core::world::map::square_of;
use mork_core::world::plants::{ColumnPlants, PlantRemovalStore, PlantRules};
use mork_core::world::store::ChunkStore;
use mork_core::world::voxel::Voxel;
use mork_core::world::worldgen::{MorkWorldgen, PointReader};
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};

use self::cache::{Cache, Cached};
use self::rungs::Rungs;
use super::Sim;
use crate::actors::{Actor, ActorHandle};
use crate::block::Shared;
use crate::mobs::{Allowance, Tier, WAY_TICKS, Way};
use crate::residency::Residency;
use crate::sim::cost;

#[cfg(feature = "test-hooks")]
pub mod bench;
mod cache;
#[cfg(test)]
mod cache_tests;
#[cfg(test)]
mod checks;
#[cfg(test)]
mod courses;
mod far;
#[cfg(test)]
mod far_tests;
#[cfg(test)]
mod ladder_tests;
mod rungs;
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

/// The chunks, and as many plant columns, that the faceted tier's caches hold for each actor slot.
const FACET_SLOTS_PER_ACTOR: usize = 4;
/// The fewest either holds, however few the actor slots.
const FACET_SLOTS_MIN: usize = 256;

// Beside the two held boxes there is room for the box of the call that builds, so a victim that is
// neither held nor the call's own is always there.
const _: () = assert!(FACET_SLOTS_MIN >= 3 * cost::SPOT_BUILDS as usize);

/// The entries each of the two caches of a faceted world with `actors` slots holds.
const fn facet_slots(actors: usize) -> usize {
    let wanted = FACET_SLOTS_PER_ACTOR * actors;
    if wanted > FACET_SLOTS_MIN { wanted } else { FACET_SLOTS_MIN }
}

/// The chunks and plant columns of a try or a turn that is held, lowest and highest of each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SpotBox {
    pub(super) chunks: (ChunkPos, ChunkPos),
    pub(super) columns: (ColumnPos, ColumnPos),
}

impl SpotBox {
    fn holds_chunk(&self, p: ChunkPos) -> bool {
        let (low, high) = self.chunks;
        (low.x..=high.x).contains(&p.x) && (low.y..=high.y).contains(&p.y) && (low.z..=high.z).contains(&p.z)
    }

    fn holds_column(&self, c: ColumnPos) -> bool {
        let (low, high) = self.columns;
        (low.x..=high.x).contains(&c.x) && (low.z..=high.z).contains(&c.z)
    }
}

struct CachedGround {
    pos: ChunkPos,
    /// `None` if built from unedited terrain; `Some(version)` if built from an edited chunk in `store`.
    edited_version: Option<u32>,
    #[cfg(feature = "test-hooks")]
    has_building: bool,
    ground: ChunkGround,
    rungs: Rungs,
}

struct CachedPlants {
    col: ColumnPos,
    plant_version: u32,
    plants: ColumnPlants,
}

impl Cached for CachedGround {
    type At = ChunkPos;

    fn at(&self) -> ChunkPos {
        self.pos
    }
}

impl Cached for CachedPlants {
    type At = ColumnPos;

    fn at(&self) -> ColumnPos {
        self.col
    }
}

/// What [`ReducedFaceted::prepare_within`] made of a box: the only way to look at far ground.
pub(super) enum Prepared<'a> {
    /// Every square of the box is there, and `view` reads it.
    Ready {
        view: FacetView<'a>,
        /// The chunks and the plant columns the call built, for tests and benches.
        #[cfg(any(test, feature = "test-hooks"))]
        chunks_built: u32,
        #[cfg(any(test, feature = "test-hooks"))]
        plants_built: u32,
    },
    /// A square of the box is not there, and nothing of it is to be read.
    Cold,
}

#[cfg(test)]
impl std::fmt::Debug for Prepared<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ready { chunks_built, plants_built, .. } => {
                write!(f, "Ready {{ chunks_built: {chunks_built}, plants_built: {plants_built} }}")
            }
            Self::Cold => write!(f, "Cold"),
        }
    }
}

/// Whether every square of `spot`'s box is there to be read, its plants' columns among them.
fn squares_there(store: &ChunkStore, spot: SpotBox) -> bool {
    let columns = (spot.columns.0.key(), spot.columns.1.key());
    [spot.chunks, columns].into_iter().all(|(from, to)| {
        let (from, to) = (square_of(from), square_of(to));
        (from[0]..=to[0]).all(|x| (from[1]..=to[1]).all(|z| store.square_there([x, z])))
    })
}

/// Faceted-ground and standing-plant cache held by [`Reduced`] on faceted worlds (`None` on non-faceted worlds).
pub(super) struct ReducedFaceted {
    worldgen: MorkWorldgen,
    cache: Cache<CachedGround>,
    plant_cache: Cache<CachedPlants>,
    scratch: Box<Blocks>,
    /// The box of the try the coming-out pass holds: no victim of a build until the try ends.
    kept: Option<SpotBox>,
    /// The box of the far round's turn that the cap ended, no victim of a build either. It is let
    /// go when the turn ends, when its mob is gone or leaves the tier, and when the ground under it
    /// is edited or given up.
    turn: Option<SpotBox>,
    /// Whose turn that is.
    held: Option<far::HeldTurn>,
    /// What the round has done, counted apart from what it paid.
    #[cfg(any(test, feature = "test-hooks"))]
    pub(super) done: far::Done,
    /// Chunks built since the start, those of them that hold part of a building, and the plant
    /// columns built.
    #[cfg(feature = "test-hooks")]
    built: (u64, u64, u64),
    /// The most sweeps one step of a way or tick of a fall made since it was last asked for.
    #[cfg(feature = "test-hooks")]
    most_sweeps: u32,
    /// The places no one asks for that entries made cold have been given.
    #[cfg(feature = "test-hooks")]
    unasked: i32,
}

impl ReducedFaceted {
    fn new(worldgen: MorkWorldgen, slots: usize) -> Self {
        Self {
            worldgen,
            cache: Cache::new(slots),
            plant_cache: Cache::new(slots),
            scratch: air(),
            kept: None,
            turn: None,
            held: None,
            #[cfg(any(test, feature = "test-hooks"))]
            done: far::Done::default(),
            #[cfg(feature = "test-hooks")]
            built: (0, 0, 0),
            #[cfg(feature = "test-hooks")]
            most_sweeps: 0,
            #[cfg(feature = "test-hooks")]
            unasked: 0,
        }
    }

    /// What one whose caches hold `slots` entries each allocates.
    const fn bytes(slots: usize) -> usize {
        Cache::<CachedGround>::bytes(slots) + Cache::<CachedPlants>::bytes(slots) + size_of::<Blocks>()
    }

    #[cfg(feature = "test-hooks")]
    pub(super) fn built(&self) -> (u64, u64, u64) {
        self.built
    }

    #[cfg(feature = "test-hooks")]
    pub(super) fn note_sweeps(&mut self, sweeps: u32) {
        self.most_sweeps = self.most_sweeps.max(sweeps);
    }

    /// Makes these chunks and plant columns cold again without shortening either cache: their entries
    /// are renamed to places nothing asks for, and put where the next builds take their victims.
    #[cfg(feature = "test-hooks")]
    pub(super) fn make_cold(&mut self, chunks: &[ChunkPos], columns: &[ColumnPos]) {
        self.make_cold_where(|chunk| chunks.contains(&chunk), |column| columns.contains(&column));
    }

    /// [`Self::make_cold`] of all that either cache holds but these.
    #[cfg(feature = "test-hooks")]
    pub(super) fn cool(&mut self, keep_chunks: &[ChunkPos], keep_columns: &[ColumnPos]) {
        self.make_cold_where(|chunk| !keep_chunks.contains(&chunk), |column| !keep_columns.contains(&column));
    }

    #[cfg(feature = "test-hooks")]
    fn make_cold_where(&mut self, chunk: impl Fn(ChunkPos) -> bool, column: impl Fn(ColumnPos) -> bool) {
        /// Past every place a test asks for.
        const UNASKED: i32 = 1 << 20;
        let unasked = &mut self.unasked;
        self.cache.make_cold(
            |p| p.x < UNASKED && chunk(p),
            |entry| {
                *unasked += 1;
                entry.pos = ChunkPos::new(UNASKED + *unasked, 0, 0);
            },
            |p| p.x >= UNASKED,
        );
        self.plant_cache.make_cold(
            |c| c.x < UNASKED && column(c),
            |entry| {
                *unasked += 1;
                entry.col = ColumnPos::new(UNASKED + *unasked, 0);
            },
            |c| c.x >= UNASKED,
        );
    }

    /// Whether both caches hold as many entries as they ever do.
    #[cfg(feature = "test-hooks")]
    pub(super) fn caches_full(&self) -> bool {
        self.cache.is_full() && self.plant_cache.is_full()
    }

    /// Keeps what is cached of `spot` from being another build's victim, in place of what was kept;
    /// `None` lets all of it go.
    pub(super) fn keep(&mut self, spot: Option<SpotBox>) {
        self.kept = spot;
    }

    /// [`Self::keep`] for the box of the far round's unfinished turn, beside the other.
    #[cfg(test)]
    pub(super) fn keep_turn(&mut self, spot: Option<SpotBox>) {
        self.turn = spot;
    }

    #[cfg(test)]
    pub(super) fn kept(&self) -> Option<SpotBox> {
        self.kept
    }

    /// Has the cached chunk at `pos` answer for its ladders as one with more runs than are noted.
    #[cfg(test)]
    pub(super) fn crowd_ladders(&mut self, pos: ChunkPos) {
        self.cache.change(pos, |entry| entry.rungs = Rungs::Many);
    }

    /// [`Self::prepare_within`] with nothing to pay, for tests and benches.
    #[cfg(any(test, feature = "test-hooks"))]
    #[allow(clippy::too_many_arguments, reason = "disjoint sim stores passed without allocating a wrapper")]
    pub(super) fn prepare<'a>(
        &'a mut self,
        low: ChunkPos,
        high: ChunkPos,
        plant_cols: (ColumnPos, ColumnPos),
        residency: &'a Residency,
        store: &'a ChunkStore,
        table: &'a MorkBlockTable,
        plants: Option<&'a PlantRules>,
        removals: &'a PlantRemovalStore,
        held_only: bool,
    ) -> Prepared<'a> {
        let mut unbounded = u32::MAX;
        let spot = SpotBox { chunks: (low, high), columns: plant_cols };
        self.prepare_within(&mut unbounded, spot, residency, store, table, plants, removals, held_only)
            .expect("one call's builds cost less than u32::MAX")
    }

    /// Readies every in-world chunk of `spot` (none where `held_only`) and every in-world plant column of it
    /// (where `plants` is `Some`), resident, cached or built from its square, without ever blocking. The squares
    /// of all of them are asked for first, and where one is not there the answer is [`Prepared::Cold`]. Each
    /// build is paid out of `left`, in units of `cost`, before it is made: `None`, keeping what it has built,
    /// at the first that `left` does not cover.
    #[allow(clippy::too_many_arguments, reason = "disjoint sim stores passed without allocating a wrapper")]
    pub(super) fn prepare_within<'a>(
        &'a mut self,
        left: &mut u32,
        spot: SpotBox,
        residency: &'a Residency,
        store: &'a ChunkStore,
        table: &'a MorkBlockTable,
        plants: Option<&'a PlantRules>,
        removals: &'a PlantRemovalStore,
        held_only: bool,
    ) -> Option<Prepared<'a>> {
        // The table is asked first, before what is held, cached or edited: far ground is looked at only where
        // every square of the box, the plants' columns among them, is there.
        if !squares_there(store, spot) {
            return Some(Prepared::Cold);
        }
        #[cfg(any(test, feature = "test-hooks"))]
        let before = self.done;
        if !held_only {
            self.build_chunks(left, spot, residency, store, table)?;
        }
        if let Some(rules) = plants {
            self.prepare_plants(left, spot.columns, residency, store, rules, removals)?;
        }
        let view = FacetView {
            residency,
            store,
            table,
            cache: &self.cache,
            plant_rules: plants,
            plant_cache: &self.plant_cache,
            removals,
            held_only,
        };
        Some(Prepared::Ready {
            view,
            #[cfg(any(test, feature = "test-hooks"))]
            chunks_built: self.done.chunks + self.done.house_chunks - before.chunks - before.house_chunks,
            #[cfg(any(test, feature = "test-hooks"))]
            plants_built: self.done.columns - before.columns,
        })
    }

    /// Builds into `self.cache` the chunks of `spot` that neither residency nor it holds as they are now,
    /// their squares there; `None` where `left` did not cover the next.
    fn build_chunks(
        &mut self,
        left: &mut u32,
        spot: SpotBox,
        residency: &Residency,
        store: &ChunkStore,
        table: &MorkBlockTable,
    ) -> Option<()> {
        let (low, high) = spot.chunks;
        for cy in low.y..=high.y {
            for cz in low.z..=high.z {
                for cx in low.x..=high.x {
                    let pos = ChunkPos::new(cx, cy, cz);
                    if !pos.in_world() || residency.chunk_ground(pos).is_some() {
                        continue;
                    }
                    let edited_version = store.edited_state(pos).map(|s| s.version);
                    if self.cache.get(pos).is_some_and(|entry| entry.edited_version == edited_version) {
                        continue;
                    }
                    let sq = square_of(pos);
                    #[cfg(any(test, feature = "test-hooks"))]
                    let mut paid = 0;
                    let asked = store.with_square(sq, |map, built, seed| {
                        let has_building = built.has_building_in_chunk(pos);
                        // An edited chunk is made of what is stored, house or none.
                        let price =
                            if has_building && edited_version.is_none() { cost::HOUSE_CHUNK } else { cost::CHUNK };
                        *left = left.checked_sub(price)?;
                        #[cfg(any(test, feature = "test-hooks"))]
                        {
                            paid = price;
                        }
                        let ground = if store.copy_edited(pos, &mut self.scratch).is_some() {
                            let nodes = chunk_nodes(map, built, seed, pos);
                            chunk_ground_from(nodes, &self.scratch, table)
                        } else if has_building {
                            generate_map_chunk(&self.worldgen, table, map, built, seed, pos, &mut self.scratch)
                        } else {
                            ChunkGround::new(chunk_nodes(map, built, seed, pos))
                        };
                        // Only then was the chunk's content made, and no other chunk has a ladder that
                        // is not an edit.
                        let rungs = if has_building { Rungs::of(&self.scratch, table) } else { Rungs::NONE };
                        Some(CachedGround {
                            pos,
                            edited_version,
                            #[cfg(feature = "test-hooks")]
                            has_building,
                            ground,
                            rungs,
                        })
                    });
                    // Every square was asked for before this: one that is not there now is a fault, which the
                    // read has counted, and its chunk is left unread.
                    let Some(built_entry) = asked else { continue };
                    let entry = built_entry?;
                    #[cfg(feature = "test-hooks")]
                    let has_building = entry.has_building;
                    let held = [self.kept, self.turn];
                    self.cache
                        .put(entry, |p| spot.holds_chunk(p) || held.iter().flatten().any(|kept| kept.holds_chunk(p)));
                    #[cfg(any(test, feature = "test-hooks"))]
                    {
                        // What was built, by the price its kind has.
                        self.done.house_chunks += u32::from(paid == cost::HOUSE_CHUNK);
                        self.done.chunks += u32::from(paid != cost::HOUSE_CHUNK);
                    }
                    #[cfg(feature = "test-hooks")]
                    {
                        self.built.0 += 1;
                        self.built.1 += u64::from(has_building);
                    }
                }
            }
        }
        Some(())
    }

    /// Populates `self.plant_cache` for all in-world columns in `plant_cols`, their squares there; `None` where
    /// `left` did not cover the next.
    fn prepare_plants(
        &mut self,
        left: &mut u32,
        plant_cols: (ColumnPos, ColumnPos),
        residency: &Residency,
        store: &ChunkStore,
        rules: &PlantRules,
        removals: &PlantRemovalStore,
    ) -> Option<()> {
        let (p_low, p_high) = plant_cols;
        for cz in p_low.z..=p_high.z {
            for cx in p_low.x..=p_high.x {
                let col = ColumnPos::new(cx, cz);
                if !col.in_chunk_world() {
                    continue;
                }
                let plant_version = removals.version(col);
                if self.plant_cache.get(col).is_some_and(|entry| entry.plant_version == plant_version) {
                    continue;
                }
                let known = residency.column_plants(col, plant_version);
                #[cfg(test)]
                let known = residency.test_plants_column(col, removals.mask(col)).or(known);
                let col_plants = if let Some(known) = known {
                    known
                } else {
                    let sq = square_of(col.key());
                    let mask = removals.mask(col);
                    let rest = left.checked_sub(cost::PLANT_COLUMN)?;
                    // As for a chunk: a square that is not there now is a fault.
                    let Some(built) =
                        store.with_square(sq, |map, built, seed| ColumnPlants::of(map, rules, built, seed, col, mask))
                    else {
                        continue;
                    };
                    *left = rest;
                    #[cfg(any(test, feature = "test-hooks"))]
                    {
                        self.done.columns += 1;
                    }
                    #[cfg(feature = "test-hooks")]
                    {
                        self.built.2 += 1;
                    }
                    built
                };
                let entry = CachedPlants { col, plant_version, plants: col_plants };
                let held = [self.kept, self.turn];
                let in_call = |c: ColumnPos| (p_low.x..=p_high.x).contains(&c.x) && (p_low.z..=p_high.z).contains(&c.z);
                self.plant_cache.put(entry, |c| in_call(c) || held.iter().flatten().any(|kept| kept.holds_column(c)));
            }
        }
        Some(())
    }

    /// The entries each cache has room for.
    #[cfg(test)]
    pub(super) fn slots(&self) -> usize {
        self.cache.room()
    }

    #[cfg(test)]
    pub(super) fn set_cursors_for_test(&mut self, chunk: usize, plant: usize) {
        self.cache.set_cursor(chunk);
        self.plant_cache.set_cursor(plant);
    }
}

/// Borrowed [`facets::Ground`] + [`Ladders`] view over resident chunks and [`ReducedFaceted`]'s
/// chunk and plant caches, of a box whose squares [`ReducedFaceted::prepare_within`] found there.
pub(super) struct FacetView<'a> {
    residency: &'a Residency,
    store: &'a ChunkStore,
    table: &'a MorkBlockTable,
    cache: &'a Cache<CachedGround>,
    plant_rules: Option<&'a PlantRules>,
    plant_cache: &'a Cache<CachedPlants>,
    removals: &'a PlantRemovalStore,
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
        self.cache.get(at).map(|entry| &entry.ground)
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
        // A box that was readied has its columns as they are now. A gathering rounded out to whole cells
        // reaches further, where the cache may still hold a plant that has been removed since. A chunk
        // has no such case: whole cells end where chunks do.
        let version = self.removals.version(at);
        self.plant_cache.get(at).filter(|entry| entry.plant_version == version).map(|entry| entry.plants)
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
        match &self.cache.get(at.chunk())?.rungs {
            Rungs::Noted(runs) => runs.facing(at.index()),
            Rungs::Many => self.table.ladder(self.store.voxel(at).block()),
        }
    }
}

/// What the tier keeps between ticks and reads with.
pub(super) struct Reduced {
    /// The id the round goes on from: that of the first mob the last tick had no reads left for.
    next: u16,
    /// Which turn is being served; 0 is none, so that nothing is remembered from before the first.
    turn: u64,
    /// Old ground's alone: new ground is never read voxel by voxel outside what is held.
    reader: Option<PointReader>,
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
    /// What the far round may spend in a tick, in hundredths of a unit: `cost::FAR_CAP` but where a
    /// test sets it.
    cap: u32,
    /// What the last pass over edits takes off that.
    touched: u32,
    /// What the last far round paid, in hundredths.
    #[cfg(test)]
    paid: u32,
}

impl Reduced {
    pub(super) fn new(store: &ChunkStore, edits: usize, actors: usize) -> Self {
        let faceted_on = store.worldgen().is_faceted();
        let faceted = faceted_on.then(|| ReducedFaceted::new(*store.worldgen(), facet_slots(actors)));
        let reader = (!faceted_on).then(|| PointReader::new(*store.worldgen(), store.terrain_seed()));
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
            cap: cost::FAR_CAP,
            touched: 0,
            #[cfg(test)]
            paid: 0,
        }
    }

    /// Sets what the far round may spend in a tick, in hundredths of a unit.
    #[cfg(any(test, feature = "test-hooks"))]
    pub(super) fn set_cap(&mut self, hundredths: u32) {
        self.cap = hundredths;
    }

    pub(super) const fn bytes(edits: usize, faceted: bool, actors: usize) -> usize {
        let boxes = if edits > 16 { edits } else { 16 };
        REMEMBERED * size_of::<Option<Read>>()
            + edits * size_of::<VoxelPos>()
            + if faceted {
                ReducedFaceted::bytes(facet_slots(actors)) + boxes * size_of::<([i32; 3], [i32; 3])>()
            } else {
                0
            }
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
        self.reader.as_mut().expect("only old ground is read by point")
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
            reader: self.reader.as_mut(),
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
    reader: Option<&'a mut PointReader>,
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
    // The way down is gathered with the place itself: a gathering costs more than what is asked of it.
    if cells.overlaps_actor(&body, radius) {
        return (GroundCheck::InBlock, *state);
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
            None => self.store.edited_voxel(at).unwrap_or_else(|| {
                Voxel::bare(turn.reader.as_mut().expect("only old ground is read by point").block(at))
                    .expect("worldgen places the palette's blocks")
            }),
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
    square_misses: u64,
}

impl Sim {
    /// Ends the way of each standing mob of the tier whose box holds a voxel edited since the last pass, and makes
    /// it due: its turn checks its place before anything else. A falling one with such a voxel about its body looks
    /// on its next tick of fall whether it is in it, and so does a walker of the full tier in the air, which may be a
    /// faller before this tick ends.
    pub(super) fn touch_reduced(&mut self, shared: &Shared) {
        self.reduced.touched = 0;
        if self.reduced.notes.is_empty() && self.reduced.plant_boxes.is_empty() && !self.reduced.dropped {
            return;
        }
        // Looks of a mob against an edit, for what the far round is charged: the most this pass can
        // make, whatever it leaves out once a mob is touched.
        let (edits, mut looks) = ((self.reduced.notes.len() + self.reduced.plant_boxes.len()) as u64, 0_u64);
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
                Tier::Full if !actor.state.mode.on_foot() || actor.state.grounded => {}
                Tier::Standing { ref mut ask_at, .. } => {
                    looks += edits;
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
                    looks += edits;
                    way.look |= touched(&body);
                }
            }
        }
        let charge = looks.div_ceil(cost::FAR_TOUCH_LOOKS).min(u64::from(cost::FAR_TOUCH_MOST));
        self.reduced.touched = u32::try_from(charge).expect("at most the charge's bound");
        if let Some(faceted) = self.reduced.faceted.as_mut() {
            faceted.release_edited(&self.reduced.notes, &self.reduced.plant_boxes, self.reduced.dropped);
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
    ///
    /// On faceted ground the round is [`Self::serve_far_round`], which counts its work instead.
    pub(super) fn serve_reduced(&mut self, shared: &Shared) {
        if self.store.worldgen().is_faceted() {
            self.serve_far_round(shared);
            return;
        }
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
        MorkMovementMode::Walk
        | MorkMovementMode::LyingDown
        | MorkMovementMode::Prone
        | MorkMovementMode::GettingUp => rests_on(habitus, &state.position, ground),
        MorkMovementMode::Climb => held() || rests_on(habitus, &state.position, ground),
        MorkMovementMode::Fly | MorkMovementMode::FlyThrough => true,
    }
}
