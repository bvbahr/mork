//! The squares of the map for tests: a map, a seed, and the squares a test names, each made at once in a slot
//! of its own on the heap, by the [`SquareSlots::make`] the game makes its squares with. There is no queue, no
//! wait and no thread: a square nobody made is not there.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

use super::{Room, SquareMaker, SquareSlots, SquareView};
use crate::world::map::{Map, Square};
use crate::world::store::ChunkStore;

/// The squares made so far of one map and seed. A clone shares them.
#[derive(Clone)]
pub struct TestSquares(Arc<Made>);

struct Made {
    map: Arc<Map>,
    seed: u64,
    room: Room,
    squares: RwLock<BTreeMap<Square, Arc<SquareSlots<'static>>>>,
}

impl TestSquares {
    /// None made yet.
    #[must_use]
    pub fn new(map: impl Into<Arc<Map>>, seed: u64) -> Self {
        let map = map.into();
        let room = Room::of(&map);
        Self(Arc::new(Made { map, seed, room, squares: RwLock::default() }))
    }

    #[must_use]
    pub fn map(&self) -> &Map {
        &self.0.map
    }

    #[must_use]
    pub fn seed(&self) -> u64 {
        self.0.seed
    }

    /// Makes `square` here and now, unless it is made already.
    pub fn make(&self, square: Square) {
        if self.slot_of(square).is_some() {
            return;
        }
        // Made outside the lock. Two threads that make one square at once both make it, and one is dropped.
        let slot = SquareSlots::new(1, self.0.room);
        slot.make(0, square, &mut SquareMaker::new(), &self.0.map, self.0.seed);
        self.0.squares.write().expect("no maker panics under the lock").entry(square).or_insert(Arc::new(slot));
    }

    /// `f` of `square`.
    ///
    /// # Panics
    ///
    /// Where nobody made it.
    #[track_caller]
    pub fn read<R>(&self, square: Square, f: impl FnOnce(SquareView<'_>) -> R) -> R {
        let Some(slot) = self.slot_of(square) else { panic!("nobody made the square {square:?}") };
        slot.read(0, square, f).expect("a made square stays in its slot")
    }

    /// Gives `store` a table that holds `there` and no other square, in place of any it had. A square named
    /// twice is held once.
    pub fn attach(&self, store: &mut ChunkStore, there: &[Square]) {
        assert_eq!(store.terrain_seed(), self.seed(), "the store reads its squares with its own seed");
        let there: BTreeSet<Square> = there.iter().copied().collect();
        let slots = Arc::new(SquareSlots::new(there.len(), self.0.room));
        let mut maker = SquareMaker::new();
        for (slot, &square) in there.iter().enumerate() {
            slots.make(slot, square, &mut maker, &self.0.map, self.0.seed);
        }
        store.attach_table(slots, Arc::clone(&self.0.map), there.len());
        let table = store.table_squares_mut().expect("just attached");
        for (slot, &square) in there.iter().enumerate() {
            table.add_there(square, u16::try_from(slot).expect("a test names few squares"));
        }
    }

    fn slot_of(&self, square: Square) -> Option<Arc<SquareSlots<'static>>> {
        self.0.squares.read().expect("no maker panics under the lock").get(&square).cloned()
    }
}
