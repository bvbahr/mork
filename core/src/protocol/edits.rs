//! The `Edits` datagram: the edits of one tick that a client follows, in sections, each a run of
//! one chunk's voxels or of one column's tops.
//!
//! A section says the last version its run reaches and the check of the state there, once; the
//! versions before it follow from the count, so every edit keeps its own number. The places of the
//! sections are offsets from one chunk, the origin, the chunk sections coming first.

use bytes::BufMut;

use super::{CHUNK_POS_BYTES, MAX_DATAGRAM_BYTES, Reader, Tag, put_pos};
use crate::world::coords::{ChunkPos, ColumnPos, MAX_Y, VOLUME};
use crate::world::light::NO_TOP;
use crate::world::sky::ColumnEdit;
use crate::world::store::EditEvent;
use crate::world::voxel::Voxel;

/// The most edits one section carries: what one job of a client builds into a chunk, which stages
/// a section whole before it acts on it.
pub const MAX_SECTION_EDITS: usize = 32;

/// The bytes of an `Edits` before its sections: the tag, the origin chunk and the two section counts.
const HEADER_BYTES: usize = 1 + CHUNK_POS_BYTES + 2;
/// A chunk section before its entries: the offset, the count, the last version and its check.
const CHUNK_SECTION_BYTES: usize = 3 + 1 + 4 + 4;
/// A voxel's index in its chunk and the word it has become.
const CHUNK_ENTRY_BYTES: usize = 2 + 2;
/// A column section before its entries: the offset, the count, the last version and its check.
const COLUMN_SECTION_BYTES: usize = 2 + 1 + 4 + 4;
/// A voxel column's index in its chunk column and its new top.
const COLUMN_ENTRY_BYTES: usize = 1 + 2;
/// One column's plant removal run in an `Edits` datagram: `dx, dz, count, last, check, mask` (12 B).
pub const PLANT_SECTION_BYTES: usize = 2 + 1 + 4 + 4 + 1;
/// High bit of the `columns` section count byte, signalling a trailing `[plant_count][PlantSection...]`
/// tail. Left 0 whenever there are no plant sections so non-faceted datagrams stay bit-identical.
const COLUMNS_HAS_PLANTS: u8 = 0x80;
/// The room sections have in one datagram.
const SECTIONS_ROOM: usize = MAX_DATAGRAM_BYTES - HEADER_BYTES;
const _: () = assert!(SECTIONS_ROOM / (CHUNK_SECTION_BYTES + CHUNK_ENTRY_BYTES) <= u8::MAX as usize);
const _: () = assert!(SECTIONS_ROOM / (COLUMN_SECTION_BYTES + COLUMN_ENTRY_BYTES) < COLUMNS_HAS_PLANTS as usize);
const _: () = assert!((SECTIONS_ROOM - 1) / PLANT_SECTION_BYTES <= u8::MAX as usize);

/// The bytes a chunk section of `edits` takes.
pub const fn chunk_section_bytes(edits: usize) -> usize {
    CHUNK_SECTION_BYTES + edits * CHUNK_ENTRY_BYTES
}

/// The bytes a column section of `edits` takes.
pub const fn column_section_bytes(edits: usize) -> usize {
    COLUMN_SECTION_BYTES + edits * COLUMN_ENTRY_BYTES
}

/// What an `Edits` says of a state's 64-bit hash: its two halves folded together. A digest
/// carries the hash whole.
#[allow(clippy::cast_possible_truncation, reason = "the halves are what is folded")]
pub const fn fold_check(hash: u64) -> u32 {
    hash as u32 ^ (hash >> 32) as u32
}

/// The head of a run of one chunk's edits: `count` entries follow it, the last of which leaves the
/// chunk at version `last` with a hash that folds to `check`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkSection {
    pub pos: ChunkPos,
    pub count: u8,
    pub last: u32,
    pub check: u32,
}

/// One edit of a chunk section, with the chunk and the version the section gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkEntry {
    pub pos: ChunkPos,
    pub version: u32,
    pub index: u16,
    pub voxel: Voxel,
}

