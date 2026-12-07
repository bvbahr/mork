//! The skylight authority (D-DN5S2O3ILYK6OQWP): the height of the topmost opaque voxel of every
//! voxel column, which sky light starts from, kept by the server and replicated as versioned state
//! (D-X64KZJS6PXJEYSZI). A roof far above every chunk a client holds still darkens it, because the
//! height of its column reaches the client whatever the client's view reaches vertically.
//!
//! The terrain seed's own heights are derived on both sides and never sent. What the server keeps
//! is the edits' effect on them: for each chunk column an edit changed, the heights of its voxel
//! columns where they are not the seed's. A column's version rises with each height that changes,
//! and its hash covers the whole record, so a client that applied a change can tell whether it
//! holds the same column.

use super::block::{MorkBlockId, MorkBlockTable};
use super::coords::{AREA, ChunkPos, ColumnPos, MAX_Y, MIN_Y, SHIFT, VoxelPos};
use super::hash::{OFFSET_BASIS, fnv1a_step};
use super::light::NO_TOP;
use super::store::{ChunkState, ChunkStore};
use super::table::PosTable;
use super::worldgen::{MorkWorldgen, column_top};

/// What a chunk column is at a moment, as a chunk is: how many times its heights changed, and the
/// hash of what the edits made of them.
pub type ColumnState = ChunkState;

/// The state of a column no edit has changed the heights of: the seed's own.
pub const UNTOUCHED: ColumnState = ColumnState { version: 0, hash: 0 };

/// What the edits made of the heights of one chunk column's voxel columns, by `column_index`.
pub type Heights = [i32; AREA];

/// A voxel column whose height is the seed's.
pub const SEEDED: i32 = i32::MIN;

const _: () = assert!(AREA <= 1 << 8, "a change names its voxel column in eight bits");
const _: () = assert!(NO_TOP >= i16::MIN as i32 && MAX_Y <= i16::MAX as i32, "a height is sent in sixteen bits");

/// One height changing, as the fast path tells clients: the version the column moves to, and the
/// hash it has then, so a client that applied it can tell whether it got the same column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnEdit {
    pub column: ColumnPos,
    pub version: u32,
    pub index: u8,
    pub top: i32,
    pub hash: u64,
}

/// The topmost opaque voxel of a voxel column below `from`, where the terrain seed's own is
/// `seed_top`, `edited` says which chunks (by height) differ from the seed's and `opaque` reads a
/// voxel. What no edit touched holds nothing opaque above `seed_top` and holds `seed_top` itself,
/// so a chunk the edits left alone is skipped, or answered, without a voxel read: a roof's removal
/// costs the voxels of the chunks edited under it, not its height above the ground.
fn topmost_below(from: i32, seed_top: i32, edited: impl Fn(i32) -> bool, mut opaque: impl FnMut(i32) -> bool) -> i32 {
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
        if let Some(found) = (bottom..=y).rev().find(|&voxel| opaque(voxel)) {
            return found;
        }
        y = bottom - 1;
    }
    NO_TOP
}

/// The hash of a column's heights, which every digest of it is compared by.
pub fn heights_hash(heights: &Heights) -> u64 {
    heights.iter().flat_map(|top| top.to_le_bytes()).fold(OFFSET_BASIS, fnv1a_step)
}

/// The most bytes the heights of a column take on the wire: a mask of the voxel columns that are
/// not the seed's, and sixteen bits for each of them.
pub const MAX_HEIGHTS_BYTES: usize = AREA / 8 + AREA * size_of::<i16>();

/// Writes the heights as the mask of those the edits changed, then those, for a message to carry.
pub fn encode_heights(heights: &Heights, out: &mut Vec<u8>) {
    let mask = out.len();
    out.resize(mask + AREA / 8, 0);
    for (index, &top) in heights.iter().enumerate().filter(|(_, top)| **top != SEEDED) {
        out[mask + index / 8] |= 1 << (index % 8);
        out.extend_from_slice(&i16::try_from(top).expect("a height is inside the world").to_le_bytes());
    }
}

/// Bytes that are not the heights of a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadHeights;

