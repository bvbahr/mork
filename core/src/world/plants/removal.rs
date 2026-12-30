//! Preallocated, persisted record of removed plants (`DESIGN-obstacles.md` §4, H8).
//!
//! Each column with at least one removed plant holds a 4-bit cell mask (`1..=15`), a monotonically
//! increasing version (`>= 1`), and its allocation pool provenance (`DigReserve` vs `FellingPool`).
//! Updating an already-present column never consumes another slot, and a full felling pool still
//! lets digs consume their dedicated reserve.

use super::{CELLS_PER_COLUMN, PlantId};
use crate::world::coords::ColumnPos;
use crate::world::store::Captured;
use crate::world::table::{Entry, PosTable};

/// Which capacity pool owns a column's removal entry (persisted so reloads enforce both bounds).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pool {
    DigReserve = 0,
    FellingPool = 1,
}

impl Pool {
    pub const fn bit(self) -> u8 {
        match self {
            Self::DigReserve => 0,
            Self::FellingPool => 1 << 4,
        }
    }

    pub const fn from_packed(mask_and_pool: u8) -> Option<(u8, Self)> {
        if (mask_and_pool & 0b1110_0000) != 0 {
            return None;
        }
        let mask = mask_and_pool & 0x0f;
        if mask == 0 {
            return None;
        }
        let pool = if (mask_and_pool & (1 << 4)) != 0 { Self::FellingPool } else { Self::DigReserve };
        Some((mask, pool))
    }
}

/// Persistent image record of one column with removed plants (`13 B` on disk).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedPlantRemoval {
    pub column: ColumnPos,
    pub version: u32,
    pub mask: u8,
    pub pool: Pool,
}

impl SavedPlantRemoval {
    pub const EMPTY: Self = Self { column: ColumnPos::new(0, 0), version: 0, mask: 0, pool: Pool::DigReserve };
    /// On-disk record width: `cx(4) + cz(4) + version(4) + mask_and_pool(1) = 13` bytes.
    pub const ENCODED_BYTES: usize = 13;

    pub const fn packed_mask_and_pool(self) -> u8 {
        (self.mask & 0x0f) | self.pool.bit()
    }
}