/// The head of a run of one column's changes of height, as `ChunkSection` is of a chunk's edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnSection {
    pub column: ColumnPos,
    pub count: u8,
    pub last: u32,
    pub check: u32,
}

/// One change of height of a column section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnEntry {
    pub column: ColumnPos,
    pub version: u32,
    pub index: u8,
    pub top: i32,
}

/// One column's plant removal run (`DESIGN-obstacles.md` §4, 12 B on the wire): `count` plants
/// (`1..=4`) fell in `column`, advancing the unified column version to `last` with folded unified
/// hash `check` and cumulative 4-bit removal mask `mask`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlantSection {
    pub column: ColumnPos,
    pub count: u8,
    pub last: u32,
    pub check: u32,
    pub mask: u8,
}

/// What an `Edits` says, in its order: each section's head and then its entries, the chunk
/// sections first, then column height sections, then plant removal sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditsRecord {
    Chunk(ChunkSection),
    Voxel(ChunkEntry),
    Column(ColumnSection),
    Top(ColumnEntry),
    Plant(PlantSection),
}

/// An `Edits` datagram being laid. Chunk, column and plant sections are taken in any order and
/// kept apart until it is finished, their places told from the chunk of the first one taken.
pub struct EditsEncoder {
    origin: ChunkPos,
    chunks: Sections,
    columns: Sections,
    plants: Sections,
}

struct Sections {
    count: u8,
    len: usize,
    bytes: [u8; SECTIONS_ROOM],
}

impl Sections {
    const EMPTY: Self = Self { count: 0, len: 0, bytes: [0; SECTIONS_ROOM] };

    fn append(&mut self, write: impl FnOnce(&mut dyn BufMut)) {
        let mut out = &mut self.bytes[self.len..];
        write(&mut out);
        self.len = SECTIONS_ROOM - out.len();
        self.count += 1;
    }
}

impl Default for EditsEncoder {
    fn default() -> Self {
        Self::new()
    }
}

