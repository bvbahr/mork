//! The actors the sim holds, the players and the mobs, and how they rank for one client. One table of a fixed capacity, whose slot numbers are the ids clients are told
//! (D-PEN2IMC2LDAPWBO2): an actor is an actor whoever decides what it does.

use std::collections::BTreeMap;
use std::iter;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{MorkHabitus, ServerPlayersContent};
use mork_core::movement::facets::{self, ChunkGround};
use mork_core::movement::{
    ActorState, Ladders, Solids, heading_sin_cos, overlaps_solid, reach_columns, rests_on, stand,
};
use mork_core::protocol::{ActorWire, Deed, INCARNATIONS, LastDeed};
use mork_core::world::block::{Facing, MorkBlockTable};
use mork_core::world::chunk::{Blocks, air};
use mork_core::world::coords::{EDGE, MAX_Y, MIN_Y, SHIFT, VOXEL_METRES};
use mork_core::world::ground::{MapSquares, chunk_ground_from, chunk_nodes, generate_map_chunk};
use mork_core::world::light::{MAX_BODY_VOXELS, NO_TOP};
use mork_core::world::plants::{ColumnPlants, PlantRemovalStore, PlantRules};
use mork_core::world::store::ChunkStore;
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};

use crate::mobs::yaw_from_radians;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Actor {
    /// Its kind's number in the actors content: the habitus it moves by and the model it is drawn as.
    pub(crate) kind: u8,
    pub(crate) state: ActorState,
    /// The last thing it did that others see done, `None` until it has: clients are told it as state, its age with it.
    pub(crate) last_deed: Option<Done>,
    /// Whether it is chasing a target, which a mob's brain sets and clients are told as state; a player never is.
    pub(crate) chasing: bool,
    /// The item it wields, a number among the items content's, 0 for an empty hand: a player's is its
    /// character's wielded slot's, set as it enters the world; actors that are not players hold none.
    pub(crate) wielded: u8,
}

/// A deed of an actor's: what it did and the tick its age counts from, a build's taking effect or a swing's start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Done {
    pub(crate) deed: Deed,
    pub(crate) tick: u64,
}

impl Actor {
    /// An actor of `kind` in `state` that has done nothing yet and wields nothing.
    pub(crate) const fn new(kind: u8, state: ActorState) -> Self {
        Self { kind, state, last_deed: None, chasing: false, wielded: 0 }
    }

    /// What clients are told of it at `tick`, as the id and incarnation of `handle`.
    pub(crate) fn wire(&self, handle: ActorHandle, tick: u64) -> ActorWire {
        let last_deed = self.last_deed.map(|done| LastDeed::aged(done.deed, tick.saturating_sub(done.tick)));
        ActorWire {
            id: handle.id,
            incarnation: handle.incarnation(),
            kind: self.kind,
            state: self.state,
            last_deed,
            chasing: self.chasing,
            wielded: self.wielded,
        }
    }
}

/// One occupant of an actor slot, told apart from every other the slot holds over time: the
/// server keys actors, hunt targets, desk calls and wander streams by it, so that a handle kept
/// past its actor reaches nobody, until the slot's generation counter wraps past `u32::MAX` back
/// to 1 and an old handle could name a new occupant. The wire keeps only the slot as the actor's id, and the low bits
/// of the generation as its incarnation (`ActorHandle::incarnation`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActorHandle {
    /// The slot, which is the id clients are told.
    pub id: u16,
    /// How many actors the slot has held, this one included; 0 is no actor's.
    pub generation: u32,
}

impl ActorHandle {
    /// A handle that names no actor, as no actor's generation is 0.
    pub const NONE: Self = Self { id: 0, generation: 0 };

    /// What clients are told of the generation: its count wrapped to the wire's width.
    pub fn incarnation(self) -> u8 {
        u8::try_from(self.generation % u32::from(INCARNATIONS)).expect("a remainder of the wire's width fits")
    }
}

/// The generation of the actor a slot takes after `generation`; past the last it starts over at 1.
fn next_generation(generation: u32) -> u32 {
    generation.checked_add(1).unwrap_or(1)
}

/// Why no actor can be put in the table: every slot is taken, or every free one is held back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoSlot {
    /// Every slot holds an actor.
    Full,
    /// A slot is free, but each was freed too lately to be given to another actor yet.
    Held,
}

/// The actors, in slots whose numbers are the ids clients are told. A freed slot is held back from
/// reuse for more than `hold_ticks` ticks, so that every word clients may still hear of its old
/// actor is over before a new actor's first (D-PLHL4VJV6T22U665): the table's capacity counts the
/// held slots, live actors and held slots alike, and its live capacity is the capacity less the
/// slots held at that moment.
pub(crate) struct ActorTable {
    slots: Box<[Option<Actor>]>,
    /// The generation of each slot's latest actor, kept after it leaves so that its handle stays stale.
    generations: Box<[u32]>,
    /// The last tick each slot is held through after its actor left (meaningless for a slot never
    /// used, which its generation of 0 tells). Saturating, so that a hold reaching past the last
    /// tick is held through it and never released early.
    last_held: Box<[u64]>,
    /// How many ticks a freed slot is held for, after the tick it was freed in: the told wire's
    /// expiry horizon `E_t`, so that a slot freed at tick `d` is reusable from `d + E_t + 1`.
    hold_ticks: u64,
    /// The tick the sim is running, which frees and spawns are stamped with.
    now: u64,
}

impl ActorTable {
    pub(crate) fn new(capacity: usize, hold_ticks: u8) -> Self {
        Self {
            slots: vec![None; capacity].into_boxed_slice(),
            generations: vec![0; capacity].into_boxed_slice(),
            last_held: vec![0; capacity].into_boxed_slice(),
            hold_ticks: u64::from(hold_ticks),
            now: 0,
        }
    }

    pub(crate) const fn bytes(capacity: usize) -> usize {
        capacity * (size_of::<Option<Actor>>() + size_of::<u32>() + size_of::<u64>())
    }

    /// The table is at `tick`, which the slots freed and taken from now on are judged against.
    pub(crate) fn begin_tick(&mut self, tick: u64) {
        self.now = tick;
    }

    /// The first slot that holds no actor and is not held back, or why there is none.
    pub(crate) fn vacancy(&self) -> Result<usize, NoSlot> {
        let mut held = false;
        for (index, slot) in self.slots.iter().enumerate() {
            if slot.is_some() {
                continue;
            }
            if self.generations[index] == 0 || self.now > self.last_held[index] {
                return Ok(index);
            }
            held = true;
        }
        Err(if held { NoSlot::Held } else { NoSlot::Full })
    }

    /// Puts `actor` in the first slot free of its hold and returns its handle, or why it cannot.
    pub(crate) fn spawn(&mut self, actor: Actor) -> Result<ActorHandle, NoSlot> {
        let index = self.vacancy()?;
        self.slots[index] = Some(actor);
        let generation = next_generation(self.generations[index]);
        self.generations[index] = generation;
        let id = u16::try_from(index).expect("content bounds the actors to what an id holds");
        Ok(ActorHandle { id, generation })
    }

    /// Removes the actor `handle` names, holding its slot back from the next actor; whether it was
    /// there.
    pub(crate) fn despawn(&mut self, handle: ActorHandle) -> bool {
        let Some(slot) = self.slots.get_mut(usize::from(handle.id)) else { return false };
        let held = self.generations[usize::from(handle.id)] == handle.generation && slot.is_some();
        if held {
            *slot = None;
            self.last_held[usize::from(handle.id)] = self.now.saturating_add(self.hold_ticks);
        }
        held
    }

    /// The actor `handle` names, if it still holds its slot.
    pub(crate) fn get(&self, handle: ActorHandle) -> Option<&Actor> {
        let actor = self.slots.get(usize::from(handle.id))?.as_ref()?;
        (self.generations[usize::from(handle.id)] == handle.generation).then_some(actor)
    }

    pub(crate) fn get_mut(&mut self, handle: ActorHandle) -> Option<&mut Actor> {
        let actor = self.slots.get_mut(usize::from(handle.id))?.as_mut()?;
        (self.generations[usize::from(handle.id)] == handle.generation).then_some(actor)
    }

    /// Whoever holds the slot `id`, with its handle.
    pub(crate) fn occupant(&self, id: u16) -> Option<(ActorHandle, &Actor)> {
        let index = usize::from(id);
        let actor = self.slots.get(index)?.as_ref()?;
        Some((ActorHandle { id, generation: self.generations[index] }, actor))
    }

    pub(crate) fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// Every actor with its handle, in id order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (ActorHandle, &Actor)> {
        (0..self.slots.len()).filter_map(|index| self.occupant(u16::try_from(index).expect("an id fits")))
    }
}

/// What `spawn_state_at` searched while looking for ground with headroom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchTally {
    /// Candidate `(x, z)` columns passed to `stand`.
    pub places_tried: u32,
    /// Column scans (`topmost_below_seeded`) performed while descending under overhangs.
    pub steps: u32,
    /// Voxel solidity reads made across column scans and headroom checks.
    pub voxels_read: u32,
    /// Distinct voxel columns in the window searched all the way down to their terrain seed top.
    pub columns_to_seed_top: u32,
}

/// How far down a column `spawn_state_at` counts ground once it has descended past what stands in
/// its way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ground {
    /// Down to the ground the terrain seed made: below it is rock, and no place to start a life.
    Seed,
    /// All the way down: ground below the seed's top, where it was dug out, is ground.
    Whole,
}

/// Stands an actor of `habitus` at `(x, z)` searching up to `search` columns either side along x,
/// returning its state (if room was found) and the search tally.
pub(crate) fn spawn_state_at(
    x: i32,
    z: i32,
    search: i32,
    ground: Ground,
    habitus: &MorkHabitus,
    world: &ChunkStore,
    table: &MorkBlockTable,
) -> (Option<ActorState>, SearchTally) {
    let reach = reach_columns(habitus);
    let (west, east) = (x.saturating_sub(search + reach), x.saturating_add(search + reach));
    let (north, south) = (z.saturating_sub(reach), z.saturating_add(reach));
    for cx in (west >> SHIFT)..=(east >> SHIFT) {
        for cz in (north >> SHIFT)..=(south >> SHIFT) {
            if !ChunkPos::new(cx, 0, cz).in_world() {
                return (None, SearchTally::default());
            }
        }
    }
    let width = 2 * (search + reach) + 1;
    let solid = |block| table.solid(block);
    let mut columns = [None::<Searched>; WINDOW];
    let mut tally = SearchTally::default();
    let voxels_read = std::cell::Cell::new(0u32);
    let mut state = None;
    for along in iter::once(0).chain((1..=search).flat_map(|d| [d, -d])) {
        tally.places_tried += 1;
        let mut top = |cx: i32, cz: i32, below: i32| {
            let slot = usize::try_from((cz - north) * width + cx - west).expect("a covered column is in the window");
            let column = columns[slot].get_or_insert_with(|| Searched {
                seed_top: world.seed_top(cx, cz, solid),
                below: i32::MIN,
                found: NO_TOP,
                reached_seed_top: false,
            });
            if !(below <= column.below && column.found < below) {
                tally.steps += 1;
                let count_solid = |block| {
                    voxels_read.set(voxels_read.get() + 1);
                    solid(block)
                };
                column.found = world.topmost_below_seeded(VoxelPos::new(cx, below, cz), column.seed_top, count_solid);
                column.below = below;
                if column.found <= column.seed_top && !column.reached_seed_top {
                    column.reached_seed_top = true;
                    tally.columns_to_seed_top += 1;
                }
            }
            let under_seed = below < MAX_Y && column.found < column.seed_top;
            if ground == Ground::Seed && under_seed { NO_TOP } else { column.found }
        };
        let mut solid_at = |cx, cy, cz| {
            voxels_read.set(voxels_read.get() + 1);
            solid(world.voxel(VoxelPos::new(cx, cy, cz)).block())
        };
        if let Some(found) = stand(habitus, x + along, z, &mut top, &mut solid_at) {
            state = Some(found);
            break;
        }
    }
    tally.voxels_read = voxels_read.get();
    (state, tally)
}