/// Reads what `encode_heights` wrote; nothing is written to `out` unless all of it is well formed.
pub fn decode_heights(bytes: &[u8], out: &mut Heights) -> Result<(), BadHeights> {
    let (mask, tops) = bytes.split_at_checked(AREA / 8).ok_or(BadHeights)?;
    let changed = mask.iter().map(|byte| byte.count_ones() as usize).sum::<usize>();
    if tops.len() != changed * size_of::<i16>() {
        return Err(BadHeights);
    }
    let mut tops = tops.as_chunks::<{ size_of::<i16>() }>().0.iter().map(|top| i32::from(i16::from_le_bytes(*top)));
    let mut decoded = [SEEDED; AREA];
    for (index, slot) in decoded.iter_mut().enumerate() {
        if mask[index / 8] >> (index % 8) & 1 == 1 {
            *slot = tops.next().filter(|top| (NO_TOP..MAX_Y).contains(top)).ok_or(BadHeights)?;
        }
    }
    *out = decoded;
    Ok(())
}

struct Record {
    column: ColumnPos,
    version: u32,
    hash: u64,
    heights: Box<Heights>,
}

/// The authority's heights, in buffers allocated when the store is made (D-PSG42SGCEEZ762OS). A
/// column holds a record once an edit has changed one of its heights; that edit's chunk is stored,
/// so the store's capacity for edited chunks is room enough for the records. The sim thread's alone.
pub struct SkyStore {
    terrain_seed: u64,
    worldgen: MorkWorldgen,
    table: MorkBlockTable,
    /// Where each column's record is in `records`.
    index: PosTable<u32>,
    /// A record for each column the store may hold; the first `used` hold one.
    records: Box<[Record]>,
    used: usize,
}

impl SkyStore {
    /// A store with room for `capacity` columns, all allocated now.
    pub fn new(terrain_seed: u64, worldgen: MorkWorldgen, table: MorkBlockTable, capacity: usize) -> Self {
        let record = || Record { column: ColumnPos::new(0, 0), version: 0, hash: 0, heights: Box::new([SEEDED; AREA]) };
        Self {
            terrain_seed,
            worldgen,
            table,
            index: PosTable::new(capacity),
            records: (0..capacity).map(|_| record()).collect(),
            used: 0,
        }
    }

    /// The bytes a store of `capacity` columns allocates.
    pub const fn bytes(capacity: usize) -> usize {
        PosTable::<u32>::bytes(capacity) + capacity * (size_of::<Record>() + size_of::<Heights>())
    }

    /// How many columns the edits have changed the heights of.
    pub fn len(&self) -> usize {
        self.used
    }

    pub fn is_empty(&self) -> bool {
        self.used == 0
    }

    /// The `at`th of the columns the edits have changed the heights of, in the order they were first.
    pub fn column_at(&self, at: usize) -> ColumnPos {
        self.records[at].column
    }

    fn record(&self, column: ColumnPos) -> Option<&Record> {
        self.index.get(column.key()).map(|at| &self.records[at as usize])
    }

    pub fn state(&self, column: ColumnPos) -> ColumnState {
        self.record(column).map_or(UNTOUCHED, |record| ColumnState { version: record.version, hash: record.hash })
    }

    /// What the edits made of the column's heights; `None` while they are all the seed's.
    pub fn heights(&self, column: ColumnPos) -> Option<&Heights> {
        self.record(column).map(|record| &*record.heights)
    }

    /// Tells the store a voxel of `world` was set from `old` to `new`, and returns the height
    /// change that made, if it made one. Only a change of what stops light can: a block placed
    /// above the top raises it, and the top removed lowers it to the next one down.
    pub fn edit(&mut self, at: VoxelPos, old: MorkBlockId, new: MorkBlockId, world: &ChunkStore) -> Option<ColumnEdit> {
        let opaque = self.table.opaque(new);
        if self.table.opaque(old) == opaque {
            return None;
        }
        let (column, index) = (at.chunk().column(), at.column_index());
        let slot = self.index.get(column.key()).map(|slot| slot as usize);
        let current = match slot.map(|slot| self.records[slot].heights[index]) {
            Some(top) if top != SEEDED => top,
            _ => column_top(&self.worldgen, self.terrain_seed, at.x, at.z, &self.table),
        };
        let top = if opaque {
            current.max(at.y)
        } else if at.y == current {
            self.top_below(world, at)
        } else {
            current
        };
        if top == current {
            return None;
        }
        let slot = slot.unwrap_or_else(|| self.take(column));
        let record = &mut self.records[slot];
        record.heights[index] = top;
        record.version += 1;
        record.hash = heights_hash(&record.heights);
        let index = u8::try_from(index).expect("a column has at most 256 voxel columns");
        Some(ColumnEdit { column, version: record.version, index, top, hash: record.hash })
    }