impl EditsEncoder {
    pub const fn new() -> Self {
        Self {
            origin: ChunkPos::new(0, 0, 0),
            chunks: Sections::EMPTY,
            columns: Sections::EMPTY,
            plants: Sections::EMPTY,
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.chunks.count == 0 && self.columns.count == 0 && self.plants.count == 0
    }

    /// Whether at least one plant section has already been staged into this datagram.
    pub const fn has_plants(&self) -> bool {
        self.plants.count > 0
    }

    /// Extra byte needed for the trailing `plant_count` byte if a first plant section is added.
    pub const fn plant_header_overhead(&self) -> usize {
        if self.plants.count == 0 { 1 } else { 0 }
    }

    /// Whether sections of `bytes` at the chunk column `column` can all be taken into this
    /// datagram, which an empty one says yes to if a datagram can hold them at all.
    pub fn holds(&self, column: ColumnPos, bytes: usize) -> bool {
        let near =
            self.is_empty() || (offset(self.origin.x, column.x).is_some() && offset(self.origin.z, column.z).is_some());
        let plants_hdr = usize::from(self.plants.count > 0);
        near && self.chunks.len + self.columns.len + self.plants.len + plants_hdr + bytes <= SECTIONS_ROOM
    }

    /// The offsets of `pos` from the origin, which `pos` becomes when nothing has been taken; `None`
    /// where `bytes` find no room or the place is too far.
    fn place(&mut self, pos: ChunkPos, bytes: usize) -> Option<[i8; 3]> {
        if !self.holds(pos.column(), bytes) {
            return None;
        }
        if self.is_empty() {
            self.origin = pos;
        }
        let origin = self.origin;
        Some([offset(origin.x, pos.x)?, offset(origin.y, pos.y)?, offset(origin.z, pos.z)?])
    }

    /// Takes a chunk's section, its `count` entries being `entries`; false where it does not fit.
    pub fn chunk(&mut self, section: ChunkSection, entries: impl Iterator<Item = (u16, Voxel)>) -> bool {
        let count = usize::from(section.count);
        debug_assert!((1..=MAX_SECTION_EDITS).contains(&count), "a section of {count} edits");
        let Some([x, y, z]) = self.place(section.pos, chunk_section_bytes(count)) else { return false };
        self.chunks.append(|out| {
            out.put_i8(x);
            out.put_i8(y);
            out.put_i8(z);
            out.put_u8(section.count);
            out.put_u32_le(section.last);
            out.put_u32_le(section.check);
            for (index, voxel) in entries.take(count) {
                out.put_u16_le(index);
                out.put_u16_le(voxel.bits());
            }
        });
        true
    }

    /// Takes a column's section, its `count` entries being `entries`; false where it does not fit.
    pub fn column(&mut self, section: ColumnSection, entries: impl Iterator<Item = (u8, i32)>) -> bool {
        let count = usize::from(section.count);
        debug_assert!((1..=MAX_SECTION_EDITS).contains(&count), "a section of {count} edits");
        // A column has no height, so as the first section it puts the origin's at 0.
        let height = if self.is_empty() { 0 } else { self.origin.y };
        let at = ChunkPos::new(section.column.x, height, section.column.z);
        let Some([x, _, z]) = self.place(at, column_section_bytes(count)) else { return false };
        self.columns.append(|out| {
            out.put_i8(x);
            out.put_i8(z);
            out.put_u8(section.count);
            out.put_u32_le(section.last);
            out.put_u32_le(section.check);
            for (index, top) in entries.take(count) {
                out.put_u8(index);
                out.put_i16_le(i16::try_from(top).expect("a top is within the world's height"));
            }
        });
        true
    }

    /// Takes a section of `run`, one chunk's edits, each a version on from the one before.
    pub fn chunk_run(&mut self, run: &[EditEvent]) -> bool {
        let last = run.last().expect("a run of edits");
        debug_assert!(run.windows(2).all(|two| two[0].pos == two[1].pos && two[0].version + 1 == two[1].version));
        let count = u8::try_from(run.len()).expect("a section is short");
        let section = ChunkSection { pos: last.pos, count, last: last.version, check: fold_check(last.hash) };
        self.chunk(section, run.iter().map(|edit| (edit.index, edit.voxel)))
    }

    /// Takes a section of `run`, one column's changes, each a version on from the one before.
    pub fn column_run(&mut self, run: &[ColumnEdit]) -> bool {
        let last = run.last().expect("a run of changes");
        debug_assert!(run.windows(2).all(|two| two[0].column == two[1].column && two[0].version + 1 == two[1].version));
        let count = u8::try_from(run.len()).expect("a section is short");
        let section = ColumnSection { column: last.column, count, last: last.version, check: fold_check(last.hash) };
        self.column(section, run.iter().map(|change| (change.index, change.top)))
    }

    /// Takes one column's plant removal run (`12 B`); false where it does not fit.
    pub fn plant(&mut self, section: PlantSection) -> bool {
        debug_assert!((1..=4).contains(&section.count), "a plant section removes 1..=4 plants");
        debug_assert!(section.mask != 0 && (section.mask & !0x0f) == 0, "plant mask uses bits 0..4");
        debug_assert!(u32::from(section.count) <= section.mask.count_ones());
        let height = if self.is_empty() { 0 } else { self.origin.y };
        let at = ChunkPos::new(section.column.x, height, section.column.z);
        let need = PLANT_SECTION_BYTES + self.plant_header_overhead();
        let Some([x, _, z]) = self.place(at, need) else { return false };
        self.plants.append(|out| {
            out.put_i8(x);
            out.put_i8(z);
            out.put_u8(section.count);
            out.put_u32_le(section.last);
            out.put_u32_le(section.check);
            out.put_u8(section.mask);
        });
        true
    }

    /// Writes the datagram of the sections taken, and starts the next one empty.
    pub fn finish(&mut self, out: &mut impl BufMut) {
        out.put_u8(Tag::Edits as u8);
        put_pos(out, self.origin);
        out.put_u8(self.chunks.count);
        let col_byte = self.columns.count | if self.plants.count > 0 { COLUMNS_HAS_PLANTS } else { 0 };
        out.put_u8(col_byte);
        out.put_slice(&self.chunks.bytes[..self.chunks.len]);
        out.put_slice(&self.columns.bytes[..self.columns.len]);
        if self.plants.count > 0 {
            out.put_u8(self.plants.count);
            out.put_slice(&self.plants.bytes[..self.plants.len]);
        }
        (self.chunks.count, self.chunks.len) = (0, 0);
        (self.columns.count, self.columns.len) = (0, 0);
        (self.plants.count, self.plants.len) = (0, 0);
    }
}

/// `at` told from `origin`, where an offset can say it.
fn offset(origin: i32, at: i32) -> Option<i8> {
    at.checked_sub(origin).and_then(|apart| i8::try_from(apart).ok())
}

/// Appends an `Edits` of `records`, which are as `edits_in` yields them and fit one datagram.
pub(super) fn encode_records(out: &mut impl BufMut, records: &[EditsRecord]) {
    let mut encoder = EditsEncoder::new();
    let mut rest = records;
    while let Some((head, after)) = rest.split_first() {
        let taken = match *head {
            EditsRecord::Chunk(section) => {
                let (entries, after) = after.split_at(usize::from(section.count));
                rest = after;
                encoder.chunk(
                    section,
                    entries.iter().map(|record| match record {
                        EditsRecord::Voxel(entry) => (entry.index, entry.voxel),
                        _ => unreachable!("a chunk section's entries follow it"),
                    }),
                )
            }
            EditsRecord::Column(section) => {
                let (entries, after) = after.split_at(usize::from(section.count));
                rest = after;
                encoder.column(
                    section,
                    entries.iter().map(|record| match record {
                        EditsRecord::Top(entry) => (entry.index, entry.top),
                        _ => unreachable!("a column section's entries follow it"),
                    }),
                )
            }
            EditsRecord::Plant(section) => {
                rest = after;
                encoder.plant(section)
            }
            EditsRecord::Voxel(_) | EditsRecord::Top(_) => unreachable!("an entry follows its section"),
        };
        assert!(taken, "the sections of one datagram");
    }
    encoder.finish(out);
}

/// Reads the sections of an `Edits` one record at a time.
#[derive(Clone, Copy)]
struct Records<'a> {
    reader: Reader<'a>,
    origin: ChunkPos,
    /// The chunk sections, column sections, and plant sections not yet read.
    sections: [u8; 3],
    /// Whether a trailing `plant_count` byte still needs to be read once chunks and columns finish.
    plants_pending: bool,
    open: Open,
}

