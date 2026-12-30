//! A cache of a fixed number of entries, each found by its position through an index, reserved when
//! it is made. Until it is full a new position takes the next slot; after that it takes the slot a
//! cursor stands at, or the first one after it that the caller does not spare.

use mork_core::world::table::{Entry, PosTable, Position};

/// What a [`Cache`] holds: each knows the position it is found by.
pub(super) trait Cached {
    type At: Position;
    fn at(&self) -> Self::At;
}

/// The index of a cache: position to slot.
type Index<K> = PosTable<u32, Box<[Entry<u32, K>]>, K>;

pub(super) struct Cache<E: Cached> {
    entries: Vec<E>,
    slots: Index<E::At>,
    room: usize,
    /// Where the next new position is written once the cache is full.
    cursor: usize,
}

impl<E: Cached> Cache<E> {
    pub(super) fn new(room: usize) -> Self {
        Self { entries: Vec::with_capacity(room), slots: PosTable::new(room), room, cursor: 0 }
    }

    /// The bytes a cache of `room` entries allocates.
    pub(super) const fn bytes(room: usize) -> usize {
        room * size_of::<E>() + Index::<E::At>::bytes(room)
    }

    pub(super) fn get(&self, at: E::At) -> Option<&E> {
        self.slots.get(at).map(|slot| &self.entries[slot as usize])
    }

    /// Writes `entry` over the one of its position, or else in a slot of its own, whose entry, if
    /// the cache is full, is the first from the cursor on that `spared` is not true of.
    pub(super) fn put(&mut self, entry: E, spared: impl Fn(E::At) -> bool) {
        let at = entry.at();
        if let Some(slot) = self.slots.get(at) {
            self.entries[slot as usize] = entry;
            return;
        }
        let slot = if self.entries.len() < self.room {
            self.entries.push(entry);
            self.entries.len() - 1
        } else {
            let victim = (0..self.room)
                .map(|step| (self.cursor + step) % self.room)
                .find(|&slot| !spared(self.entries[slot].at()))
                .unwrap_or(self.cursor);
            self.slots.remove(self.entries[victim].at());
            self.entries[victim] = entry;
            self.cursor = (victim + 1) % self.room;
            victim
        };
        self.index(at, slot);
    }

    fn index(&mut self, at: E::At, slot: usize) {
        let slot = u32::try_from(slot).expect("slots are far fewer than u32");
        self.slots.insert(at, slot).expect("the index has a place for every slot");
    }
}

#[cfg(feature = "test-hooks")]
impl<E: Cached> Cache<E> {
    pub(super) fn is_full(&self) -> bool {
        self.entries.len() == self.room
    }

    /// Gives each entry whose position `chosen` picks another with `unask`, one that nothing asks
    /// for, puts all that `unasked` is true of where the next new positions take their slots, and
    /// lays the index anew.
    pub(super) fn make_cold(
        &mut self,
        chosen: impl Fn(E::At) -> bool,
        mut unask: impl FnMut(&mut E),
        unasked: impl Fn(E::At) -> bool,
    ) {
        for entry in &mut self.entries {
            if chosen(entry.at()) {
                unask(entry);
            }
        }
        self.entries.sort_unstable_by_key(|entry| !unasked(entry.at()));
        self.cursor = 0;
        self.slots.clear();
        for slot in 0..self.entries.len() {
            self.index(self.entries[slot].at(), slot);
        }
    }
}

#[cfg(test)]
impl<E: Cached> Cache<E> {
    pub(super) fn room(&self) -> usize {
        self.room
    }

    /// Changes the entry at `at`, which keeps its position.
    pub(super) fn change(&mut self, at: E::At, change: impl FnOnce(&mut E)) {
        let slot = self.slots.get(at).expect("cached");
        change(&mut self.entries[slot as usize]);
    }

    pub(super) fn set_cursor(&mut self, slot: usize) {
        self.cursor = slot % self.room;
    }
}
