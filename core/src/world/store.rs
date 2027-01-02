//! The authority's chunk store (D-XKHGXTMKAA3T5NQO). Chunks nobody edited are not stored: they are
//! the terrain seed. A chunk once edited is stored whole, with a version that rises on every edit
//! and the hash of its blocks, in buffers allocated when the store is made (D-PSG42SGCEEZ762OS).
//! The store is the sim thread's alone: an edit takes how to make the unedited chunk, and it never
//! allocates.

use std::cell::RefCell;
use std::sync::Arc;

use super::block::{MorkBlockId, MorkBlockTable};
use super::chunk::{Blocks, air};
use super::codec::chunk_hash;
use super::coords::{CHUNK_EDGE_METRES, ChunkPos, ColumnPos, MAX_CHUNK_Y, MIN_CHUNK_Y, MIN_Y, SHIFT, VOLUME, VoxelPos};
use super::ground::{
    HeldSides, SquareSlots, SquareView, cell_parts, generated_sliver_block, map_cell_land_top, map_column_top,
    map_land_top, map_voxel_at,
};
use super::light::NO_TOP;
use super::map::{Map, Square};
use super::table::PosTable;
use super::voxel::{RampMode, Voxel, all_legal};
use super::worldgen::{Generator, MorkWorldgen, block_at, column_top};
use crate::actors::position::MorkPosition;
use crate::world::map::square_of_voxel;

mod land;
mod squares;

pub use squares::{SquareRef, TableSquares};

const _: () = assert!(VOLUME <= 1 << 16, "an edit names its voxel in sixteen bits");

/// What a chunk is at a moment: how many times it has been edited, and the hash of its blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkState {
    pub version: u32,
    pub hash: u64,
}

/// One edit, as the fast path tells clients about it: the version it moves the chunk to, and the
/// hash the chunk has then, so a client that applied it can tell whether it got the same chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditEvent {
    pub pos: ChunkPos,
    pub version: u32,
    pub index: u16,
    pub voxel: Voxel,
    pub hash: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    OutOfWorld,
    UnknownBlock,
    /// The mode names a run that is none, or longer than a word holds.
    BadRun,
    /// The block's shape does not lie as the mode says, or this world's ground holds no such shape (`Voxel::legal`).
    IllegalWord,
    /// Every buffer holds an edited chunk already; the edit is refused, never the store grown.
    StoreFull,
    /// A successor would wrap to the reserved version of untouched terrain.
    VersionExhausted,
    /// The server has no square of the map at the voxel: the ground is edited only where players or mobs are.
    NoSquare,
}

thread_local! {
    /// One generator per thread that generates here, so the lattices are not rebuilt for every chunk.
    static GENERATOR: RefCell<Generator> = RefCell::new(Generator::new());
}

/// Chunk `pos` of the terrain seed's world, as generated. Safe from any thread, and allocating:
/// for tests and tools, not for the server's threads, which generate into buffers of their own.
pub fn generated_chunk(worldgen: &MorkWorldgen, terrain_seed: u64, pos: ChunkPos) -> Box<Blocks> {
    let mut blocks = air();
    GENERATOR.with_borrow_mut(|generator| generator.generate_chunk(worldgen, terrain_seed, pos, &mut blocks));
    blocks
}

/// The state of an unedited chunk: version zero and the hash of what the terrain seed makes of it.
pub fn generated_state(worldgen: &MorkWorldgen, terrain_seed: u64, pos: ChunkPos) -> ChunkState {
    ChunkState { version: 0, hash: chunk_hash(generated_chunk(worldgen, terrain_seed, pos).iter().copied()) }
}

/// The topmost voxel of a voxel column below `from` that `is` holds, where the terrain seed's own is
/// `seed_top`, `edited` says which chunks (by height) differ from the seed's and `is` reads a voxel.
/// What no edit touched holds nothing `is` holds above `seed_top` and holds `seed_top` itself, so a
/// chunk the edits left alone is skipped, or answered, without a voxel read: a search from a roof,
/// or from the top of the world, costs the voxels of the chunks edited under it, not its height
/// above the ground.
fn topmost_below(from: i32, seed_top: i32, edited: impl Fn(i32) -> bool, mut is: impl FnMut(i32) -> bool) -> i32 {
    let mut y = from - 1;
    while y >= MIN_Y {
        let bottom = (y >> SHIFT) << SHIFT;
        if !edited(y >> SHIFT) {
            if seed_top < bottom {
                y = bottom - 1;
                continue;
            }
            if seed_top <= y {
                return seed_top;
            }
        }
        if let Some(found) = (bottom..=y).rev().find(|&voxel| is(voxel)) {
            return found;
        }
        y = bottom - 1;
    }
    NO_TOP
}

/// The persistent part of an edited slot. The position index and hash follow from these fields.
#[derive(Clone)]
pub struct SavedChunk {
    pub pos: ChunkPos,
    pub version: u32,
    pub blocks: Box<Blocks>,
}

impl SavedChunk {
    pub fn empty() -> Self {
        Self { pos: ChunkPos::new(0, 0, 0), version: 0, blocks: air() }
    }

