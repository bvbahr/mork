//! The squares of the server's table as the thread that owns the table reads them: which slot holds which
//! square, kept by that thread alone and holding only squares that are there.

use std::sync::Arc;
#[cfg(any(test, feature = "test-hooks"))]
use std::sync::atomic::AtomicBool;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use crate::world::coords::ChunkPos;
use crate::world::ground::{SquareSlots, SquareView};
use crate::world::map::{Map, Square};
use crate::world::table::PosTable;

/// What the index looks a square up by.
fn key([x, z]: Square) -> ChunkPos {
    let number = |v: i64| i32::try_from(v).expect("a square of the world is numbered in 32 bits");
    ChunkPos::new(number(x), 0, number(z))
}

/// The table's squares, to read.
pub struct TableSquares {
    slots: Arc<SquareSlots<'static>>,
    map: Arc<Map>,
    seed: u64,
    there: PosTable<u16>,
    /// The reads that found no square.
    faults: AtomicU64,
    /// Whether a test has asked that a fault be counted and no more, to see what the server then does.
    #[cfg(any(test, feature = "test-hooks"))]
    quiet: AtomicBool,
    /// The squares written into the index, over all its calls: what publishing costs.
    #[cfg(any(test, feature = "test-hooks"))]
    published: u64,
}

/// One square that is there, held apart from the store: what a first edit makes its chunk of while the store
/// is being written.
pub struct SquareRef {
    slots: Arc<SquareSlots<'static>>,
    map: Arc<Map>,
    seed: u64,
    slot: usize,
    square: Square,
}

impl SquareRef {
    /// `f` of the map, the square and the seed.
    pub fn read<R>(&self, f: impl FnOnce(&Map, SquareView<'_>, u64) -> R) -> Option<R> {
        self.slots.read(self.slot, self.square, |built| f(&self.map, built, self.seed))
    }
}

impl TableSquares {
    /// Whether a read that finds no square panics: in builds for tests.
    const PANICS: bool = cfg!(any(test, feature = "test-hooks"));

    /// No square is there yet, of `capacity` at most.
    #[must_use]
    pub fn new(slots: Arc<SquareSlots<'static>>, map: Arc<Map>, seed: u64, capacity: usize) -> Self {
        Self {
            slots,
            map,
            seed,
            there: PosTable::new(capacity),
            faults: AtomicU64::new(0),
            #[cfg(any(test, feature = "test-hooks"))]
            quiet: AtomicBool::new(false),
            #[cfg(any(test, feature = "test-hooks"))]
            published: 0,
        }
    }

    /// The bytes `new` takes from the heap for `capacity`.
    #[must_use]
    pub const fn bytes(capacity: usize) -> usize {
        PosTable::<u16>::bytes(capacity)
    }

    /// Sets which squares are there, each with its slot, in place of what was.
    pub fn set_there(&mut self, there: impl Iterator<Item = (Square, u16)>) {
        self.there.clear();
        for (square, slot) in there {
            self.there.insert(key(square), slot).expect("no more squares are there than the table has slots");
            #[cfg(any(test, feature = "test-hooks"))]
            {
                self.published += 1;
            }
        }
    }

    /// The squares written so far.
    #[cfg(any(test, feature = "test-hooks"))]
    #[must_use]
    pub fn published(&self) -> u64 {
        self.published
    }

    /// Adds `square`, in `slot`, to those that are there: what a start does square by square, where
    /// [`Self::set_there`] would write them all for each.
    pub fn add_there(&mut self, square: Square, slot: u16) {
        self.there.insert(key(square), slot).expect("no more squares are there than the table has slots");
        #[cfg(any(test, feature = "test-hooks"))]
        {
            self.published += 1;
        }
    }

    /// Takes `square` from those that are there.
    pub fn remove_there(&mut self, square: Square) {
        self.there.remove(key(square));
        #[cfg(any(test, feature = "test-hooks"))]
        {
            self.published += 1;
        }
    }

    #[must_use]
    pub fn is_there(&self, square: Square) -> bool {
        self.there.get(key(square)).is_some()
    }

    /// Whether `square` is there, for a caller that is to change what a reader of it must then read: one that is
    /// not there is a fault, counted before the change is made or left.
    #[must_use]
    #[track_caller]
    pub fn require(&self, square: Square) -> bool {
        let there = self.is_there(square);
        if !there {
            self.fault(square);
        }
        there
    }

    /// Counts a fault for `square`, which a worker was sent to read and did not find.
    #[track_caller]
    pub fn missed(&self, square: Square) {
        self.fault(square);
    }

    /// The reads that have found no square.
    #[must_use]
    pub fn faults(&self) -> u64 {
        self.faults.load(Relaxed)
    }

    /// From here on a fault is counted and does not panic, as outside a test.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn count_faults_only(&self) {
        self.quiet.store(true, Relaxed);
    }

    /// `square`, for a reader whose square must be there; [`Self::read`] says what becomes of one that is not.
    #[must_use]
    pub fn square(&self, square: Square) -> Option<SquareRef> {
        let Some(slot) = self.there.get(key(square)) else {
            self.fault(square);
            return None;
        };
        let (slots, map) = (Arc::clone(&self.slots), Arc::clone(&self.map));
        Some(SquareRef { slots, map, seed: self.seed, slot: slot.into(), square })
    }

    /// `f` of the map, `square` and the seed. A square that is not there is a fault of the server's, never
    /// air: who asks has made sure that it is.
    ///
    /// # Panics
    ///
    /// In builds for tests, where the square is not there. Elsewhere the fault is counted and logged, and
    /// the answer is `None`.
    pub fn read<R>(&self, square: Square, f: impl FnOnce(&Map, SquareView<'_>, u64) -> R) -> Option<R> {
        let slot = self.there.get(key(square));
        let read = slot.and_then(|slot| self.slots.read(slot.into(), square, |built| f(&self.map, built, self.seed)));
        if read.is_none() {
            self.fault(square);
        }
        read
    }

    #[track_caller]
    #[allow(clippy::assertions_on_constants, reason = "it panics in one build and counts in the other")]
    fn fault(&self, square: Square) {
        // Counted before a test's panic, so that a test which catches it reads the count.
        let before = self.faults.fetch_add(1, Relaxed);
        #[cfg(any(test, feature = "test-hooks"))]
        let quiet = self.quiet.load(Relaxed);
        #[cfg(not(any(test, feature = "test-hooks")))]
        let quiet = false;
        assert!(!Self::PANICS || quiet, "a read found no square of the map at {square:?}");
        if before == 0 || (before + 1).is_power_of_two() {
            eprintln!("mork: a read found no square of the map at {square:?}, {} so far", before + 1);
        }
    }
}