    /// The topmost opaque voxel of the voxel column below `at`, as the world has it.
    fn top_below(&self, world: &ChunkStore, at: VoxelPos) -> i32 {
        let (column, x, z) = (at.chunk().column(), at.x, at.z);
        topmost_below(
            at.y,
            column_top(&self.worldgen, self.terrain_seed, x, z, &self.table),
            |chunk_y| world.edited_state(ChunkPos::new(column.x, chunk_y, column.z)).is_some(),
            |y| self.table.opaque(world.block(VoxelPos::new(x, y, z))),
        )
    }

    /// A record for a column that has none.
    fn take(&mut self, column: ColumnPos) -> usize {
        let slot = self.used;
        // A record is made with the seed's heights and is never reused, so it starts as they say.
        let record = self.records.get_mut(slot).expect("every column with a record holds an edited chunk");
        record.column = column;
        let tabled = u32::try_from(slot).expect("the store holds fewer columns than a word counts");
        self.index.insert(column.key(), tabled).expect("a table has room for each record");
        self.used += 1;
        slot
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::tests_support::{test_block, test_world};
    use crate::world::block::AIR;
    use crate::world::worldgen::{Generator, surface_height};

    const SEED: u64 = 9;

    fn worldgen() -> MorkWorldgen {
        test_world().worldgen
    }

    fn heights(tops: &[(usize, i32)]) -> Heights {
        let mut heights = [SEEDED; AREA];
        for &(index, top) in tops {
            heights[index] = top;
        }
        heights
    }

    #[test]
    fn heights_survive_the_wire_and_a_malformed_message_is_refused() {
        let sample = heights(&[(0, NO_TOP), (7, 12), (255, MAX_Y - 1)]);
        let mut bytes = Vec::new();
        encode_heights(&sample, &mut bytes);
        assert_eq!(bytes.len(), AREA / 8 + 3 * 2, "only the changed heights are sent");
        let mut decoded = [0; AREA];
        assert_eq!(decode_heights(&bytes, &mut decoded), Ok(()));
        assert_eq!(decoded, sample);
        bytes.clear();
        encode_heights(&[SEEDED; AREA], &mut bytes);
        assert_eq!(bytes, [0; AREA / 8], "an untouched column is its mask alone");

        let before = decoded;
        for bad in [&bytes[..AREA / 8 - 1], &[1u8; AREA / 8 + 2][..]] {
            assert_eq!(decode_heights(bad, &mut decoded), Err(BadHeights));
        }
        let mut high = vec![0u8; AREA / 8];
        high[0] = 1;
        high.extend_from_slice(&i16::MAX.to_le_bytes());
        assert_eq!(decode_heights(&high, &mut decoded), Err(BadHeights), "a height above the world");
        assert_eq!(decoded, before, "a refused message writes nothing");
    }

    #[test]
    fn the_hash_covers_every_height() {
        assert_ne!(heights_hash(&heights(&[(3, 5)])), heights_hash(&heights(&[(3, 6)])));
        assert_ne!(heights_hash(&heights(&[(3, 5)])), heights_hash(&heights(&[(4, 5)])));
        assert_ne!(heights_hash(&heights(&[])), heights_hash(&heights(&[(0, NO_TOP)])));
    }

    /// The topmost opaque voxel of a voxel column, found voxel by voxel as the world has it.
    fn scanned(world: &ChunkStore, table: &MorkBlockTable, x: i32, z: i32) -> i32 {
        (MIN_Y..MAX_Y).rev().find(|&y| table.opaque(world.block(VoxelPos::new(x, y, z)))).unwrap_or(NO_TOP)
    }

    struct Rig {
        world: ChunkStore,
        sky: SkyStore,
        table: MorkBlockTable,
        generator: Generator,
    }

    impl Rig {
        fn new() -> Self {
            let table = test_world().table();
            Self {
                world: ChunkStore::new(SEED, worldgen(), table.kinds, 16),
                sky: SkyStore::new(SEED, worldgen(), table, 16),
                table,
                generator: Generator::new(),
            }
        }

        fn set(&mut self, at: VoxelPos, block: MorkBlockId) -> Option<ColumnEdit> {
            let old = self.world.block(at);
            let generator = &mut self.generator;
            let unedited = |blocks: &mut _| generator.generate_chunk(&worldgen(), SEED, at.chunk(), blocks);
            self.world.edit(at, block, unedited).expect("the edit is allowed")?;
            self.sky.edit(at, old, block, &self.world)
        }

        /// The height of the voxel column the heights hold, the seed's where they have no say.
        fn top(&self, x: i32, z: i32) -> i32 {
            let at = VoxelPos::new(x, 0, z);
            let held = self.sky.heights(at.chunk().column()).map(|heights| heights[at.column_index()]);
            held.filter(|top| *top != SEEDED).unwrap_or_else(|| column_top(&worldgen(), SEED, x, z, &self.table))
        }
    }

    #[test]
    fn a_roof_raises_a_height_and_taking_it_away_gives_the_ground_back() {
        let mut rig = Rig::new();
        let (x, z) = (5, 6);
        let ground = column_top(&worldgen(), SEED, x, z, &rig.table);
        let column = VoxelPos::new(x, 0, z).chunk().column();
        assert_eq!(rig.sky.state(column), UNTOUCHED);

        let roof = VoxelPos::new(x, ground + 40, z);
        let raised = rig.set(roof, test_block("stone")).expect("a roof raises the height");
        assert_eq!((raised.version, raised.top), (1, roof.y));
        assert_eq!(rig.sky.state(column), ColumnState { version: 1, hash: raised.hash });
        assert_eq!(
            rig.set(VoxelPos::new(x, ground + 20, z), test_block("stone")),
            None,
            "below the top changes nothing"
        );
        assert_eq!(rig.set(VoxelPos::new(x, ground + 50, z), test_block("glass")), None, "glass lets the sky through");

        let lowered = rig.set(roof, AIR).expect("the roof was the top");
        assert_eq!((lowered.version, lowered.top), (2, ground + 20), "the next opaque voxel down");
        let back = rig.set(VoxelPos::new(x, ground + 20, z), AIR).expect("that was the top now");
        assert_eq!(back.top, ground);
        assert_eq!(rig.top(x, z), scanned(&rig.world, &rig.table, x, z));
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
        assert_eq!(found, ground, "the ground is the next opaque voxel down");
        // The same place in a chunk, a thousand voxels higher.
        let (high, _) = reads_for_a_roof(roof + 1024, ground);
        assert_eq!(high, low, "a roof far above reads as many voxels as one near");
        assert!(high <= 1 << SHIFT, "only the roof's own chunk is read");
    }

    #[test]
    fn a_roof_over_a_hollow_finds_the_next_floor_down() {
        let mut rig = Rig::new();
        let (x, z) = (5, 6);
        let ground = column_top(&worldgen(), SEED, x, z, &rig.table);
        let (floor, roof) = (ground + 300, ground + 900);
        rig.set(VoxelPos::new(x, floor, z), test_block("stone"));
        rig.set(VoxelPos::new(x, roof, z), test_block("stone"));
        let lowered = rig.set(VoxelPos::new(x, roof, z), AIR).expect("the roof was the top");
        assert_eq!(lowered.top, floor);
        rig.set(VoxelPos::new(x, floor, z), AIR).expect("the floor was the top");
        assert_eq!(rig.top(x, z), ground);
    }

    #[test]
    fn heights_kept_edit_by_edit_are_the_heights_scanned_from_scratch() {
        let mut rig = Rig::new();
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = |bound: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            i32::try_from(state % bound).expect("a small bound")
        };
        let mut touched = Vec::new();
        for _ in 0..300 {
            let (x, z) = (next(20), next(20));
            let y = surface_height(SEED, x, z) + next(9) - 4;
            let block = [AIR, test_block("stone"), test_block("glass")][next(3) as usize];
            rig.set(VoxelPos::new(x, y, z), block);
            touched.push((x, z));
        }
        assert!(!rig.sky.is_empty(), "no edit changed a height");
        for (x, z) in touched {
            assert_eq!(rig.top(x, z), scanned(&rig.world, &rig.table, x, z), "at {x} {z}");
        }
        for at in 0..rig.sky.len() {
            let column = rig.sky.column_at(at);
            let record = rig.sky.heights(column).expect("a listed column has a record");
            assert_eq!(rig.sky.state(column).hash, heights_hash(record));
        }
    }
}