    pub const BYTES: usize = size_of::<Self>() + size_of::<Blocks>();
}

/// What a capture did to the image: the slots in use, and of them the ones it copied, which are
/// those edited since the capture before. A cut with every slot refreshed is the dearest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Captured {
    pub used: usize,
    pub refreshed: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RestoreError {
    InvalidPosition,
    DuplicatePosition,
    ZeroVersion,
    UnknownBlock,
    /// A voxel no world of this palette and this ground may have (`Voxel::legal`).
    IllegalWord,
    StoreFull,
}

struct Edited {
    pos: ChunkPos,
    dirty: bool,
    version: u32,
    hash: u64,
    blocks: Box<Blocks>,
}

pub struct ChunkStore {
    terrain_seed: u64,
    worldgen: MorkWorldgen,
    /// The squares of the server's table: on faceted worlds only, adding no heap allocation elsewhere.
    table_squares: Option<TableSquares>,
    /// The palette, which says what may be in the world (`Voxel::legal`).
    table: MorkBlockTable,
    /// Where each edited chunk is in `chunks`.
    index: PosTable<u32>,
    /// Columns holding at least one edited chunk, so horizontal proximity checks probe only nearby
    /// columns when many chunks are edited.
    columns: PosTable<()>,
    /// A buffer for each chunk the store may hold; the first `used` hold one.
    chunks: Box<[Edited]>,
    used: usize,
}

impl ChunkStore {
    /// A store with room for `capacity` edited chunks, all allocated now, of the world `worldgen`
    /// makes from `terrain_seed` out of `table`'s palette.
    pub fn new(terrain_seed: u64, worldgen: MorkWorldgen, table: &MorkBlockTable, capacity: usize) -> Self {
        Self {
            terrain_seed,
            worldgen,
            table_squares: None,
            table: *table,
            index: PosTable::new(capacity),
            columns: PosTable::new(capacity),
            chunks: (0..capacity)
                .map(|_| Edited { pos: ChunkPos::new(0, 0, 0), dirty: false, version: 0, hash: 0, blocks: air() })
                .collect(),
            used: 0,
        }
    }

    /// Gives the store the squares of a table of `capacity` slots, which it reads from now on. The thread that
    /// owns the table says which are there ([`Self::table_squares_mut`]).
    pub fn attach_table(&mut self, slots: Arc<SquareSlots<'static>>, map: Arc<Map>, capacity: usize) {
        self.table_squares = Some(TableSquares::new(slots, map, self.terrain_seed, capacity));
    }

    pub fn table_squares(&self) -> Option<&TableSquares> {
        self.table_squares.as_ref()
    }

    pub fn table_squares_mut(&mut self) -> Option<&mut TableSquares> {
        self.table_squares.as_mut()
    }

    /// Whether `square` can be read now. A store without a table is of the old ground, which needs none.
    pub fn square_there(&self, square: Square) -> bool {
        self.table_squares.as_ref().is_none_or(|table| table.is_there(square))
    }

    /// [`Self::square_there`] for one who is to change something: a square that is not there is counted as a
    /// fault ([`TableSquares::require`]).
    #[must_use]
    #[track_caller]
    pub fn require_square(&self, square: Square) -> bool {
        self.table_squares.as_ref().is_none_or(|table| table.require(square))
    }