/// Stands a mob of `habitus` at `(x, z)` facing `heading_deg`, searching the full spacing-0 window.
pub(crate) fn spawn_mob_state(
    x: i32,
    z: i32,
    heading_deg: f32,
    habitus: &MorkHabitus,
    world: &ChunkStore,
    table: &MorkBlockTable,
) -> (Option<ActorState>, SearchTally) {
    let (mut state, tally) = spawn_state_at(x, z, search_columns(0, habitus), Ground::Seed, habitus, world, table);
    if let Some(ref mut s) = state {
        s.yaw = yaw_from_radians(heading_deg.to_radians());
    }
    (state, tally)
}

/// Where a new player of `seat`, an actor of `habitus`, stands: in the seat's spawn column, on the
/// highest voxel there that `table` says is solid, as `world` has it now, its buildings and edits
/// included, with room over it for the player's box inside the world. Where only what was built
/// over the ground stands in the way, as a roof at the world's top does, the player stands under
/// it on the highest with room, down to the ground the terrain seed made. Where nothing has room
/// down to there, as when a pillar to the world's top stands in a column the box covers, the player
/// stands in the nearest column along x that has room, up x before down it, no farther than
/// `search_columns` says; `None` where none has, so that the join is declined rather than the
/// player put in rock. What the sim will hold of those chunks is what the world has, so the player
/// stands there however late they are held, and stands still until they are.
pub(crate) fn spawn_state(
    players: &ServerPlayersContent,
    habitus: &MorkHabitus,
    seat: usize,
    world: &ChunkStore,
    table: &MorkBlockTable,
) -> Option<ActorState> {
    let seat = i32::try_from(seat).expect("content bounds the seats");
    let (x, z) = (players.spawn_x + seat * players.spawn_spacing_voxels, players.spawn_z);
    let search = search_columns(players.spawn_spacing_voxels, habitus);
    spawn_state_at(x, z, search, Ground::Seed, habitus, world, table).0
}

/// What stops an actor in `world` as it has it now, edits included: a voxel `table` says is solid,
/// and what lies past the world's heights.
struct WorldSolids<'a> {
    world: &'a ChunkStore,
    table: &'a MorkBlockTable,
}

impl Solids for WorldSolids<'_> {
    fn solid(&self, [x, y, z]: [i32; 3]) -> bool {
        !(MIN_Y..MAX_Y).contains(&y) || self.table.solid(self.world.voxel(VoxelPos::new(x, y, z)).block())
    }
}

impl Ladders for WorldSolids<'_> {
    fn ladder(&self, [x, y, z]: [i32; 3]) -> Option<Facing> {
        (MIN_Y..MAX_Y)
            .contains(&y)
            .then(|| self.table.ladder(self.world.voxel(VoxelPos::new(x, y, z)).block()))
            .flatten()
    }
}

/// Where a character that `left` enters the world: as it left, unless its box overlaps solid voxels
/// there, as it does after a flight through blocks or a build over it while it was away, where
/// walking would hold it fast (D-O6BDOCIVQ4Z5N5CU). It then stands on the highest place of its
/// column with room for its box, however far down, as ground dug out below the terrain seed's is
/// ground, facing as it did, whatever it was granted; and as it left, held, where its column has none.
/// Where it enters the world it stands or it does not, as the world has it now: one that stands there
/// enters grounded, so that its first step is no landing, and one whose ground was taken away while it
/// was gone enters falling, and lands.
pub(crate) fn rejoin_state(
    left: ActorState,
    habitus: &MorkHabitus,
    world: &ChunkStore,
    table: &MorkBlockTable,
) -> ActorState {
    let left = left.unattached();
    let solids = WorldSolids { world, table };
    if !overlaps_solid(habitus, &left.position, &solids) {
        return ActorState { grounded: rests_on(habitus, &left.position, &solids), ..left };
    }
    let [x, _, z] = left.position.voxel();
    spawn_state_at(x, z, 0, Ground::Whole, habitus, world, table).0.map_or(left, |stood| ActorState {
        yaw: left.yaw,
        pitch: left.pitch,
        ..stood
    })
}

/// On-demand [`facets::Ground`] + [`Ladders`] view over [`ChunkStore`] for discrete spawn and
/// rejoin placement on faceted worlds.
struct StoreFacetGround<'a> {
    world: &'a ChunkStore,
    table: &'a MorkBlockTable,
    plants: Option<&'a PlantRules>,
    removals: Option<&'a PlantRemovalStore>,
    grounds: BTreeMap<ChunkPos, ChunkGround>,
    scratch: Box<Blocks>,
}

impl<'a> StoreFacetGround<'a> {
    fn new(
        world: &'a ChunkStore,
        table: &'a MorkBlockTable,
        plants: Option<&'a PlantRules>,
        removals: Option<&'a PlantRemovalStore>,
    ) -> Self {
        Self { world, table, plants, removals, grounds: BTreeMap::new(), scratch: air() }
    }

    /// Populates `ChunkGround` for every in-world chunk in `low..=high` not yet cached.
    fn populate(&mut self, low: ChunkPos, high: ChunkPos) {
        let Some(squares) = self.world.squares() else { return };
        let wg = self.world.worldgen();
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "chunk edge is 16")]
        let edge = EDGE as i32;
        for cy in low.y..=high.y {
            for cz in low.z..=high.z {
                for cx in low.x..=high.x {
                    let pos = ChunkPos::new(cx, cy, cz);
                    if !pos.in_world() || self.grounds.contains_key(&pos) {
                        continue;
                    }
                    let sq = MapSquares::square_of(pos);
                    if squares.with_square(sq, |_| ()).is_none() {
                        squares.warm(sq);
                    }
                    let low_v = pos.voxel(0);
                    let ground = squares
                        .with_square(sq, |built| {
                            let edited = self.world.copy_edited(pos, &mut self.scratch).is_some();
                            if edited {
                                let nodes = chunk_nodes(squares.map(), built, squares.seed(), pos);
                                return chunk_ground_from(nodes, &self.scratch, self.table);
                            }
                            let has_house = built.houses.iter().any(|h| {
                                h.min[0] < low_v.x + edge
                                    && h.min[0] + h.size[0] > low_v.x
                                    && h.min[1] < low_v.z + edge
                                    && h.min[1] + h.size[1] > low_v.z
                            });
                            if has_house {
                                generate_map_chunk(
                                    wg,
                                    self.table,
                                    squares.map(),
                                    built,
                                    squares.seed(),
                                    pos,
                                    &mut self.scratch,
                                )
                            } else {
                                ChunkGround::new(chunk_nodes(squares.map(), built, squares.seed(), pos))
                            }
                        })
                        .expect("square was warmed");
                    self.grounds.insert(pos, ground);
                }
            }
        }
    }
}

impl facets::Ground for StoreFacetGround<'_> {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        self.grounds.get(&at)
    }

    fn plant_rules(&self) -> Option<&PlantRules> {
        self.plants
    }

    fn plant_column(&self, at: ColumnPos) -> Option<ColumnPlants> {
        if !at.in_chunk_world() {
            return Some(ColumnPlants::EMPTY);
        }
        let (Some(squares), Some(rules)) = (self.world.squares(), self.plants) else {
            return Some(ColumnPlants::EMPTY);
        };
        let mask = self.removals.map_or(0, |r| r.mask(at));
        let sq = MapSquares::square_of(at.key());
        squares.with_square(sq, |built| ColumnPlants::of(squares.map(), rules, &built.list, squares.seed(), at, mask))
    }
}

impl Ladders for StoreFacetGround<'_> {
    fn ladder(&self, [x, y, z]: [i32; 3]) -> Option<Facing> {
        (MIN_Y..MAX_Y)
            .contains(&y)
            .then(|| self.table.ladder(self.world.voxel(VoxelPos::new(x, y, z)).block()))
            .flatten()
    }
}

/// Stands an actor of `reach`'s kind at `(x, z)` on faceted ground, searching up to `search`
/// columns either side along x.
#[allow(clippy::too_many_arguments, reason = "discrete spawn parameters mirror spawn_state_at plus plant context")]
pub(crate) fn spawn_state_at_faceted(
    x: i32,
    z: i32,
    search: i32,
    ground_kind: Ground,
    reach: &facets::Reach,
    world: &ChunkStore,
    table: &MorkBlockTable,
    plants: Option<&PlantRules>,
    removals: Option<&PlantRemovalStore>,
) -> (Option<ActorState>, SearchTally) {
    let habitus = reach.habitus();
    let reach_cols = facets::reach_columns(habitus);
    let (west, east) = (x.saturating_sub(search + reach_cols), x.saturating_add(search + reach_cols));
    let (north, south) = (z.saturating_sub(reach_cols), z.saturating_add(reach_cols));
    for cx in (west >> SHIFT)..=(east >> SHIFT) {
        for cz in (north >> SHIFT)..=(south >> SHIFT) {
            if !ChunkPos::new(cx, 0, cz).in_world() {
                return (None, SearchTally::default());
            }
        }
    }
    if let Some(squares) = world.squares() {
        let plant_pad = if plants.is_some() { facets::R_PLANT_MAX / facets::VOXEL + 1 } else { 0 };
        let sq_low = MapSquares::square_of_voxel(west.saturating_sub(plant_pad), north.saturating_sub(plant_pad));
        let sq_high = MapSquares::square_of_voxel(east.saturating_add(plant_pad), south.saturating_add(plant_pad));
        for sx in sq_low[0]..=sq_high[0] {
            for sz in sq_low[1]..=sq_high[1] {
                if squares.with_square([sx, sz], |_| ()).is_none() {
                    squares.warm([sx, sz]);
                }
            }
        }
    }
    #[allow(clippy::cast_possible_truncation, reason = "actor height is a handful of voxels")]
    let body_voxels = (habitus.height / VOXEL_METRES).ceil() as i32 + 2;
    let plant_head_voxels = plants.map_or(0, |rules| {
        let max_mm = rules.kinds.iter().filter(|k| k.flat_top()).map(|k| k.height_mm).max().unwrap_or(0);
        let voxels = u32::try_from(max_mm.max(0)).unwrap_or(0).div_ceil(500);
        i32::try_from(voxels).unwrap_or(0)
    });
    let solid = |block| table.solid(block);
    let mut cells = facets::Cells::new(reach.limit());
    let mut store_ground = StoreFacetGround::new(world, table, plants, removals);
    let mut tally = SearchTally::default();
    let mut state = None;
    for along in iter::once(0).chain((1..=search).flat_map(|d| [d, -d])) {
        tally.places_tried += 1;
        let col_x = x + along;
        let mut min_seed = MAX_Y;
        let mut max_top = MIN_Y;
        for vz in (z - reach_cols)..=(z + reach_cols) {
            for vx in (col_x - reach_cols)..=(col_x + reach_cols) {
                let seed_top = world.seed_top(vx, vz, solid);
                let top = world.topmost_below_seeded(VoxelPos::new(vx, MAX_Y, vz), seed_top, solid);
                if seed_top != NO_TOP {
                    min_seed = min_seed.min(seed_top);
                }
                if top != NO_TOP {
                    max_top = max_top.max(top);
                }
                tally.steps += 1;
            }
        }
        let y_end = (max_top.saturating_add(2 + body_voxels + plant_head_voxels)).min(MAX_Y);
        let seed_start = if min_seed < MAX_Y { (min_seed - 2).max(MIN_Y) } else { MIN_Y };
        let try_range = |store_ground: &mut StoreFacetGround<'_>, cells: &mut facets::Cells, y_start: i32| {
            let low = ChunkPos::new(
                (col_x - reach_cols - 1) >> SHIFT,
                (y_start - 1).max(MIN_Y) >> SHIFT,
                (z - reach_cols - 1) >> SHIFT,
            );
            let high = ChunkPos::new(
                (col_x + reach_cols + 1) >> SHIFT,
                (y_end + 1).min(MAX_Y - 1) >> SHIFT,
                (z + reach_cols + 1) >> SHIFT,
            );
            store_ground.populate(low, high);
            facets::stand(cells, reach, col_x, z, y_start..y_end, store_ground)
        };
        let found = try_range(&mut store_ground, &mut cells, seed_start).or_else(|| {
            (ground_kind == Ground::Whole && seed_start > MIN_Y)
                .then(|| try_range(&mut store_ground, &mut cells, MIN_Y))
                .flatten()
        });
        if let Some(found) = found {
            state = Some(found);
            break;
        }
    }
    (state, tally)
}

