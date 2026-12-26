//! The skylight authority (D-DN5S2O3ILYK6OQWP): the height of the topmost opaque voxel of every
//! voxel column, which sky light starts from, kept by the server and replicated as versioned state
//! (D-X64KZJS6PXJEYSZI). A roof far above every chunk a client holds still darkens it, because the
//! height of its column reaches the client however far up its view distance reaches.
//!
//! The terrain seed's own heights are derived on both sides and never sent. What the server keeps
//! is the edits' effect on them: for each chunk column an edit changed, the heights of its voxel
//! columns where they are not the seed's. A column's version rises with each height that changes,
//! and its hash covers the whole record, so a client that applied a change can tell whether it
//! holds the same column.

use super::block::{MorkBlockId, MorkBlockTable};
use super::chunk::Blocks;
use super::coords::{AREA, ColumnPos, EDGE, MAX_Y, SHIFT, VoxelPos};
use super::ground::{MapSquares, map_column_top};
use super::hash::{OFFSET_BASIS, fnv1a_step};
use super::light::NO_TOP;
use super::store::{ChunkState, ChunkStore};
use super::table::PosTable;
use super::worldgen::{Generator, MorkWorldgen};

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

/// The hash of a column's heights, which every digest of it is compared by.
pub fn heights_hash(heights: &Heights) -> u64 {
    heights.iter().flat_map(|top| top.to_le_bytes()).fold(OFFSET_BASIS, fnv1a_step)
}

/// The hash of an untouched (`[SEEDED; AREA]`) heights array, precomputed for O(1) hashing of
/// plants-only columns (`DESIGN-obstacles.md` §4).
pub const SEEDED_HEIGHTS_HASH: u64 = {
    let bytes = SEEDED.to_le_bytes();
    let mut hash = OFFSET_BASIS;
    let mut i = 0;
    while i < AREA {
        hash = fnv1a_step(hash, bytes[0]);
        hash = fnv1a_step(hash, bytes[1]);
        hash = fnv1a_step(hash, bytes[2]);
        hash = fnv1a_step(hash, bytes[3]);
        i += 1;
    }
    hash
};

/// Combined hash of a column's heights and 4-bit standing-plant removal mask (`DESIGN-obstacles.md`
/// §4). When `plant_mask == 0`, returns `heights_hash(heights)` unchanged so non-faceted worlds
/// (and columns with no removed plants) keep the exact same hash to the bit.
pub fn column_hash(heights: &Heights, plant_mask: u8) -> u64 {
    let base = heights_hash(heights);
    if plant_mask == 0 { base } else { fnv1a_step(base, plant_mask) }
}

/// The most bytes the heights of a column take on the wire: a mask of the voxel columns that are
/// not the seed's, and sixteen bits for each of them.
pub const MAX_HEIGHTS_BYTES: usize = AREA / 8 + AREA * size_of::<i16>();

/// The most bytes a `ColumnState` answer payload takes on the wire: an optional leading 1-byte
/// standing-plant removal mask followed by the encoded heights.
pub const MAX_COLUMN_PAYLOAD_BYTES: usize = 1 + MAX_HEIGHTS_BYTES;

/// Writes a `ColumnState` answer payload (`DESIGN-obstacles.md` §4):
/// - untouched (`heights == None && plant_mask == 0`): empty `[]` (0 B),
/// - plants-only (`heights == None && plant_mask != 0`): `[plant_mask]` (1 B),
/// - sky-only (`heights == Some && plant_mask == 0`): `encode_heights` (even length >= 32 B,
///   bit-exact on non-faceted worlds),
/// - both (`heights == Some && plant_mask != 0`): `[plant_mask, heights...]` (odd length >= 33 B).
pub fn encode_column_payload(heights: Option<&Heights>, plant_mask: u8, out: &mut Vec<u8>) {
    out.clear();
    if plant_mask != 0 {
        out.push(plant_mask);
    }
    if let Some(heights) = heights {
        encode_heights(heights, out);
    }
}

