//! The `Cracks` datagram: how far some damaged blocks and plants a client follows are cracked, as of
//! one tick.
//!
//! The blocks come first, then the plants, each as many as one byte before them says. The blocks
//! stand in runs of one chunk, each run headed by the chunk's offset from one chunk, the origin, which
//! is the player's own, and by the version of the chunk the stages were read at. The plants stand in
//! runs of one column, headed by its offset from the origin's. No run says how long it is: its last
//! crack does.
//!
//! A plant's crack comes with no version. A plant that has fallen is in its column's removals, which
//! say what is drawn, and never stands again, so that a late word of one shows nothing.

use bytes::BufMut;

use super::{CHUNK_POS_BYTES, DIGEST_BYTES, Reader, Tag, put_pos};
use crate::world::VoxelPos;
use crate::world::coords::{ChunkPos, ColumnPos, VOLUME};
use crate::world::plants::{CELLS_PER_COLUMN, PlantId};

/// The most cracks one `Cracks` carries.
pub const CRACKS_A_MESSAGE: usize = 8;
/// The last stage a block or a plant shows before it breaks; the first is 1.
pub const CRACK_STAGES: u8 = 3;
/// The sides of a plant its damage can be on (`cracks::struck_side`).
pub const PLANT_SIDES: u8 = 8;

/// The bytes before the runs: the tag, the tick, the origin chunk and the two counts.
const HEADER_BYTES: usize = 1 + 8 + CHUNK_POS_BYTES + 1;
/// Where the count of plants stands in the byte of both.
const PLANT_COUNT_SHIFT: u32 = 4;
const _: () = assert!(CRACKS_A_MESSAGE < 1 << PLANT_COUNT_SHIFT);
/// A run of blocks before its cracks: the chunk's offset and its version.
const RUN_BYTES: usize = 3 + 4;
/// A crack: its voxel's index in the chunk, its stage and whether its run ends with it.
const CRACK_BYTES: usize = 2;
/// The bytes of the longest `Cracks`, each of its cracks of a block in a chunk of its own: a plant's
/// takes 3 at most, its column's offset and one more.
pub const MAX_CRACKS_BYTES: usize = HEADER_BYTES + CRACKS_A_MESSAGE * (RUN_BYTES + CRACK_BYTES);

const INDEX_BITS: u32 = VOLUME.trailing_zeros();
const INDEX_MASK: u16 = (1 << INDEX_BITS) - 1;
const LAST_OF_CHUNK: u16 = 1 << (INDEX_BITS + 2);
const _: () = assert!(VOLUME.is_power_of_two() && INDEX_BITS + 3 <= u16::BITS && CRACK_STAGES < 4);

const CELL_BITS: u32 = CELLS_PER_COLUMN.trailing_zeros();
const CELL_MASK: u8 = (1 << CELL_BITS) - 1;
const PLANT_SIDE_SHIFT: u32 = CELL_BITS + 2;
const LAST_OF_COLUMN: u8 = 1 << 7;
const _: () = assert!(CELLS_PER_COLUMN.is_power_of_two() && PLANT_SIDES as u32 == 1 << (7 - PLANT_SIDE_SHIFT));

/// The digests a datagram of `bytes` of cracks takes the room of, which the server leaves out of the
/// same tick's, so that telling cracks adds no payload to what a tick may send. The envelope of their
/// datagram, one more than the tick had, comes on top.
pub const fn digests_given_way(bytes: usize) -> usize {
    bytes.div_ceil(DIGEST_BYTES)
}

/// One crack: the block, the stage it shows and the version of its chunk at which it showed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrackWord {
    pub at: VoxelPos,
    pub stage: u8,
    pub version: u32,
}

/// One damaged plant: the stage it shows, and the side it shows it on, in the plant's own frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlantWord {
    pub plant: PlantId,
    pub stage: u8,
    pub side: u8,
}

/// What a `Cracks` says of one thing that is damaged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageWord {
    Block(CrackWord),
    Plant(PlantWord),
}

/// Whether `next`, which follows `word`, stands in the run of it.
fn one_run(word: &DamageWord, next: &DamageWord) -> bool {
    match (word, next) {
        (DamageWord::Block(word), DamageWord::Block(next)) => {
            (word.at.chunk(), word.version) == (next.at.chunk(), next.version)
        }
        (DamageWord::Plant(word), DamageWord::Plant(next)) => word.plant.column == next.plant.column,
        _ => false,
    }
}

