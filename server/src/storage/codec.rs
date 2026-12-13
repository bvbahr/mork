//! Explicit little-endian fields. Check compatibility in prefix order, before interpreting the
//! body. FNV-1a covers every byte except its own trailer; it detects damage, not forgery.

use std::io::{self, ErrorKind, Read, Write};

use mork_core::content::SharedContent;
use mork_core::world::ChunkPos;
use mork_core::world::chunk::Blocks;
use mork_core::world::hash::{OFFSET_BASIS, fnv1a_step};
use mork_core::world::store::ChunkStore;
use mork_core::world::worldgen::WORLDGEN_VERSION;

use super::{Cut, Image, Seeds};

const MAGIC: &[u8; 8] = b"MORKSAVE";
const FORMAT: u32 = 1;
// One chunk's worth of block ids on the codec's stack regardless of the store capacity.
type Scratch = [u8; size_of::<Blocks>()];

struct Stream<T> {
    file: T,
    checksum: u64,
}

impl<T> Stream<T> {
    fn include(&mut self, bytes: &[u8]) {
        self.checksum = bytes.iter().copied().fold(self.checksum, fnv1a_step);
    }
}

impl<T: Write> Stream<T> {
    fn put(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.file.write_all(bytes)?;
        self.include(bytes);
        Ok(())
    }
}

impl<T: Read> Stream<T> {
    fn fill(&mut self, bytes: &mut [u8]) -> io::Result<()> {
        self.file.read_exact(bytes)?;
        self.include(bytes);
        Ok(())
    }

    fn take<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let mut bytes = [0; N];
        self.fill(&mut bytes)?;
        Ok(bytes)
    }
}

pub(super) fn write(file: impl Write, image: &Image, partial: impl FnOnce()) -> io::Result<()> {
    let mut out = Stream { file, checksum: OFFSET_BASIS };
    out.put(MAGIC)?;
    out.put(&FORMAT.to_le_bytes())?;
    out.put(&WORLDGEN_VERSION.to_le_bytes())?;
    out.put(&image.structural.to_le_bytes())?;
    out.put(&image.seeds.terrain.to_le_bytes())?;
    out.put(&image.seeds.secret.to_le_bytes())?;
    out.put(&image.cut.game_ms.to_le_bytes())?;
    out.put(&[u8::from(image.cut.stopped_at.is_some())])?;
    out.put(&image.cut.stopped_at.unwrap_or_default().to_le_bytes())?;
    out.put(&u32::try_from(image.used).expect("capacity is a u32").to_le_bytes())?;
    partial();
    let mut scratch: Scratch = [0; size_of::<Blocks>()];
    for chunk in &image.chunks[..image.used] {
        for axis in [chunk.pos.x, chunk.pos.y, chunk.pos.z] {
            out.put(&axis.to_le_bytes())?;
        }
        out.put(&chunk.version.to_le_bytes())?;
        for (pair, id) in scratch.as_chunks_mut::<2>().0.iter_mut().zip(chunk.blocks.iter()) {
            *pair = id.to_le_bytes();
        }
        out.put(&scratch)?;
    }
    out.file.write_all(&out.checksum.to_le_bytes())
}

fn invalid(reason: &'static str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, reason)
}

fn check(field: &str, saved: u64, expected: u64) -> io::Result<()> {
    if saved != expected {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            format!(
                "The world's {field} differs (saved {saved}, expected {expected}). Use matching server and content or a separate data folder."
            ),
        ));
    }
    Ok(())
}

pub(super) fn read(
    file: impl Read,
    shared: &SharedContent,
    structural: u64,
    capacity: u32,
) -> io::Result<(Image, ChunkStore)> {
    let mut input = Stream { file, checksum: OFFSET_BASIS };
    if &input.take()? != MAGIC {
        return Err(invalid("not a world save"));
    }
    check("save format", u32::from_le_bytes(input.take()?).into(), FORMAT.into())?;
    check("worldgen version", u32::from_le_bytes(input.take()?).into(), WORLDGEN_VERSION.into())?;
    check("structural content identity", u64::from_le_bytes(input.take()?), structural)?;
    let seeds = Seeds { terrain: u64::from_le_bytes(input.take()?), secret: u64::from_le_bytes(input.take()?) };
    let game_ms = u64::from_le_bytes(input.take()?);
    let stopped_at = match (input.take()?, u64::from_le_bytes(input.take()?)) {
        ([0], 0) => None,
        ([1], time) => Some(time),
        _ => return Err(invalid("invalid clean stop timestamp")),
    };
    let count = u32::from_le_bytes(input.take()?);
    if count > capacity {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            format!("Save needs {count} edited chunks; capacity is {capacity}. Increase max_edited_chunks."),
        ));
    }
    let mut image = Image::new(structural, seeds, capacity as usize);
    image.cut = Cut { game_ms, stopped_at };
    image.used = count as usize;
    let mut store = ChunkStore::new(seeds.terrain, shared.worldgen(), shared.table().kinds, capacity as usize);
    let mut scratch: Scratch = [0; size_of::<Blocks>()];
    for chunk in &mut image.chunks[..image.used] {
        chunk.pos = ChunkPos::new(
            i32::from_le_bytes(input.take()?),
            i32::from_le_bytes(input.take()?),
            i32::from_le_bytes(input.take()?),
        );
        chunk.version = u32::from_le_bytes(input.take()?);
        input.fill(&mut scratch)?;
        for (id, pair) in chunk.blocks.iter_mut().zip(scratch.as_chunks::<2>().0) {
            *id = u16::from_le_bytes(*pair);
        }
        store
            .restore(chunk)
            .map_err(|why| io::Error::new(ErrorKind::InvalidData, format!("invalid chunk {:?}: {why:?}", chunk.pos)))?;
    }
    let mut trailer = [0; size_of::<u64>()];
    input.file.read_exact(&mut trailer)?;
    if u64::from_le_bytes(trailer) != input.checksum {
        return Err(invalid("world checksum mismatch"));
    }
    if input.file.read(&mut [0])? != 0 {
        return Err(invalid("unexpected data after world checksum"));
    }
    Ok((image, store))
}