/// Faceted-ground equivalent of [`spawn_mob_state`].
#[allow(clippy::too_many_arguments, reason = "discrete spawn parameters mirror spawn_state_at_faceted")]
pub(crate) fn spawn_mob_state_faceted(
    x: i32,
    z: i32,
    heading_deg: f32,
    reach: &facets::Reach,
    world: &ChunkStore,
    table: &MorkBlockTable,
    plants: Option<&PlantRules>,
    removals: Option<&PlantRemovalStore>,
) -> (Option<ActorState>, SearchTally) {
    let mut search = search_columns_faceted(0, reach.habitus());
    if plants.is_some() {
        search = search.max(facets::reach_columns(reach.habitus()) + facets::R_PLANT_MAX / facets::VOXEL + 1);
    }
    let (mut state, tally) = spawn_state_at_faceted(x, z, search, Ground::Seed, reach, world, table, plants, removals);
    if let Some(ref mut s) = state {
        s.yaw = yaw_from_radians(heading_deg.to_radians());
    }
    (state, tally)
}

/// Whether an actor of `habitus` at `position` overlaps any standing (unremoved) plant cylinder.
/// Uses the exact same integer circle-vs-cylinder rule as `facets::Cells::overlaps_actor` without
/// inspecting terrain blocks, so saved mobs inside placed blocks or mid-air stay untouched.
fn overlaps_standing_plant(
    habitus: &MorkHabitus,
    position: &MorkPosition,
    world: &ChunkStore,
    plants: Option<&PlantRules>,
    removals: Option<&PlantRemovalStore>,
) -> bool {
    let (Some(squares), Some(rules)) = (world.squares(), plants) else {
        return false;
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "chunk edge is 16 voxels")]
    let chunk_u: i32 = mork_core::world::coords::EDGE as i32 * facets::VOXEL;
    let body_box = facets::BodyBox::new(habitus.radius, habitus.height);
    let radius = body_box.radius;
    let body = body_box.at(facets::feet_of(position));
    let bx = i32::midpoint(body.low[0], body.high[0]);
    let bz = i32::midpoint(body.low[2], body.high[2]);
    let x_first = body.low[0].saturating_sub(facets::R_PLANT_MAX).div_euclid(chunk_u);
    let x_last = (body.high[0].saturating_add(facets::R_PLANT_MAX) - 1).div_euclid(chunk_u);
    let z_first = body.low[2].saturating_sub(facets::R_PLANT_MAX).div_euclid(chunk_u);
    let z_last = (body.high[2].saturating_add(facets::R_PLANT_MAX) - 1).div_euclid(chunk_u);
    let ox = i64::from(position.chunk[0]) * i64::from(chunk_u);
    let oy = i64::from(position.chunk[1]) * i64::from(chunk_u);
    let oz = i64::from(position.chunk[2]) * i64::from(chunk_u);
    for cz in z_first..=z_last {
        for cx in x_first..=x_last {
            let (Some(wx), Some(wz)) = (position.chunk[0].checked_add(cx), position.chunk[2].checked_add(cz)) else {
                continue;
            };
            let col = ColumnPos::new(wx, wz);
            if !col.in_chunk_world() {
                continue;
            }
            let sq = MapSquares::square_of(col.key());
            if squares.with_square(sq, |_| ()).is_none() {
                squares.warm(sq);
            }
            let mask = removals.map_or(0, |r| r.mask(col));
            let col_plants = squares
                .with_square(sq, |built| ColumnPlants::of(squares.map(), rules, &built.list, squares.seed(), col, mask))
                .expect("square was warmed");
            for (_, plant) in col_plants.iter(col) {
                let kind = rules.kind(plant.kind);
                let base_y = plant.base_y_units(kind) - oy;
                let top_y = plant.top_y_units(kind) - oy;
                if i64::from(body.low[1]) >= top_y || i64::from(body.high[1]) <= base_y {
                    continue;
                }
                let [px, pz] = plant.centre_units();
                let dx = i128::from(bx) - i128::from(px - ox);
                let dz = i128::from(bz) - i128::from(pz - oz);
                let sum = i128::from(radius) + i128::from(kind.radius_units());
                if dx * dx + dz * dz < sum * sum {
                    return true;
                }
            }
        }
    }
    false
}

/// Restores a saved mob's state on faceted ground (`DESIGN-obstacles.md` §2 case 4): removal masks
/// are already loaded before this runs, so a mob whose saved place overlaps a still-standing plant
/// is relocated to a clear standing spot before registration while any other saved mob keeps its
/// exact saved position and clamped velocity.
pub(crate) fn restore_mob_state_faceted(
    saved: ActorState,
    reach: &facets::Reach,
    world: &ChunkStore,
    table: &MorkBlockTable,
    plants: Option<&PlantRules>,
    removals: Option<&PlantRemovalStore>,
) -> ActorState {
    let habitus = reach.habitus();
    let velocity = facets::held_to_speeds(habitus, saved.velocity);
    if !overlaps_standing_plant(habitus, &saved.position, world, plants, removals) {
        return ActorState { velocity, ..saved };
    }
    let search = search_columns_faceted(0, habitus)
        .max(facets::reach_columns(habitus) + facets::R_PLANT_MAX / facets::VOXEL + 1);
    let [vx, _, vz] = saved.position.voxel();
    let found = iter::once(0).chain((1..=search).flat_map(|d| [d, -d])).find_map(|dz| {
        spawn_state_at_faceted(vx, vz.saturating_add(dz), search, Ground::Whole, reach, world, table, plants, removals)
            .0
    });
    found.map_or(ActorState { velocity, ..saved }, |stood| ActorState { yaw: saved.yaw, pitch: saved.pitch, ..stood })
}

/// Faceted-ground equivalent of [`spawn_state`].
pub(crate) fn spawn_state_faceted(
    players: &ServerPlayersContent,
    reach: &facets::Reach,
    seat: usize,
    world: &ChunkStore,
    table: &MorkBlockTable,
    plants: Option<&PlantRules>,
    removals: Option<&PlantRemovalStore>,
) -> Option<ActorState> {
    let seat = i32::try_from(seat).expect("content bounds the seats");
    let (x, z) = (players.spawn_x + seat * players.spawn_spacing_voxels, players.spawn_z);
    let search = search_columns_faceted(players.spawn_spacing_voxels, reach.habitus());
    spawn_state_at_faceted(x, z, search, Ground::Seed, reach, world, table, plants, removals).0
}

/// Faceted-ground equivalent of [`rejoin_state`].
pub(crate) fn rejoin_state_faceted(
    left: ActorState,
    reach: &facets::Reach,
    world: &ChunkStore,
    table: &MorkBlockTable,
    plants: Option<&PlantRules>,
    removals: Option<&PlantRemovalStore>,
) -> ActorState {
    let left = left.unattached();
    let habitus = reach.habitus();
    let mut cells = facets::Cells::new(reach.limit());
    let mut store_ground = StoreFacetGround::new(world, table, plants, removals);
    let [cx, cy, cz] = left.position.chunk;
    store_ground.populate(ChunkPos::new(cx - 1, cy - 1, cz - 1), ChunkPos::new(cx + 1, cy + 1, cz + 1));
    if !facets::overlaps_solid(&mut cells, habitus, &left.position, &store_ground) {
        return ActorState { grounded: facets::rests(&mut cells, reach, &left.position, &store_ground), ..left };
    }
    let search = search_columns_faceted(0, habitus).max(if plants.is_some() {
        facets::reach_columns(habitus) + facets::R_PLANT_MAX / facets::VOXEL + 1
    } else {
        0
    });
    let [x, _, z] = left.position.voxel();
    let found = iter::once(0).chain((1..=search).flat_map(|d| [d, -d])).find_map(|dz| {
        spawn_state_at_faceted(x, z.saturating_add(dz), search, Ground::Whole, reach, world, table, plants, removals).0
    });
    found.map_or(left, |stood| ActorState { yaw: left.yaw, pitch: left.pitch, ..stood })
}

fn search_columns_faceted(spacing_voxels: i32, habitus: &MorkHabitus) -> i32 {
    let clear = 2 * facets::reach_columns(habitus) + 1;
    let short_of_half = spacing_voxels.unsigned_abs().saturating_sub(1) / 2;
    if spacing_voxels == 0 { clear } else { clear.min(i32::try_from(short_of_half).expect("half an i32 fits")) }
}

/// How many voxel columns either side of a seat's own its spawn may stand in, when its own has no
/// room: as far as gets the box clear of a pillar as wide as the box over its own column, its reach
/// either side and one more, so that a build of that width does not wall a seat in; and no farther
/// than half way to the next seat's column, short of the middle, so that no two seats stand in one
/// column. Seats put in one column (a spacing of 0) search together, and end in one column still.
pub(crate) fn search_columns(spacing_voxels: i32, habitus: &MorkHabitus) -> i32 {
    let clear = 2 * reach_columns(habitus) + 1;
    let short_of_half = spacing_voxels.unsigned_abs().saturating_sub(1) / 2;
    if spacing_voxels == 0 { clear } else { clear.min(i32::try_from(short_of_half).expect("half an i32 fits")) }
}

/// The voxel columns `spawn_state` may search: the boxes of `search_columns` either side of a
/// seat's column, of a box no wider than `MAX_BODY_VOXELS`, cover `3 * MAX_BODY_VOXELS` columns
/// along x and `MAX_BODY_VOXELS` along z.
const WINDOW: usize = 3 * MAX_BODY_VOXELS * MAX_BODY_VOXELS;

/// What `spawn_state_at` found of one voxel column: the terrain seed's top of it, and the highest
/// solid voxel below `below`, its last search.
#[derive(Clone, Copy)]
struct Searched {
    seed_top: i32,
    below: i32,
    found: i32,
    reached_seed_top: bool,
}

/// A slot's standing among the actors a client may be told of: nonzero while the actor is within its interest,
/// and the higher the better. Whether the actor is a player near the client's counts first, then whether it hunts the
/// client's player, then whether it stands in front of the player, then how near it is, and the lower slot wins a
/// tie, so the ranks of two actors differ.
type Rank = u64;