/// Bytes that are no record of an `Edits`.
struct Malformed;

/// The section whose entries are being read.
#[derive(Clone, Copy)]
enum Open {
    None,
    Chunk { section: ChunkSection, read: u8 },
    Column { section: ColumnSection, read: u8 },
}

impl Records<'_> {
    /// The next record; `None` past the last.
    fn read(&mut self) -> Result<Option<EditsRecord>, Malformed> {
        match self.open {
            Open::Chunk { section, read } if read < section.count => {
                self.open = Open::Chunk { section, read: read + 1 };
                let index = self.reader.u16().filter(|&index| usize::from(index) < VOLUME).ok_or(Malformed)?;
                let voxel = self.reader.u16().and_then(Voxel::from_bits).ok_or(Malformed)?;
                let version = section.last - u32::from(section.count - 1 - read);
                Ok(Some(EditsRecord::Voxel(ChunkEntry { pos: section.pos, version, index, voxel })))
            }
            Open::Column { section, read } if read < section.count => {
                self.open = Open::Column { section, read: read + 1 };
                let index = self.reader.u8().ok_or(Malformed)?;
                let top = self.reader.i16().map(i32::from).filter(|top| (NO_TOP..MAX_Y).contains(top));
                let version = section.last - u32::from(section.count - 1 - read);
                let top = top.ok_or(Malformed)?;
                Ok(Some(EditsRecord::Top(ColumnEntry { column: section.column, version, index, top })))
            }
            _ => self.head(),
        }
    }

    fn head(&mut self) -> Result<Option<EditsRecord>, Malformed> {
        let origin = self.origin;
        let along = |reader: &mut Reader, origin: i32| {
            reader.i8().and_then(|by| origin.checked_add(i32::from(by))).ok_or(Malformed)
        };
        if self.sections[0] > 0 {
            self.sections[0] -= 1;
            let reader = &mut self.reader;
            let pos = ChunkPos::new(along(reader, origin.x)?, along(reader, origin.y)?, along(reader, origin.z)?);
            let (count, last, check) = run(reader).ok_or(Malformed)?;
            let pos = Some(pos).filter(|pos| pos.in_world()).ok_or(Malformed)?;
            let section = ChunkSection { pos, count, last, check };
            self.open = Open::Chunk { section, read: 0 };
            Ok(Some(EditsRecord::Chunk(section)))
        } else if self.sections[1] > 0 {
            self.sections[1] -= 1;
            let reader = &mut self.reader;
            let column = ColumnPos::new(along(reader, origin.x)?, along(reader, origin.z)?);
            let (count, last, check) = run(reader).ok_or(Malformed)?;
            let column = Some(column).filter(|at| at.in_world()).ok_or(Malformed)?;
            let section = ColumnSection { column, count, last, check };
            self.open = Open::Column { section, read: 0 };
            Ok(Some(EditsRecord::Column(section)))
        } else {
            if self.plants_pending {
                self.plants_pending = false;
                let count = self.reader.u8().ok_or(Malformed)?;
                if count == 0 {
                    return Err(Malformed);
                }
                self.sections[2] = count;
            }
            if self.sections[2] > 0 {
                self.sections[2] -= 1;
                let reader = &mut self.reader;
                let column = ColumnPos::new(along(reader, origin.x)?, along(reader, origin.z)?);
                let count = reader.u8().ok_or(Malformed)?;
                let last = reader.u32().ok_or(Malformed)?;
                let check = reader.u32().ok_or(Malformed)?;
                let mask = reader.u8().ok_or(Malformed)?;
                let valid = column.in_chunk_world()
                    && (1..=4).contains(&count)
                    && last >= u32::from(count)
                    && mask != 0
                    && (mask & !0x0f) == 0
                    && u32::from(count) <= mask.count_ones();
                if !valid {
                    return Err(Malformed);
                }
                self.open = Open::None;
                Ok(Some(EditsRecord::Plant(PlantSection { column, count, last, check, mask })))
            } else {
                Ok(None)
            }
        }
    }
}