/// Appends a `Cracks` of `words`, as of `tick`, their chunks and columns told from `origin`: the blocks
/// before the plants. Those that share a chunk or a column and stand together make one run. There are
/// at least one and at most `CRACKS_A_MESSAGE`, each of another thing and within an offset of the origin.
pub fn encode_cracks(out: &mut impl BufMut, tick: u64, origin: ChunkPos, words: &[DamageWord]) {
    assert!((1..=CRACKS_A_MESSAGE).contains(&words.len()), "{} cracks", words.len());
    let blocks = words.partition_point(|word| matches!(word, DamageWord::Block(_)));
    let (blocks, plants) = words.split_at(blocks);
    out.put_u8(Tag::Cracks as u8);
    out.put_u64_le(tick);
    put_pos(out, origin);
    let count = |words: &[DamageWord]| u8::try_from(words.len()).expect("at most CRACKS_A_MESSAGE");
    out.put_u8(count(blocks) | count(plants) << PLANT_COUNT_SHIFT);
    let offset = |from: i32, at: i32| {
        i8::try_from(i64::from(at) - i64::from(from)).expect("a crack is within an offset of the origin")
    };
    let starts = |words: &[DamageWord], at: usize| at == 0 || !one_run(&words[at - 1], &words[at]);
    let ends = |words: &[DamageWord], at: usize| at + 1 == words.len() || !one_run(&words[at], &words[at + 1]);
    for (at, word) in blocks.iter().enumerate() {
        let DamageWord::Block(crack) = word else { unreachable!("the blocks come first") };
        if starts(blocks, at) {
            let chunk = crack.at.chunk();
            for (from, at) in [(origin.x, chunk.x), (origin.y, chunk.y), (origin.z, chunk.z)] {
                out.put_i8(offset(from, at));
            }
            out.put_u32_le(crack.version);
        }
        debug_assert!((1..=CRACK_STAGES).contains(&crack.stage), "stage {}", crack.stage);
        let index = u16::try_from(crack.at.index()).expect("a voxel's index in its chunk");
        let last = if ends(blocks, at) { LAST_OF_CHUNK } else { 0 };
        out.put_u16_le(index | u16::from(crack.stage) << INDEX_BITS | last);
    }
    for (at, word) in plants.iter().enumerate() {
        let DamageWord::Plant(PlantWord { plant: PlantId { column, cell }, stage, side }) = *word else {
            unreachable!("the plants come last")
        };
        if starts(plants, at) {
            out.put_i8(offset(origin.x, column.x));
            out.put_i8(offset(origin.z, column.z));
        }
        debug_assert!((1..=CRACK_STAGES).contains(&stage) && side < PLANT_SIDES, "stage {stage}, side {side}");
        let last = if ends(plants, at) { LAST_OF_COLUMN } else { 0 };
        out.put_u8(cell | stage << CELL_BITS | side << PLANT_SIDE_SHIFT | last);
    }
}

/// The runs of a `Cracks`, read one crack at a time.
#[derive(Clone, Copy)]
struct Words<'a> {
    reader: Reader<'a>,
    origin: ChunkPos,
    /// The blocks and the plants not yet read.
    blocks: u8,
    plants: u8,
    /// The chunk and version of the run of blocks being read.
    chunk: Option<(ChunkPos, u32)>,
    /// The column of the run of plants being read.
    column: Option<ColumnPos>,
}