/// Live removal event emitted when a plant bit transitions from standing to removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RemovedEvent {
    pub column: ColumnPos,
    pub version: u32,
    pub mask: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlantRemovalError {
    OutOfWorld,
    InvalidCell,
    StoreFull,
    VersionExhausted,
    /// The square of the map that the plant stands in is not there.
    NoSquare,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlantRestoreError {
    InvalidPosition,
    DuplicatePosition,
    InvalidMask,
    InvalidVersion,
    DigPoolFull,
    FellingPoolFull,
}

#[derive(Clone, Copy)]
struct RemovedColumn {
    column: ColumnPos,
    version: u32,
    mask: u8,
    pool: Pool,
    dirty: bool,
}

impl RemovedColumn {
    const EMPTY: Self =
        Self { column: ColumnPos::new(0, 0), version: 0, mask: 0, pool: Pool::DigReserve, dirty: false };
}

type ColumnIndex = PosTable<u32, Box<[Entry<u32, ColumnPos>]>, ColumnPos>;

/// Preallocated removal store owned by the server sim (`D-PSG42SGCEEZ762OS`).
/// When both capacities are zero (non-faceted worlds), allocates zero heap bytes.
pub struct PlantRemovalStore {
    dig_cap: usize,
    fell_cap: usize,
    dig_used: usize,
    fell_used: usize,
    index: Option<ColumnIndex>,
    entries: Box<[RemovedColumn]>,
}

impl PlantRemovalStore {
    pub fn new(dig_cap: usize, fell_cap: usize) -> Self {
        let cap = dig_cap.checked_add(fell_cap).expect("plant removal capacities fit usize");
        if cap == 0 {
            return Self { dig_cap: 0, fell_cap: 0, dig_used: 0, fell_used: 0, index: None, entries: Box::from([]) };
        }
        Self {
            dig_cap,
            fell_cap,
            dig_used: 0,
            fell_used: 0,
            index: Some(PosTable::new(cap)),
            entries: vec![RemovedColumn::EMPTY; cap].into_boxed_slice(),
        }
    }

    /// Exact heap bytes allocated by `new(dig_cap, fell_cap)`.
    pub const fn bytes(dig_cap: usize, fell_cap: usize) -> usize {
        let cap = dig_cap + fell_cap;
        if cap == 0 {
            return 0;
        }
        ColumnIndex::bytes(cap) + cap * size_of::<RemovedColumn>()
    }

    pub const fn dig_cap(&self) -> usize {
        self.dig_cap
    }

    pub const fn fell_cap(&self) -> usize {
        self.fell_cap
    }

    pub const fn dig_used(&self) -> usize {
        self.dig_used
    }

    pub const fn fell_used(&self) -> usize {
        self.fell_used
    }

    pub const fn used(&self) -> usize {
        self.dig_used + self.fell_used
    }

    #[inline]
    pub fn mask(&self, column: ColumnPos) -> u8 {
        self.index.as_ref().and_then(|idx| idx.get(column)).map_or(0, |slot| self.entries[slot as usize].mask)
    }

    #[inline]
    pub fn version(&self, column: ColumnPos) -> u32 {
        self.index.as_ref().and_then(|idx| idx.get(column)).map_or(0, |slot| self.entries[slot as usize].version)
    }

    pub fn entry(&self, column: ColumnPos) -> Option<SavedPlantRemoval> {
        let slot = self.index.as_ref()?.get(column)? as usize;
        let row = self.entries[slot];
        Some(SavedPlantRemoval { column: row.column, version: row.version, mask: row.mask, pool: row.pool })
    }

    /// Whether removing a plant in `column` charged to `pool` has room (always true for an
    /// already-tracked column, otherwise checks `pool`'s remaining slots).
    pub fn can_remove(&self, column: ColumnPos, pool: Pool) -> bool {
        if !column.in_chunk_world() {
            return false;
        }
        if self.index.as_ref().and_then(|idx| idx.get(column)).is_some() {
            return true;
        }
        match pool {
            Pool::DigReserve => self.dig_used < self.dig_cap,
            Pool::FellingPool => self.fell_used < self.fell_cap,
        }
    }

    /// Marks `id` removed, charging a new column entry to `pool`. Updating an existing column
    /// consumes no additional slot and preserves its original pool provenance.
    pub fn remove(&mut self, id: PlantId, pool: Pool) -> Result<Option<RemovedEvent>, PlantRemovalError> {
        if !id.column.in_chunk_world() {
            return Err(PlantRemovalError::OutOfWorld);
        }
        if usize::from(id.cell) >= CELLS_PER_COLUMN {
            return Err(PlantRemovalError::InvalidCell);
        }
        let bit = 1u8 << id.cell;
        if let Some(slot) = self.index.as_ref().and_then(|idx| idx.get(id.column)) {
            let row = &mut self.entries[slot as usize];
            if (row.mask & bit) != 0 {
                return Ok(None);
            }
            let version = row.version.checked_add(1).ok_or(PlantRemovalError::VersionExhausted)?;
            row.mask |= bit;
            row.version = version;
            row.dirty = true;
            return Ok(Some(RemovedEvent { column: id.column, version, mask: row.mask }));
        }
        match pool {
            Pool::DigReserve if self.dig_used >= self.dig_cap => return Err(PlantRemovalError::StoreFull),
            Pool::FellingPool if self.fell_used >= self.fell_cap => return Err(PlantRemovalError::StoreFull),
            _ => {}
        }
        let slot = self.used();
        let index = self.index.as_mut().expect("non-zero pool capacity allocates index");
        index.insert(id.column, slot as u32).map_err(|_| PlantRemovalError::StoreFull)?;
        self.entries[slot] = RemovedColumn { column: id.column, version: 1, mask: bit, pool, dirty: true };
        match pool {
            Pool::DigReserve => self.dig_used += 1,
            Pool::FellingPool => self.fell_used += 1,
        }
        Ok(Some(RemovedEvent { column: id.column, version: 1, mask: bit }))
    }

    /// Zero-allocation checkpoint capture into the preallocated `storage::Image` mirror slice.
    pub fn capture(&mut self, out: &mut [SavedPlantRemoval]) -> Captured {
        let used = self.used();
        debug_assert!(out.len() >= used, "image plant removal mirror is smaller than live store");
        let mut refreshed = 0;
        for (slot, row) in self.entries[..used].iter_mut().enumerate() {
            if row.dirty {
                out[slot] =
                    SavedPlantRemoval { column: row.column, version: row.version, mask: row.mask, pool: row.pool };
                row.dirty = false;
                refreshed += 1;
            }
        }
        Captured { used, refreshed }
    }

    /// Restores one saved record during world load, enforcing position bounds, non-zero mask,
    /// version matching the count of removed plants (`mask.count_ones()`), uniqueness, and
    /// independent per-pool capacities.
    pub fn restore(&mut self, saved: SavedPlantRemoval) -> Result<(), PlantRestoreError> {
        if !saved.column.in_chunk_world() {
            return Err(PlantRestoreError::InvalidPosition);
        }
        if saved.mask == 0 || (saved.mask & !0x0f) != 0 {
            return Err(PlantRestoreError::InvalidMask);
        }
        if saved.version != saved.mask.count_ones() {
            return Err(PlantRestoreError::InvalidVersion);
        }
        if self.index.as_ref().and_then(|idx| idx.get(saved.column)).is_some() {
            return Err(PlantRestoreError::DuplicatePosition);
        }
        match saved.pool {
            Pool::DigReserve if self.dig_used >= self.dig_cap => return Err(PlantRestoreError::DigPoolFull),
            Pool::FellingPool if self.fell_used >= self.fell_cap => return Err(PlantRestoreError::FellingPoolFull),
            _ => {}
        }
        let slot = self.used();
        let index = self.index.as_mut().expect("non-zero pool capacity allocates index");
        index.insert(saved.column, slot as u32).map_err(|_| match saved.pool {
            Pool::DigReserve => PlantRestoreError::DigPoolFull,
            Pool::FellingPool => PlantRestoreError::FellingPoolFull,
        })?;
        self.entries[slot] = RemovedColumn {
            column: saved.column,
            version: saved.version,
            mask: saved.mask,
            pool: saved.pool,
            dirty: false,
        };
        match saved.pool {
            Pool::DigReserve => self.dig_used += 1,
            Pool::FellingPool => self.fell_used += 1,
        }
        Ok(())
    }
}