/// What an actor is to the client being told, which its rank goes by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Stance {
    /// Another client's actor.
    Player,
    /// It holds the client's player as its target.
    Hunter,
    Other,
}

/// The distances one client's ranking goes by, each in metres.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Reach {
    /// How far across the interest reaches, along each of x and z.
    pub(crate) horizontal: f32,
    /// How far up and down the interest reaches.
    pub(crate) vertical: f32,
    /// A player nearer than this ranks above every other actor; 0 ranks players as any other actor.
    pub(crate) near_player: f32,
    /// A hunter nearer than this is among those `Interest::soon` names; 0 names none.
    pub(crate) close_hunter: f32,
}

/// What the actors around one client are to it: each slot's rank, and the slots within its interest, best first.
/// The table is the sim's one scratch, shared by every client's turn over the sim's capacity and ranked afresh for
/// each, allocated with the sim, so ranking allocates nothing: a client's sender reads its ranking within its turn
/// and keeps nothing of the scratch but the charges of its own told set. The order the sender admits by is this rank,
/// best first: a near player, hunting the player, in front of its eye, nearness, then the lower slot.
pub(crate) struct Interest {
    /// Each slot's rank, 0 for one outside the interest and for the client's own.
    ranks: Box<[Rank]>,
    /// The slots within the interest besides the client's own, by descending rank.
    order: Box<[u16]>,
    len: usize,
    /// How many of `order`'s first are the near players and the close hunters.
    soon: usize,
    /// Whether the client's own actor was in the table at the last ranking.
    own_present: bool,
}

/// Which of the ways an actor matters to a player more than its nearness it has: being a player near it counts
/// above hunting it, and hunting it above standing in front of it, so a hunter behind is told before a bystander
/// ahead.
const NEAR_PLAYER_TIER: u32 = 3;
const HUNTING_TIER: u32 = 2;
const FRONT_TIER: u32 = 1;
const NEARNESS_BITS: u32 = 30;

/// How near a squared distance is, as the rank holds it: the larger the nearer. A squared distance is never negative,
/// so its bits grow with it. The shortened bits are what "nearer than" a limit is judged by too, strictly, so that a
/// limit's actors are a prefix of the order and nothing is nearer than 0.
const fn nearness(squared_m: f32) -> u32 {
    (u32::MAX - squared_m.to_bits()) >> (u32::BITS - NEARNESS_BITS)
}

impl Interest {
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            ranks: vec![0; capacity].into_boxed_slice(),
            order: vec![0; capacity].into_boxed_slice(),
            len: 0,
            soon: 0,
            own_present: false,
        }
    }

    pub(crate) const fn bytes(capacity: usize) -> usize {
        capacity * (size_of::<Rank>() + size_of::<u16>())
    }

    /// How many actors were within the interest at the last `rank`, the client's own included.
    pub(crate) const fn in_interest(&self) -> usize {
        self.len + self.own_present as usize
    }

    /// Whether the client's own actor was in the table at the last `rank`.
    pub(crate) const fn own_present(&self) -> bool {
        self.own_present
    }

    /// The slot's rank at the last `rank`: 0 for an actor outside the interest, and for the client's own.
    pub(crate) fn of(&self, slot: u16) -> Rank {
        self.ranks[usize::from(slot)]
    }

    /// The slots within the interest besides the client's own, best first.
    pub(crate) fn order(&self) -> &[u16] {
        &self.order[..self.len]
    }

    /// The near players and the close hunters, best first: the first of `order`, as their tiers are the highest and
    /// each is ordered by distance. Their word is repeated between their turns.
    pub(crate) fn soon(&self) -> &[u16] {
        &self.order[..self.soon]
    }

    /// Whether the slot's actor was ranked as one that hunts the client's player.
    pub(crate) fn hunts(&self, slot: u16) -> bool {
        // As `rank` packs it: the tier above the nearness, both above the slot.
        (self.of(slot).saturating_sub(1) >> (u16::BITS + NEARNESS_BITS)) == Rank::from(HUNTING_TIER)
    }

    /// Ranks the actors for `own` by the distances of `reach`. `stance` says what an actor is to the client's player.
    pub(crate) fn rank(
        &mut self,
        table: &ActorTable,
        own: ActorHandle,
        reach: Reach,
        stance: impl Fn(ActorHandle) -> Stance,
    ) {
        for &slot in &self.order[..self.len] {
            self.ranks[usize::from(slot)] = 0;
        }
        (self.len, self.soon) = (0, 0);
        self.own_present = false;
        let Some((centre, yaw)) = table.get(own).map(|actor| (actor.state.position, actor.state.yaw)) else { return };
        self.own_present = true;
        let (sin, cos) = heading_sin_cos(yaw);
        let near_player = nearness(reach.near_player * reach.near_player);
        let close_hunter = nearness(reach.close_hunter * reach.close_hunter);
        let mut soon = 0;
        for (handle, actor) in table.iter() {
            let [dx, dy, dz] = centre.to(&actor.state.position);
            let within = dx.abs() <= reach.horizontal && dz.abs() <= reach.horizontal && dy.abs() <= reach.vertical;
            if handle == own || !within {
                continue;
            }
            let ahead = dx * sin + dz * cos > 0.0;
            let nearness = nearness(dx * dx + dy * dy + dz * dz);
            let tier = match stance(handle) {
                Stance::Player if nearness > near_player => NEAR_PLAYER_TIER,
                Stance::Hunter => HUNTING_TIER,
                _ if ahead => FRONT_TIER,
                _ => 0,
            };
            soon += usize::from(tier == NEAR_PLAYER_TIER || (tier == HUNTING_TIER && nearness > close_hunter));
            let standing = u64::from(tier << NEARNESS_BITS | nearness);
            self.ranks[usize::from(handle.id)] = (standing << u16::BITS | u64::from(u16::MAX - handle.id)) + 1;
            self.order[self.len] = handle.id;
            self.len += 1;
        }
        let ranks = &self.ranks;
        self.order[..self.len].sort_unstable_by_key(|&slot| std::cmp::Reverse(ranks[usize::from(slot)]));
        self.soon = soon;
    }
}

#[cfg(test)]
#[allow(clippy::cast_precision_loss)] // small counts and heights
mod tests {
    use mork_test_support::wall::Stopwatch;

    use mork_core::actors::position::MorkPosition;
    use mork_core::content::{MAX_BODY_METRES, ServerLocal, SharedContent};
    use mork_core::movement::{MorkMovementMode, MoveInput, SKIN, step, step_seconds};
    use mork_core::world::block::{AIR, Facing, MorkBlockId};
    use mork_core::world::coords::VOXEL_METRES;
    use mork_core::world::store::generated_chunk;
    use mork_core::world::voxel::RampMode;
    use mork_core::world::worldgen::surface_height;

    use super::*;
    use crate::block::{test_block, test_options, test_shared, test_worldgen};

    /// A player `x` m along from the origin.
    fn walker(x: f32) -> Actor {
        let position = MorkPosition { chunk: [0; 3], offset: [x, 0.0, 0.0] };
        Actor::new(test_options(|_| {}).habitus_table.player_kind(), ActorState { position, ..ActorState::default() })
    }

    /// How long the tests' tables hold a freed slot back.
    const HOLD: u8 = 3;

    /// A table of `capacity` slots at tick 0 that holds a freed slot for `HOLD` ticks.
    fn table_of(capacity: usize) -> ActorTable {
        ActorTable::new(capacity, HOLD)
    }

    /// Lets the hold of every slot freed so far run out.
    fn wait_out_the_hold(table: &mut ActorTable) {
        table.begin_tick(table.now + u64::from(HOLD) + 1);
    }

    #[test]
    fn a_table_fills_refuses_and_reuses_what_was_let_go() {
        let mut table = table_of(2);
        let (first, second) = (table.spawn(walker(0.0)).expect("room"), table.spawn(walker(0.0)).expect("room"));
        assert_eq!((first.id, second.id, table.spawn(walker(0.0))), (0, 1, Err(NoSlot::Full)));
        assert!(table.despawn(first));
        assert!(table.get(first).is_none());
        wait_out_the_hold(&mut table);
        let reused = table.spawn(walker(0.0)).expect("room");
        assert_eq!(reused.id, 0);
        assert_eq!(table.iter().map(|(handle, _)| handle).collect::<Vec<_>>(), [reused, second]);
    }

    /// A slot freed at tick `d` is given to no actor before `d + HOLD + 1`, the tick the hold is
    /// over, whichever of its neighbours are taken or free; a table with a slot free of its hold
    /// refuses nobody, and one whose free slots are all held refuses as held, not as full.
    #[test]
    fn a_freed_slot_is_held_back_for_more_than_the_hold_and_a_table_of_held_slots_says_so() {
        let mut table = table_of(3);
        table.begin_tick(10);
        let handles: Vec<_> = (0..3).map(|_| table.spawn(walker(0.0)).expect("room")).collect();
        assert_eq!(table.vacancy(), Err(NoSlot::Full), "no slot is free yet");

        assert!(table.despawn(handles[1]));
        let held_until = 10 + u64::from(HOLD);
        for tick in 10..=held_until {
            table.begin_tick(tick);
            assert_eq!(table.vacancy(), Err(NoSlot::Held), "freed at 10, still held at {tick}");
            assert_eq!(table.spawn(walker(0.0)), Err(NoSlot::Held));
        }
        table.begin_tick(held_until + 1);
        assert_eq!(table.vacancy(), Ok(1), "reusable from the tick after the hold");

        // A slot freed later holds its own time out, and an earlier free slot is taken first.
        assert!(table.despawn(handles[2]));
        let taken = table.spawn(walker(0.0)).expect("slot 1 is free of its hold");
        assert_eq!(taken.id, 1, "the slot free of its hold is taken, not the one just freed");
        assert_eq!(table.spawn(walker(0.0)), Err(NoSlot::Held), "slot 2 was freed at tick {}", held_until + 1);
        table.begin_tick(held_until + 1 + u64::from(HOLD) + 1);
        assert_eq!(table.spawn(walker(0.0)).map(|handle| handle.id), Ok(2));
    }

    /// A hold that ends at the last tick the clock holds releases there, and one that reaches past
    /// it is never released early by the clock stopping short.
    #[test]
    fn a_hold_ending_at_the_last_tick_releases_there_and_one_reaching_past_it_never_does() {
        let last = u64::MAX;
        let mut table = table_of(2);
        let (ends_at_last, runs_past) =
            (table.spawn(walker(0.0)).expect("room"), table.spawn(walker(0.0)).expect("room"));

        // Freed HOLD + 1 ticks before the last tick: held through the tick before it, free at it.
        table.begin_tick(last - u64::from(HOLD) - 1);
        assert!(table.despawn(ends_at_last));
        table.begin_tick(last - 1);
        assert_eq!(table.vacancy(), Err(NoSlot::Held));
        table.begin_tick(last);
        assert_eq!(table.vacancy(), Ok(0), "reusable from the tick after the hold, which is the last");

        // Freed one tick later, the hold reaches past the last tick: held through it.
        table.begin_tick(last - u64::from(HOLD));
        assert!(table.despawn(runs_past));
        table.begin_tick(last);
        assert_eq!(table.vacancy(), Ok(0), "slot 0 is still the free one");
        table.spawn(walker(0.0)).expect("slot 0 is free of its hold");
        assert_eq!(table.vacancy(), Err(NoSlot::Held), "slot 1's hold reaches past the last tick");
    }

