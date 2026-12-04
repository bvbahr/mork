//! The chunks the sim holds in memory around its players so that actors can collide with them
//! (B-TNUSO73AGY5D2FU2). The sim owns them, so a collision never waits for a generation thread,
//! and its pool is sized from content: chunks of players that stand together are shared, and a
//! pool that held a window for every player alone is never short of a place for one that is wanted.
//!
//! Which chunks are held changes only as players cross chunk edges, and then by at most the
//! content's loads for a tick, so the cost of keeping them is bounded however fast anyone moves.

use mork_core::movement::Solids;
use mork_core::world::block::{BlockId, is_solid};
use mork_core::world::chunk::{Blocks, air};
use mork_core::world::store::ChunkStore;
use mork_core::world::table::PosTable;
use mork_core::world::worldgen::Generator;
use mork_core::world::{ChunkPos, VoxelPos};

/// How many chunks each way from its own an actor's step reads: its box and the step it takes are
/// less than a chunk, which `MovementContent::check_for_tick` holds the content to.
pub(crate) const STEP_REACH: i32 = 1;

struct Resident {
    /// What the chunk is, or `None` while the place is free.
    pos: Option<ChunkPos>,
    /// The tick this place was last wanted at; a place not wanted this tick may be given to another chunk.
    wanted: u64,
    blocks: Box<Blocks>,
}

pub(crate) struct Residency {
    places: Box<[Resident]>,
    /// Where each held chunk is in `places`.
    index: PosTable<u32>,
    /// How many chunks each way from a player's own are held, horizontally and vertically.
    reach: (i32, i32),
    loads_per_tick: usize,
}

/// The chunks within `reach` of `centre`, nearest first, so that what a step needs is held before
/// what only a later one will.
fn around(centre: ChunkPos, reach: (i32, i32)) -> impl Iterator<Item = ChunkPos> {
    let furthest = reach.0.max(reach.1);
    (0..=furthest).flat_map(move |ring| {
        (-reach.1..=reach.1).flat_map(move |dy| {
            (-reach.0..=reach.0).flat_map(move |dz| {
                (-reach.0..=reach.0)
                    .filter(move |dx| dx.abs().max(dy.abs()).max(dz.abs()) == ring)
                    .map(move |dx| ChunkPos::new(centre.x + dx, centre.y + dy, centre.z + dz))
            })
        })
    })
}

impl Residency {
    /// A pool of `places` chunks, all allocated now.
    pub(crate) fn new(places: usize, reach: (i32, i32), loads_per_tick: usize) -> Self {
        Self {
            places: (0..places).map(|_| Resident { pos: None, wanted: 0, blocks: air() }).collect(),
            index: PosTable::new(places),
            reach,
            loads_per_tick,
        }
    }

    /// The bytes a pool of `places` chunks allocates.
    pub(crate) const fn bytes(places: usize) -> usize {
        places * (size_of::<Resident>() + size_of::<Blocks>()) + PosTable::<u32>::bytes(places)
    }

    fn rebuild_index(&mut self) {
        self.index.clear();
        for (at, place) in self.places.iter().enumerate() {
            if let Some(pos) = place.pos {
                let at = u32::try_from(at).expect("a pool is far smaller than u32");
                self.index.insert(pos, at).expect("the index holds a chunk for every place");
            }
        }
    }

    /// Holds the chunks around each of `centres` as of `tick`, making at most the content's loads
    /// of the missing ones, the nearest to any centre first, and letting go of chunks no centre
    /// wants when a place is needed.
    pub(crate) fn keep(
        &mut self,
        centres: impl Iterator<Item = ChunkPos> + Clone,
        // Clone: the chunks wanted are marked before any is loaded.
        tick: u64,
        store: &ChunkStore,
        generator: &mut Generator,
    ) {
        let reach = self.reach;
        for pos in centres.clone().flat_map(|centre| around(centre, reach)) {
            if let Some(at) = self.index.get(pos) {
                self.places[at as usize].wanted = tick;
            }
        }
        let mut loads = self.loads_per_tick;
        for pos in centres.flat_map(|centre| around(centre, reach)) {
            if loads == 0 {
                return;
            }
            if pos.in_world() && self.index.get(pos).is_none() && self.load(pos, tick, store, generator) {
                loads -= 1;
            }
        }
    }