    /// `f` of the map, `square` and the seed, from the table, where the square must be there
    /// ([`TableSquares::read`]). `None` without a table.
    pub fn with_square<R>(&self, square: Square, f: impl FnOnce(&Map, SquareView<'_>, u64) -> R) -> Option<R> {
        self.table_squares.as_ref()?.read(square, f)
    }

    /// Whether this is a store of new ground: one that reads its squares from a table.
    pub fn on_new_ground(&self) -> bool {
        self.table_squares.is_some()
    }

    /// The bytes a store of `capacity` edited chunks allocates.
    pub const fn bytes(capacity: usize) -> usize {
        PosTable::<u32>::bytes(capacity)
            + PosTable::<()>::bytes(capacity)
            + capacity * (size_of::<Edited>() + size_of::<Blocks>())
    }

    /// What the sliver at `v` is of whose owner does not say ([`generated_sliver_block`]): the world's surface where
    /// there is no map, and `None` while the map square is not built. The ground of a chunk comes from its square, so
    /// for a sliver of a chunk that is held it is.
    pub fn sliver_block(&self, v: VoxelPos, held: &HeldSides<'_>) -> Option<MorkBlockId> {
        if !self.on_new_ground() {
            return Some(self.worldgen.surface);
        }
        self.with_square(square_of_voxel(v.x, v.z), |map, built, seed| {
            generated_sliver_block(&self.worldgen, map, built, seed, v, held)
        })
    }

    pub fn terrain_seed(&self) -> u64 {
        self.terrain_seed
    }

    pub fn worldgen(&self) -> &MorkWorldgen {
        &self.worldgen
    }

    pub fn edited_chunks(&self) -> usize {
        self.used
    }

    /// Maximum number of edited chunks this store can hold.
    pub fn capacity(&self) -> usize {
        self.chunks.len()
    }

    /// Whether an edit may write `voxel` in this world.
    pub fn allows(&self, voxel: Voxel) -> Result<(), EditError> {
        if !self.table.knows(voxel.block()) {
            Err(EditError::UnknownBlock)
        } else if !voxel.legal(&self.table, self.worldgen.is_faceted()) {
            Err(EditError::IllegalWord)
        } else {
            Ok(())
        }
    }

    /// Refresh the one reusable image in store order. Slots never move. After transfer, edits
    /// mark the next cut even if the worker has not finished writing this one.
    pub fn capture(&mut self, image: &mut [SavedChunk]) -> Captured {
        let slots = &mut image[..self.used];
        let mut refreshed = 0;
        for (chunk, saved) in self.chunks.iter_mut().zip(slots) {
            if chunk.dirty {
                saved.pos = chunk.pos;
                saved.version = chunk.version;
                saved.blocks.copy_from_slice(&*chunk.blocks);
                chunk.dirty = false;
                refreshed += 1;
            }
        }
        Captured { used: self.used, refreshed }
    }

    /// Append in image order at startup. The image already holds this slot, so it starts clean.
    pub fn restore(&mut self, saved: &SavedChunk) -> Result<(), RestoreError> {
        if !saved.pos.in_world() {
            return Err(RestoreError::InvalidPosition);
        }
        if self.index.get(saved.pos).is_some() {
            return Err(RestoreError::DuplicatePosition);
        }
        if saved.version == 0 {
            return Err(RestoreError::ZeroVersion);
        }
        if !all_legal(&saved.blocks[..], &self.table, self.worldgen.is_faceted()) {
            let known = saved.blocks.iter().all(|voxel| self.table.knows(voxel.block()));
            return Err(if known { RestoreError::IllegalWord } else { RestoreError::UnknownBlock });
        }
        let chunk = self.chunks.get_mut(self.used).ok_or(RestoreError::StoreFull)?;
        let slot = u32::try_from(self.used).map_err(|_| RestoreError::StoreFull)?;
        self.index.insert(saved.pos, slot).map_err(|_| RestoreError::StoreFull)?;
        self.columns.insert(saved.pos.column().key(), ()).expect("edited columns never exceed edited chunks");
        chunk.pos = saved.pos;
        chunk.version = saved.version;
        chunk.blocks.copy_from_slice(&*saved.blocks);
        chunk.hash = chunk_hash(chunk.blocks.iter().copied());
        self.used += 1;
        Ok(())
    }

    /// `restore`, marking the slot dirty so a subsequent `capture` writes it to disk.
    #[cfg(feature = "test-hooks")]
    pub fn restore_dirty(&mut self, saved: &SavedChunk) -> Result<(), RestoreError> {
        self.restore(saved)?;
        self.chunks[self.used - 1].dirty = true;
        Ok(())
    }

    fn edited(&self, pos: ChunkPos) -> Option<&Edited> {
        self.index.get(pos).map(|at| &self.chunks[at as usize])
    }

    /// Whether at least one chunk in `column` has been edited (chunks never leave the store once
    /// edited, so this holds permanently once any voxel in the column is modified).
    pub fn has_edited_column(&self, column: ColumnPos) -> bool {
        self.columns.get(column.key()).is_some()
    }

    /// The state of `pos` when it has been edited; `None` when it is the terrain seed's own.
    pub fn edited_state(&self, pos: ChunkPos) -> Option<ChunkState> {
        self.edited(pos).map(|chunk| ChunkState { version: chunk.version, hash: chunk.hash })
    }

    /// The voxel at `at` where its chunk has been edited; `None` where the chunk is the terrain seed's own.
    pub fn edited_voxel(&self, at: VoxelPos) -> Option<Voxel> {
        self.edited(at.chunk()).map(|chunk| chunk.blocks[at.index()])
    }

    /// The voxel at `at` as the world has it now, edits included.
    pub fn voxel(&self, at: VoxelPos) -> Voxel {
        self.edited_voxel(at).unwrap_or_else(|| self.seeded(at))
    }

    /// The voxel at `at` as the terrain seed makes it, or `None` when a faceted world's map square
    /// is not there.
    fn seeded_if_ready(&self, at: VoxelPos) -> Option<Voxel> {
        if self.worldgen.is_faceted() {
            let sq = square_of_voxel(at.x, at.z);
            return self.with_square(sq, |map, built, seed| map_voxel_at(&self.worldgen, map, built, seed, at));
        }
        Some(
            Voxel::bare(block_at(&self.worldgen, self.terrain_seed, at)).expect("worldgen places the palette's blocks"),
        )
    }

    /// The voxel at `at` as the terrain seed makes it.
    fn seeded(&self, at: VoxelPos) -> Voxel {
        // A read of the table that finds no square has been counted as a fault, and is not taken for air.
        let fault =
            || self.table_squares.as_ref().map(|_| Voxel::bare(self.worldgen.surface).expect("the palette's block"));
        self.seeded_if_ready(at).or_else(fault).unwrap_or_default()
    }

    /// The topmost voxel of the voxel column below `at` whose block `is` holds, as the world has it,
    /// edits included; `NO_TOP` where there is none.
    pub fn topmost_below(&self, at: VoxelPos, is: impl Fn(MorkBlockId) -> bool) -> i32 {
        self.topmost_below_seeded(at, self.seed_top(at.x, at.z, &is), is)
    }

    /// The topmost voxel of the terrain seed's voxel column (`x`, `z`) whose block `is` holds, edits
    /// left out: what `topmost_below_seeded` takes, so that a caller searching one column again and
    /// again finds it once.
    pub fn seed_top(&self, x: i32, z: i32, is: impl Fn(MorkBlockId) -> bool) -> i32 {
        if self.worldgen.is_faceted() {
            let sq = square_of_voxel(x, z);
            return self
                .with_square(sq, |map, built, seed| map_column_top(&self.worldgen, map, built, seed, x, z, is))
                .unwrap_or(NO_TOP);
        }
        column_top(&self.worldgen, self.terrain_seed, x, z, is)
    }

    /// On a faceted world, the land of the voxel column (`x`, `z`) that a body may be set on, never a
    /// roof ([`map_land_top`]), edits left out. `NO_TOP` where there is none, as at a chimney. Read as
    /// [`Self::with_square`] reads, `NO_TOP` where that finds no square too: who has a table asks [`Self::square_there`] first.
    pub fn land_top(&self, x: i32, z: i32, is: impl Fn(MorkBlockId) -> bool) -> i32 {
        debug_assert!(self.worldgen.is_faceted(), "land_top is asked of a faceted world only");
        let sq = square_of_voxel(x, z);
        self.with_square(sq, |map, built, seed| map_land_top(&self.worldgen, map, built, seed, [x, z], is))
            .unwrap_or(NO_TOP)
    }

    /// The highest [`Self::land_top`] of the voxel columns `low..=high`, each `[x, z]`, or `None` where one of them
    /// has none. Asked a range at a time, the ground under a cell is worked out once and not for each of its columns.
    pub fn land_top_over(&self, low: [i32; 2], high: [i32; 2], is: impl Fn(MorkBlockId) -> bool) -> Option<i32> {
        debug_assert!(self.worldgen.is_faceted(), "land_top_over is asked of a faceted world only");
        let mut corners = land::Corners::default();
        cell_parts(low, high).try_fold(NO_TOP, |highest, part| {
            // A square's side is a cell's side, so the cell's columns are of one square.
            let sq = square_of_voxel(part[0][0], part[0][1]);
            let top = self.with_square(sq, |map, built, seed| {
                // Ground of which every block will do is asked only how high it is.
                let any = is(self.worldgen.rock) && map.ground_blocks().all(&is);
                let open = any.then(|| land::open_land_top(map, built, seed, part, &mut corners)).flatten();
                open.or_else(|| map_cell_land_top(&self.worldgen, map, built, seed, part, &is))
            });
            top.flatten().map(|top| highest.max(top))
        })
    }

    /// `topmost_below`, given the column's `seed_top` for the same `is`.
    pub fn topmost_below_seeded(&self, at: VoxelPos, seed_top: i32, is: impl Fn(MorkBlockId) -> bool) -> i32 {
        let column = at.chunk().column();
        topmost_below(
            at.y,
            seed_top,
            |chunk_y| self.edited(ChunkPos::new(column.x, chunk_y, column.z)).is_some(),
            |y| is(self.voxel(VoxelPos::new(at.x, y, at.z)).block()),
        )
    }

    /// The edited chunks of `column`, highest `y` first, with their `chunk_y` and blocks.
    pub(crate) fn edited_in_column<'a>(&'a self, column: ColumnPos, out: &mut Vec<(i32, &'a Blocks)>) {
        out.clear();
        let layers = usize::try_from(MAX_CHUNK_Y - MIN_CHUNK_Y).expect("positive world height");
        if self.used <= layers {
            for chunk in &self.chunks[..self.used] {
                if chunk.pos.column() == column {
                    out.push((chunk.pos.y, &chunk.blocks));
                }
            }
            out.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
        } else {
            for chunk_y in (MIN_CHUNK_Y..MAX_CHUNK_Y).rev() {
                if let Some(chunk) = self.edited(ChunkPos::new(column.x, chunk_y, column.z)) {
                    out.push((chunk_y, &chunk.blocks));
                }
            }
        }
    }

    /// Whether any edited chunk lies within `margin_m` metres horizontally (Chebyshev distance to
    /// the chunk's horizontal footprint, inclusive) of `position`, regardless of height. A margin
    /// of 0 disables the rule and always answers `false`.
    pub fn has_edited_chunk_within(&self, position: &MorkPosition, margin_m: u32) -> bool {
        if margin_m == 0 || self.used == 0 {
            return false;
        }
        let edge = CHUNK_EDGE_METRES;
        #[allow(clippy::cast_possible_wrap, reason = "margin_m / 8 fits i32")]
        let whole_chunks = (margin_m / edge) as i32;
        let rem = margin_m % edge;
        #[allow(clippy::cast_precision_loss, reason = "remainder in 0..8 is exact in f32")]
        let low_cut = rem as f32;
        #[allow(clippy::cast_precision_loss, reason = "edge - remainder in 1..=8 is exact in f32")]
        let high_cut = (edge - rem) as f32;
        let axis_bounds = |chunk: i32, offset: f32| {
            // Distance to chunk `c < chunk` is `(chunk - c - 1) * edge + offset <= whole_chunks * edge + rem`.
            let min = if offset <= low_cut { chunk - whole_chunks - 1 } else { chunk - whole_chunks };
            // Distance to chunk `c > chunk`: `(c - chunk - 1) * edge + (edge - offset) <= whole_chunks * edge + rem`.
            let max = if offset < high_cut { chunk + whole_chunks } else { chunk + whole_chunks + 1 };
            (min, max)
        };
        let (west, east) = axis_bounds(position.chunk[0], position.offset[0]);
        let (north, south) = axis_bounds(position.chunk[2], position.offset[2]);
        let span_x = usize::try_from(i64::from(east) - i64::from(west) + 1).unwrap_or(usize::MAX);
        let span_z = usize::try_from(i64::from(south) - i64::from(north) + 1).unwrap_or(usize::MAX);
        if span_x.saturating_mul(span_z) <= self.used {
            for cz in north..=south {
                for cx in west..=east {
                    if self.columns.get(ColumnPos::new(cx, cz).key()).is_some() {
                        return true;
                    }
                }
            }
            false
        } else {
            self.chunks[..self.used]
                .iter()
                .any(|chunk| (west..=east).contains(&chunk.pos.x) && (north..=south).contains(&chunk.pos.z))
        }
    }

    /// The voxels of the chunk `pos` where it has been edited.
    pub fn edited_blocks(&self, pos: ChunkPos) -> Option<&Blocks> {
        self.edited(pos).map(|chunk| &*chunk.blocks)
    }

    /// Copies the edited chunk `pos` into `out`, and says which state that is: the copy a worker
    /// encodes while the sim goes on editing the chunk.
    pub fn copy_edited(&self, pos: ChunkPos, out: &mut Blocks) -> Option<ChunkState> {
        let chunk = self.edited(pos)?;
        out.copy_from_slice(&*chunk.blocks);
        Some(ChunkState { version: chunk.version, hash: chunk.hash })
    }

    /// Sets the voxel's block and mode. `Ok(None)` when it already holds both: nothing changed, so
    /// no version was spent and nobody needs telling. The first edit of a chunk has `unedited` fill
    /// the store's buffer with the chunk as the terrain seed makes it, which the caller copies from
    /// where it holds the chunk already or generates, so that no allocation is made here.
    pub fn edit(
        &mut self,
        at: VoxelPos,
        block: MorkBlockId,
        mode: RampMode,
        unedited: impl FnOnce(&mut Blocks),
    ) -> Result<Option<EditEvent>, EditError> {
        let pos = at.chunk();
        if !pos.in_world() {
            return Err(EditError::OutOfWorld);
        }
        if !self.table.knows(block) {
            return Err(EditError::UnknownBlock);
        }
        // A palette's ids all have a word, so what `new` can still refuse is the run.
        let voxel = Voxel::new(block, mode).ok_or(EditError::BadRun)?;
        self.allows(voxel)?;
        let index = at.index();
        // A chunk joins the edited ones only when an edit changes it, so a no-op takes no buffer.
        let slot = if let Some(slot) = self.index.get(pos) {
            slot as usize
        } else {
            if self.seeded_if_ready(at) == Some(voxel) {
                return Ok(None);
            }
            let slot = self.used;
            let buffer = self.chunks.get_mut(slot).ok_or(EditError::StoreFull)?;
            unedited(&mut buffer.blocks);
            if buffer.blocks[index] == voxel {
                return Ok(None);
            }
            buffer.pos = pos;
            let tabled = u32::try_from(slot).map_err(|_| EditError::StoreFull)?;
            self.index.insert(pos, tabled).map_err(|_| EditError::StoreFull)?;
            self.columns.insert(pos.column().key(), ()).expect("edited columns never exceed edited chunks");
            self.used += 1;
            slot
        };
        let chunk = &mut self.chunks[slot];
        if chunk.blocks[index] == voxel {
            return Ok(None);
        }
        chunk.version = chunk.version.checked_add(1).ok_or(EditError::VersionExhausted)?;
        chunk.blocks[index] = voxel;
        chunk.dirty = true;
        chunk.hash = chunk_hash(chunk.blocks.iter().copied());
        let index = u16::try_from(index).expect("a chunk has fewer than 65536 voxels");
        Ok(Some(EditEvent { pos, version: chunk.version, index, voxel, hash: chunk.hash }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::tests_support::{illegal_words, shaped_blocks, test_block, test_shared};
    use crate::world::block::AIR;
    use crate::world::block::Facing;
    use crate::world::codec;

    const SEED: u64 = 9;

    fn worldgen() -> MorkWorldgen {
        test_shared().worldgen()
    }

    fn kinds() -> u32 {
        test_shared().table().kinds
    }

    fn store(capacity: usize) -> ChunkStore {
        ChunkStore::new(SEED, worldgen(), &test_shared().table(), capacity)
    }

    fn bare(block: MorkBlockId) -> Voxel {
        Voxel::bare(block).expect("a palette's ids all have a word")
    }

    /// A block that differs from what the seed makes at `at`.
    fn changing(at: VoxelPos) -> MorkBlockId {
        let stone = test_block("stone");
        if block_at(&worldgen(), SEED, at) == stone { AIR } else { stone }
    }

    fn set(
        store: &mut ChunkStore,
        at: VoxelPos,
        block: MorkBlockId,
        mode: RampMode,
    ) -> Result<Option<EditEvent>, EditError> {
        store.edit(at, block, mode, |blocks| Generator::new().generate_chunk(&worldgen(), SEED, at.chunk(), blocks))
    }

    fn edit(store: &mut ChunkStore, at: VoxelPos, block: MorkBlockId) -> Result<Option<EditEvent>, EditError> {
        set(store, at, block, RampMode::Default)
    }

    fn marked(block: MorkBlockId, mode: RampMode) -> Voxel {
        Voxel::new(block, mode).expect("it fits")
    }

    #[test]
    fn an_unknown_block_is_refused_before_anything_is_written() {
        let mut store = store(1);
        let at = VoxelPos::new(0, 0, 0);
        let past = MorkBlockId::try_from(kinds()).expect("small");
        // 0x0801 packed as it stands would read as block 1 with a mark on it.
        for block in [past, 0x0801] {
            assert_eq!(set(&mut store, at, block, RampMode::Default), Err(EditError::UnknownBlock), "id {block:#06x}");
        }
        for run in [0, 16] {
            assert_eq!(set(&mut store, at, changing(at), RampMode::On(run)), Err(EditError::BadRun), "run {run}");
        }
        // The block is what is said of an edit that is wrong in both.
        assert_eq!(set(&mut store, at, past, RampMode::On(0)), Err(EditError::UnknownBlock));
        assert_eq!((store.edited_chunks(), store.edited_state(at.chunk())), (0, None));
    }

    #[test]
    fn no_edit_and_no_save_brings_a_word_the_ground_cannot_hold() {
        let (table, [slant, ..]) = shaped_blocks();
        let at = VoxelPos::new(3, 4, 5);
        for faceted in [false, true] {
            let ground = MorkWorldgen { faceted: faceted.into(), ..worldgen() };
            let mut store = ChunkStore::new(SEED, ground, &table, 2);
            let mut saved = SavedChunk::empty();
            saved.version = 1;
            for word in illegal_words(faceted) {
                let edited = store.edit(at, word.block(), word.mode(), |_| panic!("refused before the chunk is made"));
                assert_eq!(edited, Err(EditError::IllegalWord), "{word:?} faceted {faceted}");
                for index in [0, at.index(), VOLUME - 1] {
                    saved.blocks[index] = word;
                    let restored = store.restore(&saved);
                    assert_eq!(restored, Err(RestoreError::IllegalWord), "{word:?} at {index}, faceted {faceted}");
                    saved.blocks[index] = Voxel::CLEARED;
                }
            }
            assert_eq!((store.edited_chunks(), store.edited_state(at.chunk())), (0, None));
            let turned = marked(slant, RampMode::Faced(Facing::of_turns(1).expect("a quarter turn")));
            saved.blocks[at.index()] = turned;
            assert_eq!(store.restore(&saved).is_ok(), faceted, "a slant that lies as it says");
            assert_eq!(store.allows(turned).is_ok(), faceted);
        }
    }

    #[test]
    fn a_mode_alone_is_an_edit_and_the_same_again_is_none() {
        let mut store = store(1);
        let at = VoxelPos::new(3, 4, 5);
        let block = changing(at);
        edit(&mut store, at, block).expect("room").expect("a change");
        for (version, mode) in [(2, RampMode::Off), (3, RampMode::On(3)), (4, RampMode::Default)] {
            let event = set(&mut store, at, block, mode).expect("room").expect("a change");
            assert_eq!((event.version, event.voxel), (version, marked(block, mode)));
            assert_eq!(store.voxel(at), marked(block, mode));
            assert_eq!(set(&mut store, at, block, mode), Ok(None));
            assert_eq!(store.edited_state(at.chunk()), Some(ChunkState { version, hash: event.hash }));
        }
    }

    #[test]
    fn a_mode_set_on_untouched_ground_takes_a_place_and_changes_the_hash() {
        let mut store = store(1);
        let at = VoxelPos::new(3, 4, 5);
        let block = block_at(&worldgen(), SEED, at);
        let before = generated_state(&worldgen(), SEED, at.chunk());
        let event = set(&mut store, at, block, RampMode::Off).expect("room").expect("a change");
        assert_eq!(store.edited_chunks(), 1);
        assert_ne!(event.hash, before.hash);
        assert_eq!(store.edited_state(at.chunk()), Some(ChunkState { version: 1, hash: event.hash }));
        assert_eq!(store.voxel(at), marked(block, RampMode::Off));
    }

    #[test]
    fn an_edit_of_block_and_mode_is_one_version() {
        let mut store = store(1);
        let at = VoxelPos::new(3, 4, 5);
        let mut expected = generated_chunk(&worldgen(), SEED, at.chunk());
        let other = changing(at);
        for (version, block, mode) in [(1, other, RampMode::On(5)), (2, block_at(&worldgen(), SEED, at), RampMode::Off)]
        {
            let event = set(&mut store, at, block, mode).expect("room").expect("a change");
            expected[at.index()] = marked(block, mode);
            assert_eq!((event.version, event.voxel), (version, marked(block, mode)));
            assert_eq!(event.hash, chunk_hash(expected.iter().copied()));
        }
    }

    #[test]
    fn a_first_edit_starts_from_the_copy_it_is_given_and_a_later_one_asks_for_none() {
        let mut store = store(2);
        let at = VoxelPos::new(3, 4, 5);
        let held = generated_chunk(&worldgen(), SEED, at.chunk());
        let event = store
            .edit(at, changing(at), RampMode::Default, |blocks| blocks.copy_from_slice(&*held))
            .expect("room")
            .expect("a change");
        let mut copy = air();
        store.copy_edited(at.chunk(), &mut copy);
        let mut expected = held.clone();
        expected[at.index()] = bare(changing(at));
        assert_eq!(*copy, *expected);
        assert_eq!(event.hash, chunk_hash(expected.iter().copied()));
        let next = VoxelPos::new(4, 4, 5);
        let in_store = |_: &mut Blocks| panic!("the chunk is in the store");
        let again = store.edit(next, changing(next), RampMode::Default, in_store).expect("room");
        assert_eq!(again.map(|event| event.version), Some(2));
    }

    #[test]
    fn capture_refreshes_only_changes_and_exhaustion_is_clean() {
        let mut store = store(2);
        let mut image = [SavedChunk::empty(), SavedChunk::empty()];
        let at = VoxelPos::new(0, 0, 0);
        image[0].version = u32::MAX;
        store.restore(&image[0]).expect("last version loads");
        assert_eq!(store.restore(&image[0]), Err(RestoreError::DuplicatePosition));
        let before = store.edited_state(at.chunk());
        assert_eq!(edit(&mut store, at, AIR), Ok(None));
        assert_eq!(edit(&mut store, at, test_block("stone")), Err(EditError::VersionExhausted));
        assert_eq!(store.voxel(at), bare(AIR));
        assert_eq!(store.edited_state(at.chunk()), before);
        let other = VoxelPos::new(-1, 0, 0);
        edit(&mut store, other, changing(other)).expect("second slot");
        image[0].version = 0; // A sentinel: capture must leave clean slots alone.
        assert_eq!(store.capture(&mut image), Captured { used: 2, refreshed: 1 });
        assert_eq!(image[0].version, 0);
        assert_eq!(image[1].version, 1);
        image[1].version = 0;
        assert_eq!(store.capture(&mut image), Captured { used: 2, refreshed: 0 });
        assert_eq!(image[1].version, 0);
    }

    #[test]
    fn untouched_chunks_are_not_stored_and_are_version_zero() {
        let store = store(2);
        let pos = ChunkPos::new(1, 0, 1);
        assert_eq!(store.edited_state(pos), None);
        assert_eq!(generated_state(&worldgen(), SEED, pos).version, 0);
        assert_eq!(store.edited_chunks(), 0);
    }

    #[test]
    fn an_edit_versions_the_chunk_and_changes_its_hash() {
        let mut store = store(2);
        let at = VoxelPos::new(3, 4, 5);
        let before = generated_state(&worldgen(), SEED, at.chunk());
        let event = edit(&mut store, at, changing(at)).expect("in the world").expect("a change");
        assert_eq!((event.pos, event.version), (at.chunk(), 1));
        assert_ne!(event.hash, before.hash);
        assert_eq!(store.edited_state(at.chunk()), Some(ChunkState { version: 1, hash: event.hash }));
    }

    #[test]
    fn setting_what_is_already_there_spends_no_version_and_no_buffer() {
        let mut store = store(1);
        let at = VoxelPos::new(0, 0, 0);
        assert_eq!(edit(&mut store, at, block_at(&worldgen(), SEED, at)), Ok(None));
        assert_eq!(store.edited_state(at.chunk()), None);
        assert_eq!(store.edited_chunks(), 0);
        // The only buffer is still there for an edit that does change something.
        assert!(edit(&mut store, at, changing(at)).expect("room for it").is_some());
        assert_eq!(edit(&mut store, at, changing(at)), Ok(None));
    }

    #[test]
    fn an_edited_chunk_copies_out_as_the_state_it_reports() {
        let mut store = store(2);
        let at = VoxelPos::new(-1, -1, -1);
        let block = changing(at);
        let event = edit(&mut store, at, block).expect("in the world").expect("a change");
        let mut copy = air();
        let state = store.copy_edited(at.chunk(), &mut copy).expect("edited");
        assert_eq!(state, ChunkState { version: event.version, hash: event.hash });
        let mut bytes = Vec::new();
        codec::encode(&copy, &mut bytes);
        let mut decoded = air();
        codec::decode(&bytes, kinds(), &mut decoded).expect("decodes");
        assert_eq!(chunk_hash(decoded.iter().copied()), state.hash);
        assert_eq!(decoded[at.index()], bare(block));
    }

    #[test]
    fn edits_outside_the_world_or_the_palette_or_the_store_are_refused() {
        let mut store = store(1);
        let top = VoxelPos::new(0, super::super::coords::MAX_Y, 0);
        assert_eq!(edit(&mut store, top, test_block("stone")), Err(EditError::OutOfWorld));
        let origin = VoxelPos::new(0, 0, 0);
        assert_eq!(
            edit(&mut store, origin, MorkBlockId::try_from(kinds()).expect("small")),
            Err(EditError::UnknownBlock)
        );
        let at = |x| VoxelPos::new(x * 16, 0, 0);
        assert!(edit(&mut store, at(0), changing(at(0))).is_ok());
        assert_eq!(edit(&mut store, at(1), changing(at(1))), Err(EditError::StoreFull));
        assert_eq!(edit(&mut store, at(1), block_at(&worldgen(), SEED, at(1))), Ok(None), "a no-op needs no room");
    }

    /// The voxel reads `topmost_below` takes for a roof at `roof`, over ground at `ground` with the
    /// roof's own chunk the only one edited, and what it found.
    fn reads_for_a_roof(roof: i32, ground: i32) -> (usize, i32) {
        let mut reads = 0;
        let found = topmost_below(
            roof,
            ground,
            |chunk_y| chunk_y == roof >> SHIFT,
            |_| {
                reads += 1;
                false
            },
        );
        (reads, found)
    }

    #[test]
    fn removing_a_roof_costs_what_is_edited_under_it_not_its_height() {
        let ground = 30;
        let roof = ground + 40;
        let (low, found) = reads_for_a_roof(roof, ground);
        assert_eq!(found, ground, "the ground is the next voxel down");
        // The same place in a chunk, a thousand voxels higher.
        let (high, _) = reads_for_a_roof(roof + 1024, ground);
        assert_eq!(high, low, "a roof far above reads as many voxels as one near");
        assert!(high <= 1 << SHIFT, "only the roof's own chunk is read");
    }

    #[test]
    fn edited_chunk_proximity_matches_exact_horizontal_distance_on_both_paths() {
        // One edited chunk at (0, 3, 0) spanning x in [0, 8], z in [0, 8], elevated in y.
        let mut small = store(4);
        let at = VoxelPos::new(2, 48, 3);
        edit(&mut small, at, changing(at)).expect("room").expect("a change");

        let pos = |x: f64, z: f64| MorkPosition::at_metres([x, 0.0, z]).expect("in world");

        // Margin 0 disables the check even directly inside the edited column.
        assert!(!small.has_edited_chunk_within(&pos(2.0, 3.0), 0));

        // 16 m margin around [0, 8] x [0, 8] includes [-16, 24] x [-16, 24] inclusively.
        for (x, z, expected) in [
            (2.0, 3.0, true),
            (23.0, 4.0, true),    // 15 m east
            (24.0, 4.0, true),    // 16 m east (exact edge)
            (24.01, 4.0, false),  // just beyond 16 m east
            (25.0, 4.0, false),   // 17 m east
            (-15.0, 4.0, true),   // 15 m west
            (-16.0, 4.0, true),   // 16 m west (exact edge)
            (-16.01, 4.0, false), // just beyond 16 m west
            (4.0, 24.0, true),    // 16 m south
            (4.0, 25.0, false),   // 17 m south
            (4.0, -16.0, true),   // 16 m north
            (4.0, -17.0, false),  // 17 m north
            (24.0, -16.0, true),  // corner at exact Chebyshev 16 m
            (25.0, -16.0, false), // corner at Chebyshev 17 m
        ] {
            assert_eq!(small.has_edited_chunk_within(&pos(x, z), 16), expected, "at ({x}, {z})");
        }

        // Non-chunk-multiple margin (10 m around [0, 8] -> [-10, 18]).
        for (x, expected) in [(18.0, true), (18.01, false), (-10.0, true), (-10.01, false)] {
            assert_eq!(small.has_edited_chunk_within(&pos(x, 4.0), 10), expected, "margin 10 at x={x}");
        }

        // Populate > 36 edited chunks so the column-table probe path is taken and verify exact agreement.
        let mut many = store(64);
        edit(&mut many, at, changing(at)).expect("room").expect("a change");
        for i in 1..45 {
            let far = VoxelPos::new(10_000 + i * 16, 0, 0);
            edit(&mut many, far, changing(far)).expect("room").expect("a change");
        }
        assert!(many.edited_chunks() >= 45);
        for (x, z, expected) in
            [(23.0, 4.0, true), (24.0, 4.0, true), (25.0, 4.0, false), (-16.0, 4.0, true), (-17.0, 4.0, false)]
        {
            assert_eq!(many.has_edited_chunk_within(&pos(x, z), 16), expected, "probed at ({x}, {z})");
        }
    }
}