    #[test]
    fn a_handle_kept_past_its_actor_reaches_neither_the_slot_nor_the_actor_that_took_it() {
        let mut table = table_of(1);
        let first = table.spawn(walker(0.0)).expect("room");
        assert!(table.despawn(first));
        assert!(!table.despawn(first), "a slot let go of holds no actor to remove");
        wait_out_the_hold(&mut table);
        let second = table.spawn(walker(5.0)).expect("room");
        assert_eq!(first.id, second.id);
        assert_ne!(first, second);
        assert!(table.get(first).is_none() && table.get_mut(first).is_none());
        assert!(!table.despawn(first), "a stale handle removes nobody");
        assert_eq!(table.get(second).map(|actor| actor.state.position.offset[0]), Some(5.0), "the new actor stays");
    }

    #[test]
    fn a_slot_given_to_another_actor_is_another_generation_and_the_wire_wraps_it_to_its_incarnation() {
        let mut table = table_of(1);
        let first = table.spawn(walker(0.0)).expect("room");
        let mut last = first;
        for _ in 0..u32::from(INCARNATIONS) {
            assert!(table.despawn(last));
            wait_out_the_hold(&mut table);
            last = table.spawn(walker(0.0)).expect("room");
            assert_ne!(last, first);
        }
        assert_eq!(last.incarnation(), first.incarnation(), "the wire's count wraps");
        assert_ne!(last.generation, first.generation, "the server's does not");
        assert!(table.get(first).is_none(), "an incarnation the wire cannot tell apart is still another actor here");
    }

    #[test]
    fn the_generation_starts_over_past_the_last_and_never_names_no_actor() {
        assert_eq!(next_generation(u32::MAX), 1);
        assert_eq!(next_generation(0), 1);
    }

    /// The ranks of `table` for `own`, with nobody hunting it.
    fn ranked(table: &ActorTable, own: ActorHandle, horizontal_m: f32) -> Interest {
        let mut interest = Interest::new(table.capacity());
        interest.rank(table, own, reach(horizontal_m), |_| Stance::Other);
        interest
    }

    /// An interest of `horizontal_m` across and 5 m up and down, with players ranked as any other actor.
    fn reach(horizontal_m: f32) -> Reach {
        Reach { horizontal: horizontal_m, vertical: 5.0, near_player: 0.0, close_hunter: 0.0 }
    }

    /// A player `x` m along from the origin, `z` m to its side, which looks along x.
    fn looking_along_x(x: f32, z: f32) -> Actor {
        let mut actor = walker(x);
        actor.state.position.offset[2] = z;
        actor.state.yaw = 16384;
        actor
    }

    #[test]
    fn a_client_ranks_the_actors_within_its_interest_besides_its_own_nearest_first() {
        let mut table = table_of(4);
        let own = table.spawn(walker(1.0)).expect("room");
        let near = table.spawn(walker(3.0)).expect("room");
        let far = table.spawn(walker(7.9)).expect("room");
        let interest = ranked(&table, own, 5.0);
        assert_eq!(interest.order(), [near.id], "the one beyond reach is out, and the client's own is not ranked");
        assert_eq!((interest.of(own.id), interest.of(far.id)), (0, 0));
        assert!(interest.of(near.id) > 0 && interest.own_present());
        let interest = ranked(&table, own, 0.0);
        assert_eq!((interest.order().len(), interest.in_interest()), (0, 1), "interest of nothing is still itself");
        assert_eq!(ranked(&table, far, 2.0).order(), [] as [u16; 0]);
        let nobody = ActorHandle { id: 3, generation: 1 };
        let interest = ranked(&table, nobody, 5.0);
        assert_eq!((interest.order().len(), interest.in_interest()), (0, 0), "a client with no actor hears of none");
    }

    #[test]
    fn the_nearer_ranks_higher_and_the_lower_slot_wins_a_tie() {
        let mut table = table_of(5);
        let own = table.spawn(looking_along_x(0.0, 0.0)).expect("room");
        let far = table.spawn(looking_along_x(4.0, 0.0)).expect("room");
        let near = table.spawn(looking_along_x(2.0, 0.0)).expect("room");
        let tied = table.spawn(looking_along_x(2.0, 0.0)).expect("room");
        let interest = ranked(&table, own, 9.0);
        assert_eq!(interest.order(), [near.id, tied.id, far.id]);
        assert!(interest.of(near.id) > interest.of(tied.id) && interest.of(tied.id) > interest.of(far.id));
    }

    #[test]
    fn in_front_of_the_eye_outranks_the_nearer_behind_and_hunting_the_player_outranks_both() {
        let mut table = table_of(5);
        let own = table.spawn(looking_along_x(0.0, 0.0)).expect("room");
        let behind = table.spawn(looking_along_x(-1.0, 0.0)).expect("room");
        let ahead = table.spawn(looking_along_x(6.0, 0.0)).expect("room");
        let hunter = table.spawn(looking_along_x(-8.0, 0.0)).expect("room");
        let mut interest = Interest::new(table.capacity());
        interest.rank(&table, own, reach(20.0), |handle| if handle == hunter { Stance::Hunter } else { Stance::Other });
        assert_eq!(interest.order(), [hunter.id, ahead.id, behind.id]);
    }

    /// The order of `table` for `own`, the actors of `players` players and those of `hunters` hunting.
    fn order_of(
        table: &ActorTable,
        own: ActorHandle,
        near_player_m: f32,
        players: &[ActorHandle],
        hunters: &[ActorHandle],
    ) -> Vec<u16> {
        let mut interest = Interest::new(table.capacity());
        interest.rank(table, own, Reach { near_player: near_player_m, ..reach(128.0) }, |handle| {
            if players.contains(&handle) {
                Stance::Player
            } else if hunters.contains(&handle) {
                Stance::Hunter
            } else {
                Stance::Other
            }
        });
        interest.order().to_vec()
    }

    /// The actors `soon` names for `own` with near players within 32 m and close hunters within 6 m.
    fn soon_of(table: &ActorTable, own: ActorHandle, reach: Reach, stances: &[Stance]) -> (Vec<u16>, Vec<u16>) {
        let mut interest = Interest::new(table.capacity());
        interest.rank(table, own, reach, |handle| stances[usize::from(handle.id)]);
        for &id in interest.order() {
            assert_eq!(interest.hunts(id), stances[usize::from(id)] == Stance::Hunter, "slot {id}");
        }
        (interest.soon().to_vec(), interest.order().to_vec())
    }