/// Reads a `ColumnState` answer payload into `out` and returns its 4-bit plant removal mask
/// (`0` when absent). Length parity makes the four shapes unambiguous without inspecting worldgen:
/// 0 B (untouched), 1 B (plants-only), even >= 32 B (sky-only), odd >= 33 B (mask + heights).
pub fn decode_column_payload(bytes: &[u8], out: &mut Heights) -> Result<u8, BadHeights> {
    if bytes.is_empty() {
        *out = [SEEDED; AREA];
        return Ok(0);
    }
    if bytes.len() == 1 {
        let mask = bytes[0];
        if mask == 0 || (mask & !0x0f) != 0 {
            return Err(BadHeights);
        }
        *out = [SEEDED; AREA];
        return Ok(mask);
    }
    if bytes.len().is_multiple_of(2) {
        decode_heights(bytes, out)?;
        return Ok(0);
    }
    let mask = bytes[0];
    if mask == 0 || (mask & !0x0f) != 0 {
        return Err(BadHeights);
    }
    decode_heights(&bytes[1..], out)?;
    Ok(mask)
}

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
        let _ = (terrain_seed, worldgen);
        let record = || Record { column: ColumnPos::new(0, 0), version: 0, hash: 0, heights: Box::new([SEEDED; AREA]) };
        Self { table, index: PosTable::new(capacity), records: (0..capacity).map(|_| record()).collect(), used: 0 }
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
            _ => world.seed_top(at.x, at.z, |block| self.table.opaque(block)),
        };
        let top = if opaque {
            current.max(at.y)
        } else if at.y == current {
            world.topmost_below(at, |block| self.table.opaque(block))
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

    /// Rebuild against the complete restored store, once per edited chunk column, reusing the
    /// caller's `generator` and `scratch` chunk buffer. A new session needs no history of the
    /// deltas that produced this summary. Only a column with a height that differs from the
    /// seed's gets a record, so a live store that kept one after a height returned to the seed's
    /// may differ from the restored one there.
    pub fn restore_column(
        &mut self,
        column: ColumnPos,
        world: &ChunkStore,
        generator: &mut Generator,
        scratch: &mut Blocks,
    ) {
        if self.index.get(column.key()).is_some() {
            return;
        }
        let mut edited = Vec::new();
        world.edited_in_column(column, &mut edited);
        if edited.is_empty() {
            return;
        }
        let opaque = |block| self.table.opaque(block);
        let seed_tops = if world.worldgen().is_faceted() {
            let mut tops = [NO_TOP; AREA];
            if let Some(squares) = world.squares() {
                let (low_x, low_z) = column.voxel_column(0);
                let sq = MapSquares::square_of_voxel(low_x, low_z);
                squares.warm(sq);
                if let Some(built_tops) = squares.with_square(sq, |built| {
                    let mut col_tops = [NO_TOP; AREA];
                    for (index, slot) in col_tops.iter_mut().enumerate() {
                        let (x, z) = column.voxel_column(index);
                        *slot = map_column_top(world.worldgen(), squares.map(), built, squares.seed(), x, z, opaque);
                    }
                    col_tops
                }) {
                    tops = built_tops;
                }
            }
            tops
        } else {
            generator.column_tops(world.worldgen(), world.terrain_seed(), column.x, column.z, &self.table, scratch)
        };
        let mut changed = false;
        // The next free record is the scratch: it only becomes the column's if a height differs.
        let spare = self.records.get_mut(self.used).expect("every column with a record holds an edited chunk");
        let heights = &mut spare.heights;
        for (index, (height, &seed)) in heights.iter_mut().zip(&seed_tops).enumerate() {
            let seed_cy = seed >> SHIFT;
            let mut top = seed;
            for &(chunk_y, blocks) in &edited {
                if chunk_y < seed_cy {
                    break;
                }
                if let Some(ly) =
                    (0..EDGE).rev().find(|&y| self.table.opaque(blocks[(y << (2 * SHIFT)) | index].block()))
                {
                    top = (chunk_y << SHIFT) + i32::try_from(ly).expect("a voxel within a chunk");
                    break;
                }
                if chunk_y == seed_cy {
                    let (x, z) = column.voxel_column(index);
                    top = world.topmost_below_seeded(VoxelPos::new(x, chunk_y << SHIFT, z), seed, opaque);
                    break;
                }
            }
            if top != seed {
                *height = top;
                changed = true;
            }
        }
        if !changed {
            return;
        }
        let slot = self.take(column);
        let record = &mut self.records[slot];
        record.version = 1;
        record.hash = heights_hash(&record.heights);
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
    use crate::content::tests_support::{test_block, test_shared};
    use crate::world::block::AIR;
    use crate::world::chunk::air;
    use crate::world::coords::MIN_Y;
    use crate::world::voxel::RampMode;
    use crate::world::worldgen::{Generator, column_top, surface_height};

    const SEED: u64 = 9;

    fn worldgen() -> MorkWorldgen {
        test_shared().worldgen()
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
        (MIN_Y..MAX_Y).rev().find(|&y| table.opaque(world.voxel(VoxelPos::new(x, y, z)).block())).unwrap_or(NO_TOP)
    }

    struct Rig {
        world: ChunkStore,
        sky: SkyStore,
        table: MorkBlockTable,
        generator: Generator,
    }

    impl Rig {
        fn new() -> Self {
            let table = test_shared().table();
            Self {
                world: ChunkStore::new(SEED, worldgen(), table.kinds, 16),
                sky: SkyStore::new(SEED, worldgen(), table, 16),
                table,
                generator: Generator::new(),
            }
        }

        fn set(&mut self, at: VoxelPos, block: MorkBlockId) -> Option<ColumnEdit> {
            let old = self.world.voxel(at).block();
            let generator = &mut self.generator;
            let unedited = |blocks: &mut _| generator.generate_chunk(&worldgen(), SEED, at.chunk(), blocks);
            self.world.edit(at, block, RampMode::Default, unedited).expect("the edit is allowed")?;
            self.sky.edit(at, old, block, &self.world)
        }

        /// The height of the voxel column the heights hold, the seed's where they have no say.
        fn top(&self, x: i32, z: i32) -> i32 {
            let at = VoxelPos::new(x, 0, z);
            let held = self.sky.heights(at.chunk().column()).map(|heights| heights[at.column_index()]);
            held.filter(|top| *top != SEEDED)
                .unwrap_or_else(|| column_top(&worldgen(), SEED, x, z, |block| self.table.opaque(block)))
        }
    }

    #[test]
    fn a_roof_raises_a_height_and_taking_it_away_gives_the_ground_back() {
        let mut rig = Rig::new();
        let (x, z) = (5, 6);
        let ground = column_top(&worldgen(), SEED, x, z, |block| rig.table.opaque(block));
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

    #[test]
    fn a_roof_over_a_hollow_finds_the_next_floor_down() {
        let mut rig = Rig::new();
        let (x, z) = (5, 6);
        let ground = column_top(&worldgen(), SEED, x, z, |block| rig.table.opaque(block));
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

    #[test]
    fn restore_column_rebuilds_roofs_across_chunks_and_leaves_unchanged_columns_untouched() {
        let mut rig = Rig::new();
        let roof_voxels = [
            VoxelPos::new(-1, surface_height(SEED, -1, -1) + 40, -1),
            VoxelPos::new(0, surface_height(SEED, 0, -1) + 40, -1),
            VoxelPos::new(-1, surface_height(SEED, -1, 0) + 40, 0),
            VoxelPos::new(0, surface_height(SEED, 0, 0) + 40, 0),
        ];
        // Also place a lower solid block in one roofed column and a non-opaque edit in a separate column.
        let lower = VoxelPos::new(0, surface_height(SEED, 0, 0) + 20, 0);
        let glass = VoxelPos::new(20, surface_height(SEED, 20, 20) + 20, 20);
        let stone = test_block("stone");
        for at in roof_voxels {
            rig.set(at, stone);
        }
        rig.set(lower, stone);
        rig.set(glass, test_block("glass"));

        let mut restored = SkyStore::new(SEED, worldgen(), rig.table, 16);
        let mut generator = Generator::new();
        let mut scratch = air();
        for at in roof_voxels.into_iter().chain([lower, glass]) {
            restored.restore_column(at.chunk().column(), &rig.world, &mut generator, &mut scratch);
        }
        // Columns with roofs get fresh version 1 and heights matching a full scan; glass column stays untouched.
        assert_eq!(restored.state(glass.chunk().column()), UNTOUCHED);
        assert_eq!(restored.heights(glass.chunk().column()), None);
        for at in roof_voxels {
            let col = at.chunk().column();
            assert_eq!(restored.state(col).version, 1);
            let heights = restored.heights(col).expect("roofed column has a record");
            assert_eq!(heights[at.column_index()], at.y);
            assert_eq!(restored.state(col).hash, heights_hash(heights));
        }
        // Subsequent removal of the roof at (0, 0) drops the restored column to the lower block and bumps version to 2.
        let gone = rig.world.edit(roof_voxels[3], AIR, RampMode::Default, |_| unreachable!());
        let removed = gone.expect("room").expect("removed");
        assert!(removed.version >= 2);
        let change = restored.edit(roof_voxels[3], stone, AIR, &rig.world).expect("height lowered");
        assert_eq!((change.version, change.top), (2, lower.y));
        assert_eq!(restored.heights(lower.chunk().column()).expect("record")[lower.column_index()], lower.y);
    }

    #[test]
    fn restore_column_matches_scan_when_seed_chunk_is_dug_through() {
        let mut rig = Rig::new();
        let (x, z) = (3, 5);
        let seed_top = rig.world.seed_top(x, z, |block| rig.table.opaque(block));
        let seed_cy = seed_top >> SHIFT;
        // Clear the entire chunk layer holding `seed_top` in column (x, z), and also clear a second
        // column all the way through an edited chunk below it so both unedited and lower-edited fallbacks run.
        let low = seed_cy << SHIFT;
        for y in low..low + i32::try_from(EDGE).expect("edge") {
            rig.set(VoxelPos::new(x, y, z), AIR);
        }
        let (x2, z2) = (4, 5);
        let seed_top2 = rig.world.seed_top(x2, z2, |block| rig.table.opaque(block));
        let low2 = (seed_top2 >> SHIFT) << SHIFT;
        for y in (low2 - 16)..low2 + i32::try_from(EDGE).expect("edge") {
            rig.set(VoxelPos::new(x2, y, z2), AIR);
        }
        let column = VoxelPos::new(x, seed_top, z).chunk().column();
        let mut restored = SkyStore::new(SEED, worldgen(), rig.table, 16);
        let mut generator = Generator::new();
        let mut scratch = air();
        restored.restore_column(column, &rig.world, &mut generator, &mut scratch);
        let heights = restored.heights(column).expect("dug column has a record");
        for (index, &height) in heights.iter().enumerate() {
            let (vx, vz) = column.voxel_column(index);
            let want = scanned(&rig.world, &rig.table, vx, vz);
            let seed = rig.world.seed_top(vx, vz, |block| rig.table.opaque(block));
            let got = if height == SEEDED { seed } else { height };
            assert_eq!(got, want, "at ({vx}, {vz})");
        }
    }

    #[test]
    fn restore_column_on_faceted_ground_uses_map_tops_for_roofs_and_dug_columns() {
        use crate::content::{ServerLocal, SharedContent};
        use crate::world::ground::generate_map_chunk;

        let folder = mork_test_support::content::compiled("new-ground");
        let shared = SharedContent::load(&folder).expect("new-ground shared content loads");
        let local = ServerLocal::load(&folder, &shared).expect("new-ground server content loads");
        let wg = shared.worldgen();
        assert!(wg.is_faceted());
        let table = shared.table();
        let seed = local.server.world.terrain_seed;
        let squares = MapSquares::new(shared.map().expect("new-ground map").clone(), seed);
        let (sx, sz) = (local.server.players.spawn_x, local.server.players.spawn_z);
        let sq = MapSquares::square_of_voxel(sx, sz);
        squares.warm(sq);

        let mut store = ChunkStore::with_squares(seed, wg, table.kinds, 16, Some(squares.clone()));
        let col = VoxelPos::new(sx, 0, sz).chunk().column();
        let (x1, z1) = col.voxel_column(0);
        let (x2, z2) = col.voxel_column(1);
        let top1 = store.seed_top(x1, z1, |b| table.opaque(b));
        let top2 = store.seed_top(x2, z2, |b| table.opaque(b));
        assert_ne!(top1, NO_TOP);
        assert_ne!(top2, NO_TOP);

        // Place a roof over (x1, z1) and dig completely through the seed_top chunk at (x2, z2).
        let edit_at = |store: &mut ChunkStore, at: VoxelPos, block: MorkBlockId| {
            store
                .edit(at, block, RampMode::Off, |blocks| {
                    squares
                        .with_square(sq, |built| {
                            generate_map_chunk(&wg, &table, squares.map(), built, seed, at.chunk(), blocks);
                        })
                        .expect("warm square");
                })
                .expect("room");
        };
        let roof = VoxelPos::new(x1, top1 + 20, z1);
        edit_at(&mut store, roof, wg.slab);
        let low2 = (top2 >> SHIFT) << SHIFT;
        for y in low2..low2 + i32::try_from(EDGE).expect("edge") {
            edit_at(&mut store, VoxelPos::new(x2, y, z2), AIR);
        }

        // Restore into a fresh SkyStore and verify heights match a full scan of every voxel column.
        let mut restored = SkyStore::new(seed, wg, table, 16);
        let mut generator = Generator::new();
        let mut scratch = air();
        restored.restore_column(col, &store, &mut generator, &mut scratch);
        let heights = restored.heights(col).expect("faceted column has a record");
        assert_eq!(heights[roof.column_index()], roof.y, "roof height restored");
        for (index, &height) in heights.iter().enumerate() {
            let (vx, vz) = col.voxel_column(index);
            let want = scanned(&store, &table, vx, vz);
            let seed_y = store.seed_top(vx, vz, |b| table.opaque(b));
            let got = if height == SEEDED { seed_y } else { height };
            assert_eq!(got, want, "at ({vx}, {vz})");
        }
        // Also ensure restoring on an initially cold MapSquares warms the square and yields the same hash.
        let cold_squares = MapSquares::new(shared.map().expect("new-ground map").clone(), seed);
        let mut restore_store = ChunkStore::with_squares(seed, wg, table.kinds, 16, Some(cold_squares));
        let mut img = vec![crate::world::store::SavedChunk::empty(); store.edited_chunks()];
        store.capture(&mut img);
        for saved in &img {
            restore_store.restore(saved).expect("restore chunk");
        }
        let mut restored_cold = SkyStore::new(seed, wg, table, 16);
        restored_cold.restore_column(col, &restore_store, &mut generator, &mut scratch);
        assert_eq!(restored_cold.state(col), restored.state(col), "cold square warmed by restore_column");
    }

    #[test]
    fn column_payload_and_seeded_hash_round_trip() {
        let seeded = [SEEDED; AREA];
        assert_eq!(SEEDED_HEIGHTS_HASH, heights_hash(&seeded));
        assert_eq!(column_hash(&seeded, 0), SEEDED_HEIGHTS_HASH);
        assert_eq!(column_hash(&seeded, 0b0101), fnv1a_step(SEEDED_HEIGHTS_HASH, 0b0101));

        let mut buf = Vec::new();
        let mut out = [0; AREA];

        // Untouched: 0 bytes.
        encode_column_payload(None, 0, &mut buf);
        assert_eq!(buf, [0u8; 0]);
        assert_eq!(decode_column_payload(&buf, &mut out), Ok(0));
        assert_eq!(out, seeded);

        // Plants-only: 1 byte.
        encode_column_payload(None, 0b1010, &mut buf);
        assert_eq!(buf, [0b1010]);
        assert_eq!(decode_column_payload(&buf, &mut out), Ok(0b1010));
        assert_eq!(out, seeded);

        // Sky-only: even length >= 32, bit-identical to `encode_heights`.
        let mut heights = seeded;
        heights[3] = 42;
        heights[200] = -12;
        let mut plain = Vec::new();
        encode_heights(&heights, &mut plain);
        encode_column_payload(Some(&heights), 0, &mut buf);
        assert_eq!(buf, plain);
        assert_eq!(buf.len() % 2, 0);
        assert_eq!(decode_column_payload(&buf, &mut out), Ok(0));
        assert_eq!(out, heights);

        // Combined sky + plants: odd length >= 33, leading mask byte.
        encode_column_payload(Some(&heights), 0b0011, &mut buf);
        assert_eq!(buf.len(), 1 + plain.len());
        assert_eq!(buf[0], 0b0011);
        assert_eq!(decode_column_payload(&buf, &mut out), Ok(0b0011));
        assert_eq!(out, heights);

        // Malformed payloads rejected without mutating `out` on bad mask.
        for bad in [&[0x00][..], &[0x10][..], &[0x21][..]] {
            assert_eq!(decode_column_payload(bad, &mut out), Err(BadHeights));
        }
        let mut bad_combined = buf.clone();
        bad_combined[0] = 0x00;
        assert_eq!(decode_column_payload(&bad_combined, &mut out), Err(BadHeights));
        bad_combined[0] = 0x11;
        assert_eq!(decode_column_payload(&bad_combined, &mut out), Err(BadHeights));
    }
}