/// A section's count, last version and check: at least one edit, at most a section's, and no more
/// than the versions there have been.
fn run(reader: &mut Reader) -> Option<(u8, u32, u32)> {
    let (count, last, check) = (reader.u8()?, reader.u32()?, reader.u32()?);
    let edits = (1..=MAX_SECTION_EDITS).contains(&usize::from(count)) && last >= u32::from(count);
    edits.then_some((count, last, check))
}

/// The records of an `Edits`, read in place; `None` unless `bytes` is exactly one. The whole of it
/// is checked before the first is yielded, so what is returned never ends in the middle.
pub fn edits_in(bytes: &[u8]) -> Option<impl Iterator<Item = EditsRecord> + '_> {
    let mut reader = Reader(bytes);
    (Tag::from_byte(reader.u8()?)? == Tag::Edits && bytes.len() <= MAX_DATAGRAM_BYTES).then_some(())?;
    let origin = reader.pos()?;
    let chunk_sections = reader.u8()?;
    let col_byte = reader.u8()?;
    let plants_pending = (col_byte & COLUMNS_HAS_PLANTS) != 0;
    let col_sections = col_byte & !COLUMNS_HAS_PLANTS;
    (chunk_sections != 0 || col_sections != 0 || plants_pending).then_some(())?;
    let records =
        Records { reader, origin, sections: [chunk_sections, col_sections, 0], plants_pending, open: Open::None };
    let mut check = records;
    while check.read().ok()?.is_some() {}
    check.reader.0.is_empty().then_some(())?;
    let mut records = records;
    Some(std::iter::from_fn(move || records.read().ok().expect("the records were checked")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Message;
    use crate::world::voxel::{RampMode, Voxel};

    const HERE: ChunkPos = ChunkPos::new(10, -2, -7);

    fn event(pos: ChunkPos, version: u32, index: u16) -> EditEvent {
        let voxel = Voxel::new(3, RampMode::On(15)).expect("it fits");
        EditEvent { pos, version, index, voxel, hash: 0x1111_2222_3333_4444 ^ u64::from(version) }
    }

    fn change(column: ColumnPos, version: u32, index: u8) -> ColumnEdit {
        ColumnEdit { column, version, index, top: -5, hash: 0x5555_6666_7777_8888 }
    }

    fn finished(encoder: &mut EditsEncoder) -> Vec<u8> {
        let mut out = Vec::new();
        encoder.finish(&mut out);
        out
    }

    fn read(bytes: &[u8]) -> Option<Vec<EditsRecord>> {
        edits_in(bytes).map(Iterator::collect)
    }

    #[test]
    fn the_check_folds_both_halves_of_the_hash() {
        assert_eq!(fold_check(0x0000_0001_0000_0002), 3);
        assert_eq!(fold_check(0xffff_0000_0000_ffff), 0xffff_ffff);
        assert_eq!(fold_check(0x0123_4567_0123_4567), 0);
    }

    /// The layout byte by byte: a chunk's run of two and its column's change.
    #[test]
    fn runs_are_told_once_and_their_entries_read_back_with_every_version() {
        let mut encoder = EditsEncoder::new();
        let run = [event(HERE, 8, 1), event(HERE, 9, 4095)];
        assert!(encoder.chunk_run(&run));
        assert!(encoder.column_run(&[change(HERE.column(), 4, 7)]));
        let bytes = finished(&mut encoder);
        assert!(encoder.is_empty(), "finishing starts the next datagram");

        let ramp = run[0].voxel.bits().to_le_bytes();
        let mut expected = vec![26, 10, 0, 0, 0, 254, 255, 255, 255, 249, 255, 255, 255, 1, 1];
        expected.extend_from_slice(&[0, 0, 0, 2, 9, 0, 0, 0]);
        expected.extend_from_slice(&fold_check(run[1].hash).to_le_bytes());
        expected.extend_from_slice(&[1, 0, ramp[0], ramp[1], 255, 15, ramp[0], ramp[1]]);
        expected.extend_from_slice(&[0, 0, 1, 4, 0, 0, 0]);
        expected.extend_from_slice(&fold_check(0x5555_6666_7777_8888).to_le_bytes());
        expected.extend_from_slice(&[7, 251, 255]);
        assert_eq!(bytes, expected);

        let voxel = run[0].voxel;
        let column = HERE.column();
        let records = vec![
            EditsRecord::Chunk(ChunkSection { pos: HERE, count: 2, last: 9, check: fold_check(run[1].hash) }),
            EditsRecord::Voxel(ChunkEntry { pos: HERE, version: 8, index: 1, voxel }),
            EditsRecord::Voxel(ChunkEntry { pos: HERE, version: 9, index: 4095, voxel }),
            EditsRecord::Column(ColumnSection { column, count: 1, last: 4, check: fold_check(0x5555_6666_7777_8888) }),
            EditsRecord::Top(ColumnEntry { column, version: 4, index: 7, top: -5 }),
        ];
        assert_eq!(read(&bytes), Some(records.clone()));
        assert_eq!(Message::Edits(records).encode(), bytes);
    }

    #[test]
    fn thirty_two_edits_each_with_its_own_chunk_and_top_fit_one_datagram() {
        let mut encoder = EditsEncoder::new();
        let mut take = |n: i32| {
            let pos = ChunkPos::new(n * 3, n % 4, -n * 3);
            let bytes = chunk_section_bytes(1) + column_section_bytes(1);
            let held = encoder.holds(pos.column(), bytes);
            if held {
                assert!(encoder.chunk_run(&[event(pos, 1, 0)]));
                assert!(encoder.column_run(&[change(pos.column(), 1, 0)]));
            }
            held
        };
        let taken = (0..100).take_while(|&n| take(n)).count();
        assert_eq!(taken, 37, "30 bytes an edit");
        let bytes = finished(&mut encoder);
        assert_eq!(bytes.len(), 15 + 37 * 30);
        assert_eq!(read(&bytes).expect("a datagram").len(), 37 * 4);
    }

    #[test]
    fn a_section_too_far_for_an_offset_waits_for_another_datagram() {
        let far = |x, z| ChunkPos::new(HERE.x + x, HERE.y, HERE.z + z);
        let mut encoder = EditsEncoder::new();
        assert!(encoder.chunk_run(&[event(HERE, 1, 0)]));
        for (x, z) in [(127, 0), (-128, 0), (0, 127), (0, -128)] {
            assert!(encoder.chunk_run(&[event(far(x, z), 1, 0)]), "{x} {z}");
        }
        for (x, z) in [(128, 0), (-129, 0), (0, 128), (0, -129)] {
            assert!(!encoder.holds(far(x, z).column(), 16), "{x} {z}");
            assert!(!encoder.chunk_run(&[event(far(x, z), 1, 0)]), "{x} {z}");
            assert!(!encoder.column_run(&[change(far(x, z).column(), 1, 0)]), "{x} {z}");
        }
        assert_eq!(read(&finished(&mut encoder)).expect("a datagram").len(), 10);
        assert!(encoder.chunk_run(&[event(far(128, 0), 1, 0)]), "an empty one takes any place");
    }

    /// A column's section taken first puts the origin at height 0, from which every chunk of the
    /// world's height is within an offset.
    #[test]
    fn chunks_of_any_height_follow_a_column() {
        let mut encoder = EditsEncoder::new();
        assert!(encoder.column_run(&[change(HERE.column(), 1, 0)]));
        for y in [-64, 63] {
            assert!(encoder.chunk_run(&[event(ChunkPos::new(HERE.x, y, HERE.z), 1, 0)]), "{y}");
        }
        let records = read(&finished(&mut encoder)).expect("a datagram");
        let heights: Vec<_> = records
            .iter()
            .filter_map(|record| match record {
                EditsRecord::Chunk(section) => Some(section.pos.y),
                _ => None,
            })
            .collect();
        assert_eq!(heights, [-64, 63]);
    }

    #[test]
    fn whatever_is_not_an_edits_is_refused_whole() {
        let mut encoder = EditsEncoder::new();
        assert!(encoder.chunk_run(&[event(HERE, 9, 1)]));
        assert!(encoder.column_run(&[change(HERE.column(), 9, 1)]));
        let good = finished(&mut encoder);
        assert!(read(&good).is_some());

        let chunk = HEADER_BYTES;
        let voxel = chunk + CHUNK_SECTION_BYTES;
        let column = voxel + CHUNK_ENTRY_BYTES;
        let top = column + COLUMN_SECTION_BYTES;
        let with = |at: usize, bytes: &[u8]| {
            let mut bad = good.clone();
            bad[at..at + bytes.len()].copy_from_slice(bytes);
            bad
        };
        let cases = [
            ("short", good[..good.len() - 1].to_vec()),
            ("long", [good.as_slice(), &[0]].concat()),
            ("another tag", with(0, &[6])),
            ("no section", [&good[..HEADER_BYTES - 2], &[0, 0]].concat()),
            ("a section more than there is", with(HEADER_BYTES - 2, &[2, 1])),
            ("a chunk count of 0", with(chunk + 3, &[0])),
            ("a column count of 0", with(column + 2, &[0])),
            ("a chunk version under its count", with(chunk + 4, &0_u32.to_le_bytes())),
            ("a column version under its count", with(column + 3, &0_u32.to_le_bytes())),
            ("an index past the chunk", with(voxel, &4096_u16.to_le_bytes())),
            ("no voxel's word", with(voxel + 2, &0x8801_u16.to_le_bytes())),
            ("a top above the world", with(top + 1, &i16::MAX.to_le_bytes())),
            ("a chunk above the world", with(1 + 4, &100_i32.to_le_bytes())),
            ("a chunk past the origin's range", with(1, &i32::MAX.to_le_bytes())),
            ("a column past the world", with(1, &(-200_000_000_i32).to_le_bytes())),
        ];
        for (name, bytes) in cases {
            assert!(read(&bytes).is_none(), "{name}");
            assert_eq!(Message::decode(&bytes), None, "{name}");
        }
    }

    /// A count past a section's is refused even where the datagram holds that many.
    #[test]
    fn a_section_of_more_than_its_most_is_refused() {
        let run: Vec<_> = (1..=32).map(|version| event(HERE, version, 0)).collect();
        let mut encoder = EditsEncoder::new();
        assert!(encoder.chunk_run(&run));
        let mut bytes = finished(&mut encoder);
        assert_eq!(read(&bytes).expect("a full section").len(), 33);
        bytes[HEADER_BYTES + 3] = 33;
        bytes[HEADER_BYTES + 4..HEADER_BYTES + 8].copy_from_slice(&33_u32.to_le_bytes());
        bytes.extend_from_slice(&[0; CHUNK_ENTRY_BYTES]);
        assert!(read(&bytes).is_none());
    }

    #[test]
    fn plant_sections_round_trip_and_reject_malformed_bytes() {
        let mut encoder = EditsEncoder::new();
        let plant = PlantSection { column: HERE.column(), count: 2, last: 5, check: 0x1234_5678, mask: 0b0101 };
        assert!(encoder.column_run(&[change(HERE.column(), 3, 7)]));
        assert!(encoder.plant(plant));
        let good = finished(&mut encoder);
        let expected_len = HEADER_BYTES + column_section_bytes(1) + 1 + PLANT_SECTION_BYTES;
        assert_eq!(good.len(), expected_len);
        let decoded = read(&good).expect("mixed column + plant datagram decodes");
        assert_eq!(decoded.last(), Some(&EditsRecord::Plant(plant)));
        assert_eq!(Message::Edits(decoded).encode(), good);

        // Standalone plant-only datagram (no chunk or column sections).
        let mut solo = EditsEncoder::new();
        assert!(solo.plant(plant));
        let solo_bytes = finished(&mut solo);
        assert_eq!(solo_bytes.len(), HEADER_BYTES + 1 + PLANT_SECTION_BYTES);
        assert_eq!(read(&solo_bytes), Some(vec![EditsRecord::Plant(plant)]));

        // Malformed mutations on the standalone plant datagram.
        let p_at = HEADER_BYTES + 1;
        let with = |at: usize, bytes: &[u8]| {
            let mut copy = solo_bytes.clone();
            copy[at..at + bytes.len()].copy_from_slice(bytes);
            copy
        };
        let bad_cases = [
            ("zero plant count", with(HEADER_BYTES, &[0])),
            ("count == 0", with(p_at + 2, &[0])),
            ("count == 5", with(p_at + 2, &[5])),
            ("count > mask popcount", with(p_at + 11, &[0b0001])),
            ("mask == 0", with(p_at + 11, &[0])),
            ("mask upper bits set", with(p_at + 11, &[0x15])),
            ("last < count", with(p_at + 3, &1_u32.to_le_bytes())),
            ("truncated plant", solo_bytes[..solo_bytes.len() - 1].to_vec()),
        ];
        for (name, bytes) in bad_cases {
            assert!(read(&bytes).is_none(), "{name}");
            assert_eq!(Message::decode(&bytes), None, "{name}");
        }
    }
}