    /// Makes `pos` held, in a place no one wants this tick; false when there is none.
    fn load(&mut self, pos: ChunkPos, tick: u64, store: &ChunkStore, generator: &mut Generator) -> bool {
        let Some(at) = self.places.iter().position(|place| place.pos.is_none() || place.wanted < tick) else {
            return false;
        };
        let place = &mut self.places[at];
        if store.copy_edited(pos, &mut place.blocks).is_none() {
            generator.generate_chunk(store.terrain_seed(), pos, &mut place.blocks);
        }
        let evicted = place.pos.replace(pos).is_some();
        place.wanted = tick;
        if evicted {
            // The table cannot forget one chunk, so it is made again from the places.
            self.rebuild_index();
        } else {
            let at = u32::try_from(at).expect("a pool is far smaller than u32");
            self.index.insert(pos, at).expect("the index holds a chunk for every place");
        }
        true
    }

    /// Applies an edit the store made to a chunk that is held, so that what actors collide with is
    /// what clients are told.
    pub(crate) fn edited(&mut self, pos: ChunkPos, index: usize, block: BlockId) {
        if let Some(at) = self.index.get(pos) {
            self.places[at as usize].blocks[index] = block;
        }
    }

    /// Whether every chunk of the world that an actor in `centre` steps against is held.
    pub(crate) fn holds_around(&self, centre: ChunkPos) -> bool {
        around(centre, (STEP_REACH, STEP_REACH)).all(|pos| !pos.in_world() || self.index.get(pos).is_some())
    }

    /// How many chunks are held.
    #[cfg(test)]
    pub(crate) fn held(&self) -> usize {
        self.index.len()
    }
}

impl Solids for Residency {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        let at = VoxelPos::new(voxel[0], voxel[1], voxel[2]);
        let chunk = at.chunk();
        // The world's edge and what is not held both stop an actor.
        let Some(held) = chunk.in_world().then(|| self.index.get(chunk)).flatten() else { return true };
        is_solid(self.places[held as usize].blocks[at.index()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mork_core::world::worldgen::block_at;

    const SEED: u64 = 7;

    fn centre() -> ChunkPos {
        ChunkPos::new(2, 1, -3)
    }

    fn residency(places: usize, loads: usize) -> (Residency, ChunkStore, Generator) {
        (Residency::new(places, (1, 1), loads), ChunkStore::new(SEED, 4), Generator::new())
    }

    #[test]
    fn the_chunks_around_a_player_are_held_at_a_bounded_rate_nearest_first() {
        let (mut residency, store, mut generator) = residency(27, 8);
        let mut tick = 1;
        residency.keep([centre()].into_iter(), tick, &store, &mut generator);
        assert_eq!(residency.held(), 8, "no more than the loads of a tick");
        assert!(residency.index.get(centre()).is_some(), "the player's own chunk first");
        while !residency.holds_around(centre()) {
            tick += 1;
            residency.keep([centre()].into_iter(), tick, &store, &mut generator);
        }
        assert_eq!((residency.held(), tick), (27, 4));
    }

    #[test]
    fn a_held_chunk_is_the_world_s_and_what_is_not_held_or_not_in_the_world_is_solid() {
        let (mut residency, store, mut generator) = residency(27, 27);
        residency.keep([centre()].into_iter(), 1, &store, &mut generator);
        let probe = centre().voxel(5);
        assert_eq!(residency.solid([probe.x, probe.y, probe.z]), is_solid(block_at(SEED, probe)));
        assert!(residency.solid([probe.x + 1000, probe.y, probe.z]), "not held");
        assert!(residency.solid([0, mork_core::world::coords::MIN_Y - 1, 0]), "below the world");
    }

    #[test]
    fn a_chunk_no_one_is_near_gives_its_place_to_one_someone_is() {
        let (mut residency, store, mut generator) = residency(27, 27);
        residency.keep([centre()].into_iter(), 1, &store, &mut generator);
        let far = ChunkPos::new(40, 1, 40);
        residency.keep([far].into_iter(), 2, &store, &mut generator);
        assert!(residency.holds_around(far));
        assert!(residency.index.get(centre()).is_none());
        assert_eq!(residency.held(), 27);
    }

    #[test]
    fn two_players_together_share_their_chunks() {
        let (mut residency, store, mut generator) = residency(54, 54);
        let next = ChunkPos::new(centre().x + 1, centre().y, centre().z);
        residency.keep([centre(), next].into_iter(), 1, &store, &mut generator);
        assert_eq!(residency.held(), 36, "a 3x3x3 and a 3x3x3 one chunk over overlap in 18");
    }

    #[test]
    fn an_edit_reaches_the_copy_held() {
        let (mut residency, store, mut generator) = residency(27, 27);
        residency.keep([centre()].into_iter(), 1, &store, &mut generator);
        let at = centre().voxel(100);
        residency.edited(centre(), 100, mork_core::world::block::STONE);
        assert!(residency.solid([at.x, at.y, at.z]));
        residency.edited(centre(), 100, mork_core::world::block::AIR);
        assert!(!residency.solid([at.x, at.y, at.z]));
    }
}