    #[test]
    fn soon_is_the_near_players_and_the_close_hunters_and_nothing_else() {
        let reach = Reach { near_player: 32.0, close_hunter: 6.0, ..reach(128.0) };
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        let mut next = move |below: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % below
        };
        let (mut named, mut past) = (0, 0);
        for _ in 0..200 {
            let mut table = table_of(40);
            let own = table.spawn(looking_along_x(0.0, 0.0)).expect("room");
            let mut stances = vec![Stance::Other; 40];
            let mut others = Vec::new();
            for _ in 0..30 {
                // Half metres, so that some stand exactly at a limit, on both sides of each, and some out of the
                // interest's height.
                let stance = [Stance::Player, Stance::Hunter, Stance::Other][usize::try_from(next(3)).expect("small")];
                let span = if stance == Stance::Player { 80 } else { 20 };
                #[allow(clippy::cast_precision_loss)]
                let at = |steps: u64| steps as f32 * 0.5;
                let mut actor = looking_along_x(at(next(span)), at(next(4)));
                actor.state.position.offset[1] = at(next(14));
                let handle = table.spawn(actor).expect("room");
                stances[usize::from(handle.id)] = stance;
                let [x, z] = [actor.state.position.offset[0], actor.state.position.offset[2]];
                let y = actor.state.position.offset[1];
                others.push((handle.id, stance, x * x + y * y + z * z, y <= 5.0));
            }
            let (soon, order) = soon_of(&table, own, reach, &stances);
            let mut expected: Vec<u16> = others
                .iter()
                .filter(|&&(_, stance, squared, within)| {
                    within
                        && (stance == Stance::Player && squared < 32.0 * 32.0
                            || stance == Stance::Hunter && squared < 6.0 * 6.0)
                })
                .map(|&(id, ..)| id)
                .collect();
            assert_eq!(soon, order[..soon.len()], "the first of the order");
            named += soon.len();
            past += order.len() - soon.len();
            let mut got = soon;
            got.sort_unstable();
            expected.sort_unstable();
            assert_eq!(got, expected);
        }
        assert!(named > 100 && past > 100, "both sides of the limits: {named} named, {past} not");
    }

    #[test]
    fn another_player_s_hunter_a_bystander_and_a_far_hunter_are_not_soon_and_no_distance_names_nobody() {
        let mut table = table_of(8);
        let own = table.spawn(looking_along_x(0.0, 0.0)).expect("room");
        let close = table.spawn(looking_along_x(2.0, 0.0)).expect("room");
        // Another's hunter is to this client what a bystander is.
        let others_hunter = table.spawn(looking_along_x(1.0, 0.0)).expect("room");
        let far = table.spawn(looking_along_x(6.0, 0.0)).expect("room");
        let player = table.spawn(looking_along_x(10.0, 0.0)).expect("room");
        let mut stances = vec![Stance::Other; 8];
        stances[usize::from(close.id)] = Stance::Hunter;
        stances[usize::from(far.id)] = Stance::Hunter;
        stances[usize::from(player.id)] = Stance::Player;
        let ranked = |near_player, close_hunter| {
            soon_of(&table, own, Reach { near_player, close_hunter, ..reach(128.0) }, &stances)
        };
        let (soon, order) = ranked(32.0, 6.0);
        assert_eq!(soon, [player.id, close.id]);
        assert!(order.contains(&others_hunter.id));
        assert_eq!(ranked(0.0, 6.0).0, [close.id], "no near player");
        assert_eq!(ranked(32.0, 0.0).0, [player.id], "no close hunter");
        let (soon, as_today) = ranked(0.0, 0.0);
        assert_eq!(soon, Vec::<u16>::new());
        assert_eq!(as_today, [close.id, far.id, others_hunter.id, player.id], "the order is as it was");
    }

    #[test]
    fn a_client_whose_actor_is_gone_is_left_nothing_of_the_one_ranked_before_it() {
        let mut table = table_of(3);
        let own = table.spawn(looking_along_x(0.0, 0.0)).expect("room");
        let gone = table.spawn(looking_along_x(1.0, 0.0)).expect("room");
        table.spawn(looking_along_x(2.0, 0.0)).expect("room");
        assert!(table.despawn(gone));
        let mut interest = Interest::new(3);
        let reach = Reach { near_player: 32.0, close_hunter: 6.0, ..reach(128.0) };
        interest.rank(&table, own, reach, |_| Stance::Player);
        assert_eq!(interest.soon().len(), 1);
        interest.rank(&table, gone, reach, |_| Stance::Player);
        assert_eq!((interest.soon(), interest.order()), ([].as_slice(), [].as_slice()));
    }

    #[test]
    fn a_near_player_ranks_above_a_nearer_hunter_and_one_beyond_the_distance_as_any_actor() {
        let mut table = table_of(4);
        let own = table.spawn(looking_along_x(0.0, 0.0)).expect("room");
        let hunter = table.spawn(looking_along_x(1.0, 0.0)).expect("room");
        let near = table.spawn(looking_along_x(31.5, 0.0)).expect("room");
        let far = table.spawn(looking_along_x(32.0, 0.0)).expect("room");
        let players = [near, far];
        assert_eq!(order_of(&table, own, 32.0, &players, &[hunter]), [near.id, hunter.id, far.id]);
        // As today: a player hunts nobody, so every hunter is above it.
        assert_eq!(order_of(&table, own, 0.0, &players, &[hunter]), [hunter.id, near.id, far.id]);
    }

    #[test]
    fn with_more_near_players_than_places_the_nearest_have_them() {
        let mut table = table_of(8);
        let own = table.spawn(looking_along_x(0.0, 0.0)).expect("room");
        let hunter = table.spawn(looking_along_x(1.0, 0.0)).expect("room");
        // Spawned farthest first, so that the slots run against the distances.
        let players: Vec<_> =
            [20.0, 15.0, 10.0, 5.0].map(|x| table.spawn(looking_along_x(x, 0.0)).expect("room")).to_vec();
        let nearest_first: Vec<u16> = players.iter().rev().map(|player| player.id).collect();
        let order = order_of(&table, own, 32.0, &players, &[hunter]);
        assert_eq!(order[..4], nearest_first[..]);
        assert_eq!(order[4], hunter.id);
    }

    #[test]
    fn the_ranks_are_made_afresh_each_time_and_slots_a_client_left_behind_are_unranked() {
        let mut table = table_of(3);
        let own = table.spawn(walker(0.0)).expect("room");
        let near = table.spawn(walker(1.0)).expect("room");
        let mut interest = Interest::new(table.capacity());
        interest.rank(&table, own, reach(5.0), |_| Stance::Other);
        assert!(interest.of(near.id) > 0);
        assert!(table.despawn(near));
        interest.rank(&table, own, reach(5.0), |_| Stance::Other);
        assert_eq!((interest.of(near.id), interest.order().len()), (0, 0));
    }

    /// What `actor` is told as at `tick`, as the actor `handle`.
    fn told(actor: &Actor, tick: u64) -> ActorWire {
        actor.wire(ActorHandle { id: 0, generation: 1 }, tick)
    }

    #[test]
    fn an_actor_is_told_its_last_deed_aged_to_the_tick_and_no_older_than_the_wire_says() {
        let mut actor = walker(0.0);
        assert_eq!(told(&actor, 9).last_deed, None, "nothing done yet");
        actor.last_deed = Some(Done { deed: Deed::Bash, tick: 100 });
        for (tick, age) in [(100, 0), (101, 1), (355, 255), (65_634, 65_534), (65_635, 65_535), (u64::MAX, 65_535)] {
            let last = told(&actor, tick).last_deed;
            assert_eq!(last, Some(LastDeed { deed: Deed::Bash, age }), "at tick {tick}");
        }
    }

    #[test]
    fn an_actor_is_told_chasing_as_it_is() {
        let mut actor = walker(0.0);
        assert!(!told(&actor, 1).chasing, "not chasing until its brain says");
        actor.chasing = true;
        assert!(told(&actor, 2).chasing);
    }

    #[test]
    fn an_actor_is_told_wielding_its_item_and_spawns_empty_handed() {
        let mut actor = walker(0.0);
        assert_eq!(told(&actor, 1).wielded, 0, "an empty hand until a kit is given");
        actor.wielded = 7;
        assert_eq!(told(&actor, 2).wielded, 7);
    }

    #[test]
    fn the_widest_box_content_allows_covers_the_columns_the_spawn_search_keeps() {
        let widest = MorkHabitus { radius: MAX_BODY_METRES / 2.0, ..*test_options(|_| {}).habitus_table.player() };
        let (reach, search) = (reach_columns(&widest), search_columns(0, &widest));
        assert_eq!(usize::try_from(2 * reach + 1), Ok(MAX_BODY_VOXELS));
        assert_eq!(usize::try_from((2 * (search + reach) + 1) * (2 * reach + 1)), Ok(WINDOW), "the widest search's");
    }

    /// The voxel columns the box of a player standing in the middle of (`x`, `z`) covers.
    fn covered(habitus: &MorkHabitus, x: i32, z: i32) -> impl Iterator<Item = (i32, i32)> + Clone {
        let reach = reach_columns(habitus);
        (-reach..=reach).flat_map(move |dz| (-reach..=reach).map(move |dx| (x + dx, z + dz)))
    }

    /// Whether `state` stands on what its box covers, with nothing solid in its box or above it.
    fn stands_clear(habitus: &MorkHabitus, state: &ActorState, world: &ChunkStore, table: &MorkBlockTable) -> bool {
        let solid = |(x, z): (i32, i32), y| table.solid(world.voxel(VoxelPos::new(x, y, z)).block());
        let [x, feet, z] = state.position.voxel();
        let columns = covered(habitus, x, z);
        columns.clone().any(|column| solid(column, feet - 1))
            && columns.flat_map(|column| (feet..MAX_Y).map(move |y| (column, y))).all(|(column, y)| !solid(column, y))
    }

    #[test]
    fn each_seat_spawns_standing_in_a_column_of_its_own_along_x() {
        let players = ServerPlayersContent {
            input_lead_ticks: 4,
            stale_after_ticks: 4,
            spawn_x: 10,
            spawn_z: 5,
            spawn_spacing_voxels: 40,
            keep_character_after_s: 0,
        };
        let (options, table) = (test_options(|_| {}), test_shared().table());
        let habitus = options.habitus_table.player();
        let world = ChunkStore::new(7, *test_worldgen(), table.kinds, 1);
        for (seat, x) in [(0, 10), (1, 50), (2, 90)] {
            let state = spawn_state(&players, habitus, seat, &world, &table).expect("room on the ground");
            let [vx, _, vz] = state.position.voxel();
            assert_eq!((vx, vz), (x, 5), "seat {seat}'s column");
            assert!(state.grounded && state.position.is_valid());
            assert!(stands_clear(habitus, &state, &world, &table), "seat {seat} stands on what its box covers, clear");
        }
    }

    /// The test set's world with `voxels` of its spawn row set to stone, as a griefer builds them.
    fn built(voxels: impl Iterator<Item = VoxelPos>) -> (crate::ServerOptions, ChunkStore) {
        edited(voxels.map(|at| (at, test_block("stone"))))
    }

    /// The test set's world with each of `edits` made to it.
    fn edited(edits: impl Iterator<Item = (VoxelPos, MorkBlockId)>) -> (crate::ServerOptions, ChunkStore) {
        let options = test_options(|_| {});
        let (seed, table) = (options.content.world.terrain_seed, test_shared().table());
        let mut world = ChunkStore::new(seed, *test_worldgen(), table.kinds, 512);
        for (at, block) in edits {
            world
                .edit(at, block, RampMode::Default, |blocks| {
                    *blocks = *generated_chunk(test_worldgen(), seed, at.chunk());
                })
                .expect("room for the edit");
        }
        (options, world)
    }

    /// Pillars from the ground to the world's last voxel in `columns`, as a griefer builds them.
    fn pillars(columns: impl Iterator<Item = (i32, i32)>) -> (crate::ServerOptions, ChunkStore) {
        let table = test_shared().table();
        let unbuilt =
            ChunkStore::new(test_options(|_| {}).content.world.terrain_seed, *test_worldgen(), table.kinds, 1);
        let columns: Vec<_> = columns.collect();
        built(columns.into_iter().flat_map(move |(x, z)| {
            let ground = unbuilt.topmost_below(VoxelPos::new(x, MAX_Y, z), |block| table.solid(block));
            (ground + 1..MAX_Y).map(move |y| VoxelPos::new(x, y, z))
        }))
    }

    /// A pillar to the world's top over a column the spawn's box covers leaves the box no room
    /// anywhere over the ground of the seat's column: the player stands in the nearest column along
    /// x with room, up x before down it, on its highest ground, clear of rock. A pillar over every
    /// column the box spans puts it a box's width and one up x; one in the column up x of the
    /// seat's, one down x.
    #[test]
    fn a_pillar_to_the_top_of_the_world_by_a_spawn_puts_the_player_in_the_nearest_column_with_room() {
        let options = test_options(|_| {});
        let (players, habitus, table) =
            (&options.content.players, options.habitus_table.player(), test_shared().table());
        let (x, z) = (players.spawn_x, players.spawn_z);
        let clear = 2 * reach_columns(habitus) + 1;
        assert!(
            search_columns(players.spawn_spacing_voxels, habitus) >= clear,
            "the test set's seats search past a box"
        );
        let unbuilt = ChunkStore::new(options.content.world.terrain_seed, *test_worldgen(), table.kinds, 1);
        let open = |x| {
            let row = ServerPlayersContent { spawn_x: x, spawn_spacing_voxels: 0, ..*players };
            spawn_state(&row, habitus, 0, &unbuilt, &table).expect("room on the open ground")
        };
        let cases: [(Vec<_>, i32); 2] = [(covered(habitus, x, z).collect(), x + clear), (vec![(x + 1, z)], x - 1)];
        for (columns, moved) in cases {
            let (_, world) = pillars(columns.iter().copied());
            let started = Stopwatch::start();
            let state = spawn_state(players, habitus, 0, &world, &table).expect("room in the search");
            let took = started.wall();
            println!("pillars over {columns:?} to the top of the world: found column {moved} in {took:?}");
            assert_eq!(state.position, open(moved).position, "on the ground of column {moved}, as if unbuilt");
            assert!(state.grounded && state.position.is_valid());
            assert!(stands_clear(habitus, &state, &world, &table), "clear of the pillars and the rock");
        }
    }

    /// Pillars to the world's top along the seat's row, over every column its search covers, leave
    /// no column room: the seat has no spawn, rather than one in rock.
    #[test]
    fn pillars_over_every_column_a_spawn_searches_leave_it_none() {
        let options = test_options(|_| {});
        let (players, habitus, table) =
            (&options.content.players, options.habitus_table.player(), test_shared().table());
        let (x, z) = (players.spawn_x, players.spawn_z);
        let span = search_columns(players.spawn_spacing_voxels, habitus) + reach_columns(habitus);
        let (_, world) = pillars((x - span..=x + span).map(|x| (x, z)));
        let started = Stopwatch::start();
        let none = spawn_state(players, habitus, 0, &world, &table);
        println!("pillars over columns {} to {} along z {z}: searched in {}", x - span, x + span, started.wall());
        assert_eq!(none, None);
        let next = spawn_state(players, habitus, 1, &world, &table).expect("the next seat's column is open");
        assert_eq!(next.position.voxel()[0], x + players.spawn_spacing_voxels, "in its own column");
    }

    /// The columns seats may search lie between theirs, short of half way, so that no two seats
    /// stand in one column; seats put in one column search as far as clears a box.
    #[test]
    fn no_two_seats_search_one_column() {
        let habitus = *test_options(|_| {}).habitus_table.player();
        let clear = 2 * reach_columns(&habitus) + 1;
        assert_eq!(search_columns(0, &habitus), clear);
        for spacing in (-40..=40).filter(|&spacing| spacing != 0) {
            let search = search_columns(spacing, &habitus);
            assert!((0..=clear).contains(&search), "spacing {spacing}: {search}");
            assert!(2 * search < spacing.abs(), "spacing {spacing}: seats {search} either side of theirs meet");
        }
    }

    /// A roof over the spawn at the world's top leaves no room on it: the player stands on the
    /// ground under it, as it would with no roof.
    #[test]
    fn a_roof_at_the_top_of_the_world_over_a_spawn_puts_the_player_under_it() {
        let options = test_options(|_| {});
        let (players, habitus, table) =
            (&options.content.players, options.habitus_table.player(), test_shared().table());
        let unbuilt = ChunkStore::new(options.content.world.terrain_seed, *test_worldgen(), table.kinds, 1);
        let open = spawn_state(players, habitus, 0, &unbuilt, &table).expect("room on the ground");
        let roof = covered(habitus, players.spawn_x, players.spawn_z).map(|(x, z)| VoxelPos::new(x, MAX_Y - 2, z));
        let (_, world) = built(roof);
        let state = spawn_state(players, habitus, 0, &world, &table).expect("room under the roof");
        assert_eq!(state.position, open.position, "on the ground under the roof");
        assert!(state.grounded);
    }

    /// A character that left holding a ladder, or waiting to grab one, comes back walking and holding nothing.
    #[test]
    fn a_character_rejoins_holding_no_ladder_and_waiting_for_none() {
        let options = test_options(|_| {});
        let (players, habitus, table) =
            (&options.content.players, options.habitus_table.player(), test_shared().table());
        let unbuilt = ChunkStore::new(options.content.world.terrain_seed, *test_worldgen(), table.kinds, 1);
        let ground = spawn_state(players, habitus, 0, &unbuilt, &table).expect("room on the ground");
        for left in [
            ActorState { grab_pending: true, ..ground },
            ActorState { mode: MorkMovementMode::Climb, ladder: Facing::of_shape(2), grounded: false, ..ground },
        ] {
            let back = rejoin_state(left, habitus, &unbuilt, &table);
            assert_eq!((back.mode, back.grab_pending, back.ladder), (MorkMovementMode::Walk, false, None));
        }
    }

    /// A character left standing on the ground comes back as it left; one left with its box in a
    /// block built over the spot, as a flight through blocks leaves it, comes back standing on the
    /// block's top, facing as it did, at rest and walking; and one whose column is rock from the
    /// world's bottom to its top, with no place to stand, comes back as it left.
    #[test]
    fn a_character_left_inside_blocks_rejoins_standing_on_its_column() {
        let options = test_options(|_| {});
        let (players, habitus, table) =
            (&options.content.players, options.habitus_table.player(), test_shared().table());
        let unbuilt = ChunkStore::new(options.content.world.terrain_seed, *test_worldgen(), table.kinds, 1);
        let ground = spawn_state(players, habitus, 0, &unbuilt, &table).expect("room on the ground");
        let left = ActorState { yaw: 1234, mode: MorkMovementMode::FlyThrough, ..ground };
        assert_eq!(rejoin_state(left, habitus, &unbuilt, &table), left, "outside blocks, as it left");
        // Saved as a character is, with no grounding, it comes back standing where there is ground to stand
        // on, so that its first step lands nothing, and falling where the ground was dug away while it was gone.
        let saved = ActorState { grounded: false, ..left };
        assert!(rejoin_state(saved, habitus, &unbuilt, &table).grounded, "standing on the ground it left");
        let [x, feet, z] = ground.position.voxel();
        let (_, dug) = edited(covered(habitus, x, z).map(|(x, z)| (VoxelPos::new(x, feet - 1, z), AIR)));
        let fallen = rejoin_state(saved, habitus, &dug, &table);
        assert_eq!(
            (fallen.grounded, fallen.position),
            (false, saved.position),
            "over ground dug away, held where it is"
        );

        // A slab twice the player's height, from the ground up, over the columns its box covers.
        let [x, feet, z] = ground.position.voxel();
        #[allow(clippy::cast_possible_truncation)] // a body is a few voxels tall
        let tall = (habitus.height / VOXEL_METRES).ceil() as i32;
        let top = feet + 2 * tall;
        let slab = covered(habitus, x, z).flat_map(|(x, z)| (feet..=top).map(move |y| VoxelPos::new(x, y, z)));
        let (_, world) = built(slab);
        let inside = ActorState { position: ground.position.moved([0.0, 1.0, 0.0]).expect("a place"), ..left };
        assert!(overlaps_solid(habitus, &inside.position, &WorldSolids { world: &world, table: &table }));
        let stood = rejoin_state(inside, habitus, &world, &table);
        assert_eq!(stood.position.voxel(), [x, top + 1, z], "on the slab's top, in its column");
        assert!(stands_clear(habitus, &stood, &world, &table), "on what its box covers, clear");
        assert_eq!((stood.yaw, stood.mode, stood.grounded), (1234, MorkMovementMode::Walk, true));
        assert_eq!(stood.velocity, [0.0; 3], "at rest");

        // A character left standing on a ladder's top comes back grounded, so that its first step lands nothing.
        let ladder = test_shared().blocks().facing_id("mork.test:ladder", 0).expect("the test set has a ladder");
        let (_, laid) = edited(covered(habitus, x, z).map(|(x, z)| (VoxelPos::new(x, feet + 2, z), ladder)));
        let mut aloft = ActorState { mode: MorkMovementMode::Walk, ..saved };
        aloft.position = MorkPosition::of_voxel_centre([x, feet + 3, z])
            .moved([0.0, SKIN - VOXEL_METRES / 2.0, 0.0])
            .expect("a place");
        let stood = rejoin_state(aloft, habitus, &laid, &table);
        assert!(stood.grounded, "on the top of a run of ladder");
        let world_solids = WorldSolids { world: &laid, table: &table };
        let next = step(habitus, step_seconds(30), &stood, MoveInput::default(), &world_solids);
        assert!(next.grounded, "and its first step is no landing");

        let (_, pillared) =
            built(covered(habitus, x, z).flat_map(|(x, z)| (MIN_Y..MAX_Y).map(move |y| VoxelPos::new(x, y, z))));
        let trapped = ActorState { position: ground.position.moved([0.0, 1.0, 0.0]).expect("a place"), ..left };
        assert_eq!(rejoin_state(trapped, habitus, &pillared, &table), trapped, "held where there is no room");
    }

    /// A roof at the world's top over ground dug out below the terrain seed's: a character left in
    /// the roof stands on the dug-out floor, which a new spawn, counting ground only down to the
    /// seed's, does not find.
    #[test]
    fn a_character_left_in_a_roof_over_excavated_ground_stands_on_the_floor_dug_out() {
        let options = test_options(|_| {});
        let (players, habitus, table) =
            (&options.content.players, options.habitus_table.player(), test_shared().table());
        let unbuilt = ChunkStore::new(options.content.world.terrain_seed, *test_worldgen(), table.kinds, 1);
        let ground = spawn_state(players, habitus, 0, &unbuilt, &table).expect("room on the ground");
        let [x, feet, z] = ground.position.voxel();
        #[allow(clippy::cast_possible_truncation)] // a body is a few voxels tall
        let tall = (habitus.height / VOXEL_METRES).ceil() as i32;
        let dug = covered(habitus, x, z)
            .flat_map(|(x, z)| (feet - 1 - 2 * tall..feet).map(move |y| (VoxelPos::new(x, y, z), AIR)));
        let roof = covered(habitus, x, z).map(|(x, z)| (VoxelPos::new(x, MAX_Y - 2, z), test_block("stone")));
        let (_, world) = edited(dug.chain(roof));
        let left = ActorState {
            position: MorkPosition::of_voxel_centre([x, MAX_Y - 2, z]),
            mode: MorkMovementMode::FlyThrough,
            ..ActorState::default()
        };
        assert!(overlaps_solid(habitus, &left.position, &WorldSolids { world: &world, table: &table }));
        assert_eq!(
            spawn_state_at(x, z, 0, Ground::Seed, habitus, &world, &table).0,
            None,
            "a new spawn counts no ground below the seed's"
        );
        let stood = rejoin_state(left, habitus, &world, &table);
        assert_eq!(stood.position.voxel(), [x, feet - 2 * tall - 1, z], "on the floor dug out, in its column");
        let solid = |(x, z): (i32, i32), y| table.solid(world.voxel(VoxelPos::new(x, y, z)).block());
        let clear =
            covered(habitus, x, z).all(|column| (feet - 2 * tall..feet - 2 * tall + tall).all(|y| !solid(column, y)));
        assert!(clear, "nothing in the box");
        assert_eq!((stood.mode, stood.grounded), (MorkMovementMode::Walk, true));
    }

    /// Where the test set's seats spawn along its row: on the ground of the column, not on a rock
    /// floating over it, so that the scenarios walk on ground. The seats at the set's spacing, and
    /// those of the scenarios that crowd their players closer, two and four voxels apart.
    #[test]
    fn the_test_set_s_spawn_row_stands_on_the_ground() {
        let options = test_options(|_| {});
        let players = &options.content.players;
        let table = test_shared().table();
        let seed = options.content.world.terrain_seed;
        let world = ChunkStore::new(seed, *test_worldgen(), table.kinds, 1);
        let seats = i32::try_from(options.content.capacity.players).expect("a few seats");
        let columns = [players.spawn_spacing_voxels, 2, 4]
            .into_iter()
            .flat_map(|spacing| (0..seats).map(move |seat| players.spawn_x + seat * spacing));
        for x in columns {
            let row = ServerPlayersContent { spawn_x: x, spawn_spacing_voxels: 0, ..*players };
            let state = spawn_state(&row, options.habitus_table.player(), 0, &world, &table).expect("room");
            let [_, feet, _] = state.position.voxel();
            // A rock floats over the ground with air under it; the ground has rock under it for as
            // deep as a few metres down.
            let solid = |(x, z): (i32, i32), y| table.solid(world.voxel(VoxelPos::new(x, y, z)).block());
            let on_ground = covered(options.habitus_table.player(), x, players.spawn_z)
                .filter(|&column| solid(column, feet - 1))
                .all(|column| (feet - 12..feet).all(|y| solid(column, y)));
            assert!(on_ground, "column {x} stands on a floating rock at {feet}");
        }
    }

    #[test]
    fn search_fixture_tries_every_place_reads_to_seed_top_and_stands_at_last_place_when_opened() {
        let options = test_options(|_| {});
        let kind = test_shared().actors().kind_number("mork.test:hunter").expect("hunter");
        let habitus = options.habitus_table.of(kind).expect("habitus");
        let table = test_shared().table();
        let seed = options.content.world.terrain_seed;
        let (x, z) = (options.content.players.spawn_x + 40, options.content.players.spawn_z);
        let reach = reach_columns(habitus);
        let search = search_columns(0, habitus);
        #[allow(clippy::cast_possible_truncation)]
        let tall = (habitus.height / mork_core::world::coords::VOXEL_METRES).ceil().max(1.0) as i32;
        let stone = test_block("stone");
        let air = mork_core::world::block::AIR;

        // Every voxel column of the search window carries solid layers from MAX_Y - 1 down to its
        // seed top, spaced by `tall` so no gap leaves `tall` voxels of headroom.
        let mut world = ChunkStore::new(seed, *test_worldgen(), table.kinds, 4096);
        for cz in (z - reach)..=(z + reach) {
            for cx in (x - search - reach)..=(x + search + reach) {
                let st = world.seed_top(cx, cz, |b| table.solid(b));
                let mut y = MAX_Y - 1;
                while y > st {
                    let at = VoxelPos::new(cx, y, cz);
                    world
                        .edit(at, stone, RampMode::Default, |blocks| {
                            *blocks = *generated_chunk(test_worldgen(), seed, at.chunk());
                        })
                        .expect("fixture edit fits in store");
                    y -= tall;
                }
            }
        }

        let (found, tally) = spawn_mob_state(x, z, 0.0, habitus, &world, &table);
        let expected_places = u32::try_from(2 * search + 1).expect("positive");
        let expected_columns = u32::try_from((2 * (search + reach) + 1) * (2 * reach + 1)).expect("positive");
        assert_eq!(found, None, "fixture leaves no headroom anywhere in the window");
        assert_eq!(tally.places_tried, expected_places, "every place of the window tried");
        assert_eq!(tally.columns_to_seed_top, expected_columns, "every column read down to its seed top");
        assert!(tally.steps >= expected_columns * 100, "descended layer by layer: {tally:?}");
        assert!(tally.voxels_read > tally.steps);

        // Open headroom at the window's last place (`x - search, z`) just above its ground only.
        let last_x = x - search;
        let last_ground = covered(habitus, last_x, z)
            .map(|(cx, cz)| world.seed_top(cx, cz, |b| table.solid(b)))
            .max()
            .expect("covered");
        for (cx, cz) in covered(habitus, last_x, z) {
            for dy in 1..=tall {
                let at = VoxelPos::new(cx, last_ground + dy, cz);
                if table.solid(world.voxel(at).block()) {
                    world
                        .edit(at, air, RampMode::Default, |blocks| {
                            *blocks = *generated_chunk(test_worldgen(), seed, at.chunk());
                        })
                        .expect("clear headroom");
                }
            }
        }
        let (opened, opened_tally) = spawn_mob_state(x, z, 0.0, habitus, &world, &table);
        let stood = opened.expect("room opened at the window's last place");
        let [sx, sy, sz] = stood.position.voxel();
        assert_eq!((sx, sy, sz), (last_x, last_ground + 1, z));
        assert_eq!(opened_tally.places_tried, expected_places, "tried every earlier place before standing at the last");
    }

    /// For the owner: where the shipped world's first seats stand against the seed's surface.
    #[test]
    #[ignore = "a table for the owner, not a check"]
    fn the_shipped_seats_spawn_heights() {
        let folder = mork_test_support::content::compiled("base");
        let shared = SharedContent::load(&folder).expect("the base set's shared content loads");
        let ServerLocal { server: content, .. } = ServerLocal::load(&folder, &shared).expect("the base set loads");
        let (table, worldgen, habitus_table) = (shared.table(), shared.worldgen(), shared.actors().habitus_table());
        let seed = content.world.terrain_seed;
        let world = ChunkStore::new(seed, worldgen, table.kinds, 1);
        let players = &content.players;
        println!(
            "seed {seed}, spawn ({}, {}), spacing {}",
            players.spawn_x, players.spawn_z, players.spawn_spacing_voxels
        );
        // Where a player fell to from the old spawn, 6 m over the seed's surface of its column: the
        // highest solid voxel under that of the columns its box covers.
        let voxels_per_metre = 1.0 / f64::from(mork_core::world::coords::VOXEL_METRES);
        println!("seat      x  surface  landed  stands  higher (m)");
        for seat in 0..16 {
            let state = spawn_state(players, habitus_table.player(), seat, &world, &table).expect("room");
            let [x, feet, z] = state.position.voxel();
            let surface = surface_height(seed, x, z);
            #[allow(clippy::cast_possible_truncation)]
            let from = surface + (6.0 * voxels_per_metre) as i32;
            let landed = covered(habitus_table.player(), x, z)
                .map(|(x, z)| world.topmost_below(VoxelPos::new(x, from, z), |block| table.solid(block)))
                .max()
                .expect("a column")
                + 1;
            let higher = f64::from(feet - landed) / voxels_per_metre;
            println!("{seat:4} {x:6} {surface:8} {landed:7} {feet:7} {higher:10.1}");
        }
    }

    /// Commit 3a spawn-across-seam test: `spawn_state_at_faceted` warms map squares widened by
    /// `+R_PLANT_MAX` when starting from cold squares and never spawns a player overlapping a
    /// standing tree or rock (shifting aside from trunks, or standing atop flat-top rocks).
    #[test]
    fn faceted_spawn_warms_wider_squares_and_never_spawns_inside_plants() {
        let folder = mork_test_support::content::compiled("new-ground");
        let shared = SharedContent::load(&folder).expect("new-ground shared loads");
        let ServerLocal { server: content, .. } = ServerLocal::load(&folder, &shared).expect("new-ground server loads");
        let table = shared.table();
        let worldgen = shared.worldgen();
        let map = std::sync::Arc::new(shared.map().expect("new-ground has a map"));
        let rules = shared.plants().expect("new-ground has plant rules");
        let habitus_table = shared.actors().habitus_table();
        let player_habitus = habitus_table.player();
        let reach = facets::walks_on_facets("player", player_habitus, content.tick_hz, facets::Limit::walk())
            .expect("player walks on facets");
        let seed = content.world.terrain_seed;

        // First locate a real tree in wooded hills using a separate probe `MapSquares`.
        let probe_squares = MapSquares::new(std::sync::Arc::clone(&map), seed);
        let mut found_tree: Option<(i32, i32)> = None;
        'find: for cz in 8..40_i32 {
            for cx in 8..40_i32 {
                let col = ColumnPos::new(cx, cz);
                let sq = MapSquares::square_of(col.key());
                if probe_squares.with_square(sq, |_| ()).is_none() {
                    probe_squares.warm(sq);
                }
                let plants = probe_squares
                    .with_square(sq, |built| ColumnPlants::of(probe_squares.map(), &rules, &built.list, seed, col, 0))
                    .expect("warmed");
                for (_, p) in plants.iter(col) {
                    if rules.kind(p.kind).tree {
                        let v = p.support_voxel();
                        found_tree = Some((v.x, v.z));
                        break 'find;
                    }
                }
            }
        }
        let (tx, tz) = found_tree.expect("new-ground map has at least one standing tree in search band");

        // Fresh cold `MapSquares` attached to a fresh `ChunkStore`: spawn directly on the tree's
        // voxel column with `search = search_columns_faceted(0, player_habitus)`.
        let cold_squares = MapSquares::new(map, seed);
        let store = ChunkStore::with_squares(seed, worldgen, table.kinds, 16, Some(cold_squares));
        let removals = PlantRemovalStore::new(0, 0);
        let search = search_columns_faceted(0, player_habitus);
        let (spawned, _) =
            spawn_state_at_faceted(tx, tz, search, Ground::Seed, &reach, &store, &table, Some(&rules), Some(&removals));
        let state = spawned.expect("spawn shifts clear of the tree trunk");
        assert!(state.grounded && state.position.is_valid());

        // Verify the spawned state does not overlap any terrain or standing plant.
        let mut cells = facets::Cells::new(reach.limit());
        let mut check_ground = StoreFacetGround::new(&store, &table, Some(&rules), Some(&removals));
        let [cx, cy, cz] = state.position.chunk;
        check_ground.populate(ChunkPos::new(cx - 1, cy - 1, cz - 1), ChunkPos::new(cx + 1, cy + 1, cz + 1));
        assert!(
            !facets::overlaps_solid(&mut cells, player_habitus, &state.position, &check_ground),
            "spawned player at {:?} must not overlap any tree or rock",
            state.position
        );
        assert!(facets::rests(&mut cells, &reach, &state.position, &check_ground), "spawned player is borne");
    }

    /// B1 (`looks-woods-part1-fixes.md`): a player who left inside a tree trunk has no footing on
    /// their saved voxel column and must be relocated beside the tree on rejoin (preserving yaw and
    /// pitch), rather than falling back to the trapped position inside the trunk.
    #[test]
    fn faceted_rejoin_inside_tree_relocates_beside_trunk() {
        const Q: i64 = mork_core::world::map::Q;
        const CHUNK_Q: i64 = 16 * Q;

        let folder = mork_test_support::content::compiled("new-ground");
        let shared = SharedContent::load(&folder).expect("new-ground shared loads");
        let ServerLocal { server: content, .. } = ServerLocal::load(&folder, &shared).expect("new-ground server loads");
        let table = shared.table();
        let worldgen = shared.worldgen();
        let map = std::sync::Arc::new(shared.map().expect("new-ground has a map"));
        let rules = shared.plants().expect("new-ground has plant rules");
        let habitus_table = shared.actors().habitus_table();
        let player_habitus = habitus_table.player();
        let reach = facets::walks_on_facets("player", player_habitus, content.tick_hz, facets::Limit::walk())
            .expect("player walks on facets");
        let seed = content.world.terrain_seed;

        let probe_squares = MapSquares::new(std::sync::Arc::clone(&map), seed);
        let mut found_tree: Option<([i64; 2], i64)> = None;
        'find: for cz in 8..40_i32 {
            for cx in 8..40_i32 {
                let col = ColumnPos::new(cx, cz);
                let sq = MapSquares::square_of(col.key());
                if probe_squares.with_square(sq, |_| ()).is_none() {
                    probe_squares.warm(sq);
                }
                let plants = probe_squares
                    .with_square(sq, |built| ColumnPlants::of(probe_squares.map(), &rules, &built.list, seed, col, 0))
                    .expect("warmed");
                for (_, p) in plants.iter(col) {
                    if rules.kind(p.kind).tree {
                        found_tree = Some((p.at, p.height));
                        break 'find;
                    }
                }
            }
        }
        let ([ax, az], ah) = found_tree.expect("new-ground map has at least one standing tree in search band");
        let left_pos = MorkPosition {
            chunk: [
                i32::try_from(ax.div_euclid(CHUNK_Q)).expect("in world"),
                i32::try_from(ah.div_euclid(CHUNK_Q)).expect("in world"),
                i32::try_from(az.div_euclid(CHUNK_Q)).expect("in world"),
            ],
            offset: [
                ax.rem_euclid(CHUNK_Q) as f32 / (2.0 * Q as f32),
                ah.rem_euclid(CHUNK_Q) as f32 / (2.0 * Q as f32),
                az.rem_euclid(CHUNK_Q) as f32 / (2.0 * Q as f32),
            ],
        };
        assert!(left_pos.is_valid());

        let squares = MapSquares::new(map, seed);
        let store = ChunkStore::with_squares(seed, worldgen, table.kinds, 16, Some(squares));
        let removals = PlantRemovalStore::new(0, 0);

        let left = ActorState { position: left_pos, yaw: 12_345, pitch: -678, grounded: true, ..ActorState::default() };
        let mut cells = facets::Cells::new(reach.limit());
        let mut check_ground = StoreFacetGround::new(&store, &table, Some(&rules), Some(&removals));
        let [lcx, lcy, lcz] = left.position.chunk;
        check_ground.populate(ChunkPos::new(lcx - 1, lcy - 1, lcz - 1), ChunkPos::new(lcx + 1, lcy + 1, lcz + 1));
        assert!(
            facets::overlaps_solid(&mut cells, player_habitus, &left.position, &check_ground),
            "saved position must start inside the tree trunk"
        );

        let rejoined = rejoin_state_faceted(left, &reach, &store, &table, Some(&rules), Some(&removals));
        assert_ne!(rejoined.position, left.position, "rejoin must move player out of the tree trunk");
        assert_eq!((rejoined.yaw, rejoined.pitch), (left.yaw, left.pitch), "rejoin preserves look");
        assert!(rejoined.grounded && rejoined.position.is_valid());

        let [rcx, rcy, rcz] = rejoined.position.chunk;
        check_ground.populate(ChunkPos::new(rcx - 1, rcy - 1, rcz - 1), ChunkPos::new(rcx + 1, rcy + 1, rcz + 1));
        assert!(
            !facets::overlaps_solid(&mut cells, player_habitus, &rejoined.position, &check_ground),
            "rejoined player at {:?} must stand clear of the tree",
            rejoined.position
        );
        assert!(facets::rests(&mut cells, &reach, &rejoined.position, &check_ground), "rejoined player is borne");
        let delta = left.position.to(&rejoined.position);
        let horiz = delta[0].hypot(delta[2]);
        assert!(horiz > 0.1 && horiz <= 4.0, "rejoined beside the tree, not afar: horiz={horiz:.2} m");
    }
}