impl Words<'_> {
    /// Whether every crack the counts promise has been read.
    fn ended(&self) -> bool {
        self.blocks == 0 && self.plants == 0
    }

    /// The next crack; `None` where the bytes are no crack.
    fn read(&mut self) -> Option<DamageWord> {
        if self.blocks > 0 {
            self.blocks -= 1;
            let word = self.block()?;
            // The last block ends its run.
            (self.blocks > 0 || self.chunk.is_none()).then_some(DamageWord::Block(word))
        } else {
            self.plants = self.plants.checked_sub(1)?;
            let word = self.plant()?;
            (self.plants > 0 || self.column.is_none()).then_some(DamageWord::Plant(word))
        }
    }

    /// A coordinate told as an offset from the origin's.
    fn along(&mut self, origin: i32) -> Option<i32> {
        origin.checked_add(i32::from(self.reader.i8()?))
    }

    fn block(&mut self) -> Option<CrackWord> {
        let (chunk, version) = if let Some(run) = self.chunk {
            run
        } else {
            let origin = self.origin;
            let chunk = ChunkPos::new(self.along(origin.x)?, self.along(origin.y)?, self.along(origin.z)?);
            (Some(chunk).filter(|chunk| chunk.in_world())?, self.reader.u32()?)
        };
        let word = self.reader.u16()?;
        let stage = u8::try_from(word >> INDEX_BITS & 3).expect("two bits");
        (stage != 0 && word < LAST_OF_CHUNK << 1).then_some(())?;
        self.chunk = (word & LAST_OF_CHUNK == 0).then_some((chunk, version));
        Some(CrackWord { at: chunk.voxel(usize::from(word & INDEX_MASK)), stage, version })
    }

    fn plant(&mut self) -> Option<PlantWord> {
        let column = if let Some(column) = self.column {
            column
        } else {
            let origin = self.origin;
            let column = ColumnPos::new(self.along(origin.x)?, self.along(origin.z)?);
            Some(column).filter(|column| column.in_chunk_world())?
        };
        let word = self.reader.u8()?;
        let (stage, side) = (word >> CELL_BITS & 3, word >> PLANT_SIDE_SHIFT & (PLANT_SIDES - 1));
        (stage != 0).then_some(())?;
        self.column = (word & LAST_OF_COLUMN == 0).then_some(column);
        Some(PlantWord { plant: PlantId::new(column, word & CELL_MASK), stage, side })
    }
}

