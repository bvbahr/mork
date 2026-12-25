//! The `Cracks` datagram: how far some damaged blocks a client follows are cracked, as of one tick.
//!
//! Its cracks stand in runs of one chunk, each run headed by the chunk's offset from one chunk, the
//! origin, which is the player's own, and by the version of the chunk the stages were read at. No
//! count is sent: the last crack of a run says so, and the datagram's end ends the runs.

use bytes::BufMut;

use super::{CHUNK_POS_BYTES, DIGEST_BYTES, Reader, Tag, put_pos};
use crate::world::VoxelPos;
use crate::world::coords::{ChunkPos, VOLUME};

/// The most cracks one `Cracks` carries.
pub const CRACKS_A_MESSAGE: usize = 8;
/// The last stage a block shows before it breaks; the first is 1.
pub const CRACK_STAGES: u8 = 3;

/// The bytes before the runs: the tag, the tick and the origin chunk.
const HEADER_BYTES: usize = 1 + 8 + CHUNK_POS_BYTES;
/// A run before its cracks: the chunk's offset and its version.
const RUN_BYTES: usize = 3 + 4;
/// A crack: its voxel's index in the chunk, its stage and whether its run ends with it.
const CRACK_BYTES: usize = 2;
/// The bytes of the longest `Cracks`, each of its cracks in a chunk of its own.
pub const MAX_CRACKS_BYTES: usize = HEADER_BYTES + CRACKS_A_MESSAGE * (RUN_BYTES + CRACK_BYTES);

const INDEX_BITS: u32 = VOLUME.trailing_zeros();
const INDEX_MASK: u16 = (1 << INDEX_BITS) - 1;
const LAST_OF_CHUNK: u16 = 1 << (INDEX_BITS + 2);
const _: () = assert!(VOLUME.is_power_of_two() && INDEX_BITS + 3 <= u16::BITS && CRACK_STAGES < 4);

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

/// Appends a `Cracks` of `cracks`, as of `tick`, their chunks told from `origin`. Those that share a
/// chunk and stand together make one run. There are at least one and at most `CRACKS_A_MESSAGE`, each
/// of a chunk within an offset of the origin.
pub fn encode_cracks(out: &mut impl BufMut, tick: u64, origin: ChunkPos, cracks: &[CrackWord]) {
    assert!((1..=CRACKS_A_MESSAGE).contains(&cracks.len()), "{} cracks", cracks.len());
    out.put_u8(Tag::Cracks as u8);
    out.put_u64_le(tick);
    put_pos(out, origin);
    for run in cracks.chunk_by(|a, b| a.at.chunk() == b.at.chunk() && a.version == b.version) {
        let chunk = run[0].at.chunk();
        for (from, at) in [(origin.x, chunk.x), (origin.y, chunk.y), (origin.z, chunk.z)] {
            out.put_i8(i8::try_from(at - from).expect("a crack is within an offset of the origin"));
        }
        out.put_u32_le(run[0].version);
        for (at, crack) in run.iter().enumerate() {
            debug_assert!((1..=CRACK_STAGES).contains(&crack.stage), "stage {}", crack.stage);
            let index = u16::try_from(crack.at.index()).expect("a voxel's index in its chunk");
            let last = if at + 1 == run.len() { LAST_OF_CHUNK } else { 0 };
            out.put_u16_le(index | u16::from(crack.stage) << INDEX_BITS | last);
        }
    }
}

/// The runs of a `Cracks`, read one crack at a time.
#[derive(Clone, Copy)]
struct Words<'a> {
    reader: Reader<'a>,
    origin: ChunkPos,
    /// The chunk and version of the run being read.
    run: Option<(ChunkPos, u32)>,
}

