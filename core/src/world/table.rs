//! A table from positions, a chunk's or a voxel's, to small values, of a capacity fixed when it is
//! made: the server's per-client subscriptions, its edited chunks and the sim's reach, and the
//! client's chunks and columns, are looked up by position in tables that must never grow
//! (D-PSG42SGCEEZ762OS). The server's own their memory; the client's are laid in the block it lends
//! (D-VJ4AJBXXRDPTBKNA).
//! Open addressing at no more than half full, so a lookup is a probe or two, and a removal that
//! moves the entries behind it back, so no tombstones. The hash is fixed, so a table behaves the
//! same in every run (D-276Z5EFVMZJ73CIW).

use std::marker::PhantomData;
use std::ops::DerefMut;

use super::coords::{ChunkPos, ColumnPos, VoxelPos};
use super::plants::PlantId;
use crate::actors::arena::{Arena, Full};

/// The table is full: at its capacity it rejects, never grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableFull;

/// A position a table is looked up by.
pub trait Position: Copy + PartialEq {
    fn axes(self) -> [i32; 3];
}

impl Position for ChunkPos {
    fn axes(self) -> [i32; 3] {
        [self.x, self.y, self.z]
    }
}

impl Position for VoxelPos {
    fn axes(self) -> [i32; 3] {
        [self.x, self.y, self.z]
    }
}

impl Position for ColumnPos {
    fn axes(self) -> [i32; 3] {
        [self.x, 0, self.z]
    }
}

impl Position for PlantId {
    fn axes(self) -> [i32; 3] {
        [self.column.x, i32::from(self.cell), self.column.z]
    }
}

pub type Entry<V, K = ChunkPos> = Option<(K, V)>;

/// `S` is where the entries are: a box of the table's own, unless it says otherwise. `K` is the
/// position it is looked up by: a chunk's, unless it says otherwise.
/// No part of the C API, and the header's generator is told so, which cannot read the default.
///
/// cbindgen:ignore
pub struct PosTable<V: Copy, S = Box<[Entry<V>]>, K = ChunkPos> {
    entries: S,
    capacity: usize,
    len: usize,
    values: PhantomData<(K, V)>,
}

/// A table of the server's own memory, looked up by voxel.
pub type VoxelTable<V> = PosTable<V, Box<[Entry<V, VoxelPos>]>, VoxelPos>;

/// A table of the server's own memory, looked up by standing plant.
pub type PlantTable<V> = PosTable<V, Box<[Entry<V, PlantId>]>, PlantId>;

/// The slot count that keeps a table of `capacity` entries at most half full.
const fn slots_for(capacity: usize) -> usize {
    (capacity * 2).next_power_of_two()
}