/// The tick, the origin and the cracks of a `Cracks`, read in place; `None` unless `bytes` is exactly
/// what `encode_cracks` writes: nothing in it twice, which could say two things of it, and no run cut in
/// two. The whole of it is checked before the first crack is yielded.
pub fn cracks_in(bytes: &[u8]) -> Option<(u64, ChunkPos, impl Iterator<Item = DamageWord> + '_)> {
    let mut reader = Reader(bytes);
    (Tag::from_byte(reader.u8()?)? == Tag::Cracks).then_some(())?;
    let (tick, origin, counts) = (reader.u64()?, reader.pos()?, reader.u8()?);
    let (blocks, plants) = (counts & ((1 << PLANT_COUNT_SHIFT) - 1), counts >> PLANT_COUNT_SHIFT);
    (1..=CRACKS_A_MESSAGE).contains(&usize::from(blocks + plants)).then_some(())?;
    let mut words = Words { reader, origin, blocks, plants, chunk: None, column: None };
    let mut check = words;
    let mut read = [None; CRACKS_A_MESSAGE];
    for at in 0..usize::from(blocks + plants) {
        let starts = check.chunk.is_none() && check.column.is_none();
        let word = check.read()?;
        let before = &read[..at];
        let twice = before.iter().flatten().any(|other: &DamageWord| other.at() == word.at());
        let cut = starts && matches!(before.last(), Some(Some(last)) if one_run(last, &word));
        (!twice && !cut).then_some(())?;
        read[at] = Some(word);
    }
    check.reader.0.is_empty().then_some(())?;
    let next = move || (!words.ended()).then(|| words.read().expect("the cracks were checked"));
    Some((tick, origin, std::iter::from_fn(next)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{MAX_DATAGRAM_BYTES, Message};

    const HERE: ChunkPos = ChunkPos::new(10, -2, -7);

    fn crack(chunk: ChunkPos, index: usize, stage: u8, version: u32) -> DamageWord {
        DamageWord::Block(CrackWord { at: chunk.voxel(index), stage, version })
    }

    /// A plant of the column `x` and `z` columns from here.
    fn plant([x, z]: [i32; 2], cell: u8, stage: u8, side: u8) -> DamageWord {
        let plant = PlantId::new(ColumnPos::new(HERE.x + x, HERE.z + z), cell);
        DamageWord::Plant(PlantWord { plant, stage, side })
    }

    fn encoded(cracks: &[DamageWord]) -> Vec<u8> {
        let mut out = Vec::new();
        encode_cracks(&mut out, 7, HERE, cracks);
        out
    }

    fn read(bytes: &[u8]) -> Option<Vec<DamageWord>> {
        cracks_in(bytes).map(|(tick, origin, cracks)| {
            assert_eq!((tick, origin), (7, HERE));
            cracks.collect()
        })
    }

    #[test]
    fn a_run_of_one_chunk_is_headed_once_and_reads_back() {
        let near = ChunkPos::new(HERE.x + 127, HERE.y - 1, HERE.z - 128);
        let cracks = [crack(HERE, 1, 1, 0), crack(HERE, 4095, 3, 0), crack(near, 2, 2, 5)];
        let bytes = encoded(&cracks);
        let mut expected = vec![27, 7, 0, 0, 0, 0, 0, 0, 0, 10, 0, 0, 0, 254, 255, 255, 255, 249, 255, 255, 255, 3];
        expected.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0x01, 0x10, 0xff, 0x7f]);
        expected.extend_from_slice(&[127, 255, 128, 5, 0, 0, 0, 0x02, 0x60]);
        assert_eq!(bytes, expected);
        assert_eq!(read(&bytes), Some(cracks.to_vec()));
        let message = Message::Cracks { tick: 7, origin: HERE, cracks: cracks.to_vec() };
        assert_eq!(message.encode(), bytes);
        assert_eq!(Message::decode(&bytes), Some(message));
    }

    #[test]
    fn plants_follow_the_blocks_in_runs_of_one_column() {
        let words = [crack(HERE, 1, 1, 0), plant([0, 0], 0, 1, 0), plant([0, 0], 3, 3, 7), plant([-128, 127], 2, 2, 5)];
        let bytes = encoded(&words);
        let mut expected = vec![27, 7, 0, 0, 0, 0, 0, 0, 0, 10, 0, 0, 0, 254, 255, 255, 255, 249, 255, 255, 255, 0x31];
        expected.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0x01, 0x50]);
        expected.extend_from_slice(&[0, 0, 0b0000_0100, 0b1111_1111, 128, 127, 0b1101_1010]);
        assert_eq!(bytes, expected);
        assert_eq!(read(&bytes), Some(words.to_vec()));
        assert_eq!(read(&encoded(&words[1..])), Some(words[1..].to_vec()), "and with no block before them");
    }

    #[test]
    fn whatever_is_no_run_of_plants_is_refused_whole() {
        let good = encoded(&[plant([0, 0], 0, 1, 2), plant([0, 0], 1, 1, 2)]);
        assert!(read(&good).is_some());
        let with = |at: usize, byte: u8| {
            let mut bad = good.clone();
            bad[at] = byte;
            bad
        };
        let (counts, first, second) = (HEADER_BYTES - 1, good.len() - 2, good.len() - 1);
        let cases = [
            ("short", good[..second].to_vec()),
            ("a byte over", [good.as_slice(), &[0x84]].concat()),
            ("one fewer than there are", with(counts, 0x10)),
            ("one more than there are", with(counts, 0x30)),
            ("nine", with(counts, 0x90)),
            ("one of them a block", with(counts, 0x11)),
            ("stage 0", with(first, 0)),
            ("a last run that does not end", with(second, good[second] & 0x7f)),
            ("a run that ends early", with(first, good[first] | 0x80)),
        ];
        for (name, bytes) in cases {
            assert!(cracks_in(&bytes).is_none(), "{name}");
            assert_eq!(Message::decode(&bytes), None, "{name}");
        }
    }

    /// A message of `counts` whose runs are those of the messages of `parts`, one after another.
    fn joined(counts: u8, parts: &[&[DamageWord]]) -> Vec<u8> {
        let mut bytes = encoded(parts[0]);
        for part in &parts[1..] {
            bytes.extend_from_slice(&encoded(part)[HEADER_BYTES..]);
        }
        bytes[HEADER_BYTES - 1] = counts;
        bytes
    }

    #[test]
    fn a_message_that_names_a_thing_twice_or_cuts_a_run_in_two_is_refused_whole() {
        let beside = ChunkPos::new(HERE.x + 1, HERE.y, HERE.z);
        let block = |index, stage| crack(HERE, index, stage, 9);
        let other = crack(beside, 5, 1, 9);
        let tree = |cell, stage| plant([0, 0], cell, stage, 2);
        let far = plant([1, 0], 0, 1, 2);
        let (two_blocks, two_plants) = (encoded(&[block(5, 2), block(6, 1)]), encoded(&[tree(0, 1), tree(1, 3)]));
        assert!(read(&two_blocks).is_some() && read(&two_plants).is_some());
        // The second of a run, made to name the first again at another stage.
        let mut block_twice = two_blocks.clone();
        let at = block_twice.len() - CRACK_BYTES;
        block_twice[at] = 5;
        let mut plant_twice = two_plants.clone();
        *plant_twice.last_mut().expect("a plant") &= !CELL_MASK;
        let cases = [
            ("a block twice in a run", block_twice),
            ("a block twice, runs apart", joined(3, &[&[block(5, 2)], &[other], &[block(5, 1)]])),
            ("a block at two versions", joined(2, &[&[block(5, 2)], &[crack(HERE, 5, 2, 8)]])),
            ("a chunk's run cut in two", joined(2, &[&[block(5, 2)], &[block(6, 1)]])),
            ("a plant twice in a run", plant_twice),
            ("a plant twice, runs apart", joined(0x30, &[&[tree(0, 1)], &[far], &[tree(0, 3)]])),
            ("a column's run cut in two", joined(0x20, &[&[tree(0, 1)], &[tree(1, 3)]])),
        ];
        for (name, bytes) in cases {
            assert!(cracks_in(&bytes).is_none(), "{name}");
            assert_eq!(Message::decode(&bytes), None, "{name}");
        }
        // What the encoder itself writes so is no such thing.
        for words in [
            vec![block(5, 2), other, block(6, 1)],
            vec![block(5, 2), crack(HERE, 6, 1, 8)],
            vec![tree(0, 1), far, tree(1, 3)],
            vec![block(5, 2), tree(0, 1)],
        ] {
            assert_eq!(read(&encoded(&words)), Some(words));
        }
    }

    #[test]
    fn one_crack_and_eight_in_one_chunk_or_eight_read_back_and_the_longest_is_94_bytes() {
        let one_chunk: Vec<_> = (0..8).map(|n| crack(HERE, n, 1, 3)).collect();
        let apart: Vec<_> = (0..8).map(|n| crack(ChunkPos::new(HERE.x + n, HERE.y, HERE.z), 9, 2, 3)).collect();
        for (cracks, len) in [(&one_chunk[..1], 31), (&one_chunk[..], 45), (&apart[..], 94)] {
            let bytes = encoded(cracks);
            assert_eq!(bytes.len(), len);
            assert_eq!(read(&bytes), Some(cracks.to_vec()));
        }
        assert_eq!((MAX_CRACKS_BYTES, digests_given_way(MAX_CRACKS_BYTES)), (94, 4));
        const { assert!(MAX_CRACKS_BYTES <= MAX_DATAGRAM_BYTES) };
        assert_eq!([0, 24, 25].map(digests_given_way), [0, 1, 2]);
    }

    #[test]
    fn whatever_is_not_a_cracks_is_refused_whole() {
        let good = encoded(&[crack(HERE, 5, 2, 9)]);
        assert!(read(&good).is_some());
        let run = HEADER_BYTES;
        let word = run + RUN_BYTES;
        let with = |at: usize, bytes: &[u8]| {
            let mut bad = good.clone();
            bad[at..at + bytes.len()].copy_from_slice(bytes);
            bad
        };
        let nine = (0..9).flat_map(|index| [index, if index < 8 { 0x10 } else { 0x50 }]);
        let mut nine: Vec<u8> = good[..word].iter().copied().chain(nine).collect();
        nine[HEADER_BYTES - 1] = 9;
        let cases = [
            ("short", good[..good.len() - 1].to_vec()),
            ("a byte over", [good.as_slice(), &[0]].concat()),
            ("another tag", with(0, &[6])),
            ("no crack", with(HEADER_BYTES - 1, &[0])[..HEADER_BYTES].to_vec()),
            ("a run with no crack", good[..word].to_vec()),
            ("a run that does not end", with(word, &(5_u16 | 2 << 12).to_le_bytes())),
            ("stage 0", with(word, &(5_u16 | 1 << 14).to_le_bytes())),
            ("the spare bit", with(word, &(5_u16 | 2 << 12 | 3 << 14).to_le_bytes())),
            ("nine cracks", nine),
            ("a chunk past the origin's range", with(1 + 8, &i32::MAX.to_le_bytes())),
            ("a chunk above the world", with(1 + 8 + 4, &100_i32.to_le_bytes())),
        ];
        for (name, bytes) in cases {
            assert!(cracks_in(&bytes).is_none(), "{name}");
            assert_eq!(Message::decode(&bytes), None, "{name}");
        }
    }
}