impl Words<'_> {
    /// Whether no byte is left to read a crack of.
    fn ended(&self) -> bool {
        self.reader.0.is_empty()
    }

    /// The next crack; `None` where the bytes are no crack.
    fn read(&mut self) -> Option<CrackWord> {
        let (chunk, version) = if let Some(run) = self.run {
            run
        } else {
            let origin = self.origin;
            let along = |reader: &mut Reader, origin: i32| origin.checked_add(i32::from(reader.i8()?));
            let reader = &mut self.reader;
            let chunk = ChunkPos::new(along(reader, origin.x)?, along(reader, origin.y)?, along(reader, origin.z)?);
            (Some(chunk).filter(|chunk| chunk.in_world())?, reader.u32()?)
        };
        let word = self.reader.u16()?;
        let stage = u8::try_from(word >> INDEX_BITS & 3).expect("two bits");
        (stage != 0 && word < LAST_OF_CHUNK << 1).then_some(())?;
        self.run = (word & LAST_OF_CHUNK == 0).then_some((chunk, version));
        Some(CrackWord { at: chunk.voxel(usize::from(word & INDEX_MASK)), stage, version })
    }
}

/// The tick, the origin and the cracks of a `Cracks`, read in place; `None` unless `bytes` is exactly
/// one. The whole of it is checked before the first crack is yielded.
pub fn cracks_in(bytes: &[u8]) -> Option<(u64, ChunkPos, impl Iterator<Item = CrackWord> + '_)> {
    let mut reader = Reader(bytes);
    (Tag::from_byte(reader.u8()?)? == Tag::Cracks).then_some(())?;
    let (tick, origin) = (reader.u64()?, reader.pos()?);
    let words = Words { reader, origin, run: None };
    let (mut check, mut count) = (words, 0);
    while !check.ended() {
        check.read()?;
        count += 1;
        (count <= CRACKS_A_MESSAGE).then_some(())?;
    }
    (count > 0 && check.run.is_none()).then_some(())?;
    let mut words = words;
    let next = move || (!words.ended()).then(|| words.read().expect("the cracks were checked"));
    Some((tick, origin, std::iter::from_fn(next)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{MAX_DATAGRAM_BYTES, Message};

    const HERE: ChunkPos = ChunkPos::new(10, -2, -7);

    fn crack(chunk: ChunkPos, index: usize, stage: u8, version: u32) -> CrackWord {
        CrackWord { at: chunk.voxel(index), stage, version }
    }

    fn encoded(cracks: &[CrackWord]) -> Vec<u8> {
        let mut out = Vec::new();
        encode_cracks(&mut out, 7, HERE, cracks);
        out
    }

    fn read(bytes: &[u8]) -> Option<Vec<CrackWord>> {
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
        let mut expected = vec![27, 7, 0, 0, 0, 0, 0, 0, 0, 10, 0, 0, 0, 254, 255, 255, 255, 249, 255, 255, 255];
        expected.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0x01, 0x10, 0xff, 0x7f]);
        expected.extend_from_slice(&[127, 255, 128, 5, 0, 0, 0, 0x02, 0x60]);
        assert_eq!(bytes, expected);
        assert_eq!(read(&bytes), Some(cracks.to_vec()));
        let message = Message::Cracks { tick: 7, origin: HERE, cracks: cracks.to_vec() };
        assert_eq!(message.encode(), bytes);
        assert_eq!(Message::decode(&bytes), Some(message));
    }

    #[test]
    fn one_crack_and_eight_in_one_chunk_or_eight_read_back_and_the_longest_is_93_bytes() {
        let one_chunk: Vec<_> = (0..8).map(|n| crack(HERE, n, 1, 3)).collect();
        let apart: Vec<_> = (0..8).map(|n| crack(ChunkPos::new(HERE.x + n, HERE.y, HERE.z), 9, 2, 3)).collect();
        for (cracks, len) in [(&one_chunk[..1], 30), (&one_chunk[..], 44), (&apart[..], 93)] {
            let bytes = encoded(cracks);
            assert_eq!(bytes.len(), len);
            assert_eq!(read(&bytes), Some(cracks.to_vec()));
        }
        assert_eq!((MAX_CRACKS_BYTES, digests_given_way(MAX_CRACKS_BYTES)), (93, 4));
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
        let nine = [&good[..word], &[0, 0x10].repeat(8), &[0, 0x50]].concat();
        let cases = [
            ("short", good[..good.len() - 1].to_vec()),
            ("a byte over", [good.as_slice(), &[0]].concat()),
            ("another tag", with(0, &[6])),
            ("no crack", good[..HEADER_BYTES].to_vec()),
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