fn hash(pos: impl Position) -> usize {
    let mut h = 0x9e37_79b9_7f4a_7c15_u64;
    for axis in pos.axes() {
        h = (h ^ u64::from(axis as u32)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h ^= h >> 29;
    }
    h as usize
}

impl<V: Copy, K: Position> PosTable<V, Box<[Entry<V, K>]>, K> {
    /// A table that holds `capacity` entries, allocated now.
    pub fn new(capacity: usize) -> Self {
        let entries = vec![None; slots_for(capacity)].into_boxed_slice();
        Self { entries, capacity, len: 0, values: PhantomData }
    }

    /// The bytes a table of `capacity` entries allocates.
    pub const fn bytes(capacity: usize) -> usize {
        slots_for(capacity) * size_of::<Entry<V, K>>()
    }
}

impl<'a, V: Copy> PosTable<V, &'a mut [Entry<V>]> {
    /// A table that holds `capacity` entries, laid in the arena's block.
    pub fn in_arena(arena: &Arena<'a>, capacity: usize) -> Result<Self, Full> {
        Ok(Self { entries: arena.slice(slots_for(capacity), None)?, capacity, len: 0, values: PhantomData })
    }
}

impl<V: Copy, K: Position, S: DerefMut<Target = [Entry<V, K>]>> PosTable<V, S, K> {
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The slot holding `pos`, or the empty one it would take. Probing ends: the table is never
    /// more than half full.
    fn find(&self, pos: K) -> usize {
        let mask = self.entries.len() - 1;
        let mut at = hash(pos) & mask;
        while self.entries[at].is_some_and(|(held, _)| held != pos) {
            at = (at + 1) & mask;
        }
        at
    }

    pub fn get(&self, pos: K) -> Option<V> {
        self.entries[self.find(pos)].map(|(_, value)| value)
    }

    /// Sets the value at `pos`; fails only for a position the table does not hold, when it is full.
    pub fn insert(&mut self, pos: K, value: V) -> Result<(), TableFull> {
        let at = self.find(pos);
        if self.entries[at].is_none() {
            if self.len == self.capacity {
                return Err(TableFull);
            }
            self.len += 1;
        }
        self.entries[at] = Some((pos, value));
        Ok(())
    }

    /// Forgets `pos`. The entries after it that probed past its place move back into the gap, so
    /// that no lookup stops short at it.
    pub fn remove(&mut self, pos: K) {
        let mask = self.entries.len() - 1;
        let mut gap = self.find(pos);
        if self.entries[gap].is_none() {
            return;
        }
        self.entries[gap] = None;
        self.len -= 1;
        let mut at = gap;
        loop {
            at = (at + 1) & mask;
            let Some((held, value)) = self.entries[at] else { return };
            // The entry may move into the gap unless its home lies cyclically between the gap and it.
            let home = hash(held) & mask;
            if (at.wrapping_sub(home) & mask) >= (at.wrapping_sub(gap) & mask) {
                self.entries[gap] = Some((held, value));
                self.entries[at] = None;
                gap = at;
            }
        }
    }

    /// Forgets every entry, keeping the room.
    pub fn clear(&mut self) {
        self.entries.fill(None);
        self.len = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(i: i32) -> ChunkPos {
        ChunkPos::new(i, -i, i / 3)
    }

    #[test]
    fn holds_its_capacity_and_refuses_one_more_but_still_updates() {
        let mut table = PosTable::new(100);
        for i in 0..100 {
            assert_eq!(table.insert(pos(i), i), Ok(()));
        }
        assert_eq!(table.insert(pos(100), 100), Err(TableFull));
        assert_eq!(table.insert(pos(7), 700), Ok(()), "a held position is updated, not added");
        assert_eq!((table.get(pos(7)), table.get(pos(99)), table.get(pos(100))), (Some(700), Some(99), None));
        assert_eq!(table.len(), 100);
    }

    #[test]
    fn a_removed_position_is_forgotten_and_the_ones_probed_past_it_are_still_found() {
        let mut table = PosTable::new(64);
        (0..64).for_each(|i| table.insert(pos(i), i).expect("room"));
        for gone in (0..64).step_by(3) {
            table.remove(pos(gone));
            table.remove(pos(gone));
        }
        for i in 0..64 {
            assert_eq!(table.get(pos(i)), (i % 3 != 0).then_some(i), "position {i}");
        }
        assert_eq!(table.len(), 42);
        assert_eq!(table.insert(pos(0), 0), Ok(()));
    }

    #[test]
    fn clearing_forgets_everything_and_makes_room_again() {
        let mut table = PosTable::new(4);
        (0..4).for_each(|i| table.insert(pos(i), i).expect("room"));
        table.clear();
        assert!(table.is_empty());
        assert_eq!(table.get(pos(1)), None);
        assert_eq!(table.insert(pos(9), 9), Ok(()));
    }

    #[test]
    fn its_allocation_is_what_bytes_says() {
        assert_eq!(PosTable::<u32>::new(1000).entries.len() * size_of::<Entry<u32>>(), PosTable::<u32>::bytes(1000));
    }
}
