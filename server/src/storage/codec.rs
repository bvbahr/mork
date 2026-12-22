//! Explicit little-endian fields. Check compatibility in prefix order, before interpreting the
//! body. FNV-1a covers every byte except its own trailer; it detects damage, not forgery.

use std::io::{self, ErrorKind, Read, Write};

use mork_core::content::SharedContent;
use mork_core::world::ChunkPos;
use mork_core::world::chunk::Blocks;
use mork_core::world::hash::{OFFSET_BASIS, fnv1a_step};
use mork_core::world::store::ChunkStore;
use mork_core::world::voxel::Voxel;
use mork_core::world::worldgen::WORLDGEN_VERSION;

use super::{Cut, Image, Room, SavedMob, Seeds};
use crate::characters::{Character, Play};
use mork_core::actors::position::MorkPosition;
use mork_core::movement::{ActorState, MorkMovementMode, pitch_is_valid};
use mork_core::net::trust::Fingerprint;

const MAGIC: &[u8; 8] = b"MORKSAVE";
// 3: a voxel's word holds its ramp mode, and a dig of an older save would read as never marked.
const FORMAT: u32 = 3;
// One chunk's worth of voxels on the codec's stack regardless of the store capacity.
type Scratch = [u8; size_of::<Blocks>()];

struct Stream<T> {
    file: T,
    checksum: u64,
    bytes: u64,
}

impl<T> Stream<T> {
    fn include(&mut self, bytes: &[u8]) {
        self.bytes += bytes.len() as u64;
        self.checksum = bytes.iter().copied().fold(self.checksum, fnv1a_step);
    }
}

impl<T: Write> Stream<T> {
    fn put_position(&mut self, position: MorkPosition) -> io::Result<()> {
        for axis in position.chunk {
            self.put(&axis.to_le_bytes())?;
        }
        for offset in position.offset {
            self.put(&offset.to_le_bytes())?;
        }
        Ok(())
    }

    fn put(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.file.write_all(bytes)?;
        self.include(bytes);
        Ok(())
    }
}

impl<T: Read> Stream<T> {
    fn position(&mut self) -> io::Result<MorkPosition> {
        let mut position = MorkPosition::default();
        for axis in &mut position.chunk {
            *axis = i32::from_le_bytes(self.take()?);
        }
        for offset in &mut position.offset {
            *offset = f32::from_le_bytes(self.take()?);
        }
        let [x, y, z] = position.chunk;
        if !position.is_valid() || !ChunkPos::new(x, y, z).in_world() {
            return Err(invalid("invalid actor position"));
        }
        Ok(position)
    }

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

pub(super) fn write(file: impl Write, image: &Image, partial: impl FnOnce() -> io::Result<()>) -> io::Result<u64> {
    let mut out = Stream { file, checksum: OFFSET_BASIS, bytes: 0 };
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
    let characters = &image.characters;
    out.put(&u32::try_from(characters.rows.len()).expect("bounded rows").to_le_bytes())?;
    out.put(&u32::try_from(image.mobs.len()).expect("bounded actors").to_le_bytes())?;
    partial()?;
    let mut scratch: Scratch = [0; size_of::<Blocks>()];
    for chunk in &image.chunks[..image.used] {
        for axis in [chunk.pos.x, chunk.pos.y, chunk.pos.z] {
            out.put(&axis.to_le_bytes())?;
        }
        out.put(&chunk.version.to_le_bytes())?;
        for (pair, voxel) in scratch.as_chunks_mut::<2>().0.iter_mut().zip(chunk.blocks.iter()) {
            *pair = voxel.bits().to_le_bytes();
        }
        out.put(&scratch)?;
    }
    for (id, row) in characters.rows.iter().enumerate() {
        out.put(&row.player.0)?;
        out.put_position(row.position)?;
        out.put(&row.yaw.to_le_bytes())?;
        out.put(&row.played.seconds.to_le_bytes())?;
        let fraction = row.played.fraction.map(u16::to_le_bytes);
        out.put(fraction.as_flattened())?;
        out.put(&characters.items[id * characters.slots..][..characters.slots])?;
        out.put(&[characters.hands[id]])?;
    }
    for mob in &image.mobs {
        let state = mob.state;
        out.put(&[mob.kind])?;
        out.put_position(state.position)?;
        for speed in state.velocity {
            out.put(&speed.to_le_bytes())?;
        }
        out.put(&[u8::from(state.grounded)])?;
        out.put(&state.yaw.to_le_bytes())?;
        out.put(&state.pitch.to_le_bytes())?;
        out.put(&(state.mode as u32).to_le_bytes())?;
    }
    let trailer = out.checksum.to_le_bytes();
    out.file.write_all(&trailer)?;
    Ok(out.bytes + trailer.len() as u64)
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
    room: Room,
) -> io::Result<(Image, ChunkStore)> {
    let mut input = Stream { file, checksum: OFFSET_BASIS, bytes: 0 };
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
    let capacity = room.chunks;
    if count > capacity {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            format!("Save needs {count} edited chunks; capacity is {capacity}. Increase max_edited_chunks."),
        ));
    }
    let rows = u32::from_le_bytes(input.take()?) as usize;
    let mobs = u32::from_le_bytes(input.take()?) as usize;
    if rows > room.characters || mobs > room.mobs {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            format!(
                "Save needs {rows} characters and {mobs} mobs; capacity is {} and {}. Increase character or actor capacity.",
                room.characters, room.mobs
            ),
        ));
    }
    let mut image = Image::new(structural, seeds, room);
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
        for (voxel, pair) in chunk.blocks.iter_mut().zip(scratch.as_chunks::<2>().0) {
            let bits = u16::from_le_bytes(*pair);
            *voxel = Voxel::from_bits(bits).ok_or_else(|| {
                let why = format!("invalid chunk {:?}: {bits:#06x} is no voxel", chunk.pos);
                io::Error::new(ErrorKind::InvalidData, why)
            })?;
        }
        store
            .restore(chunk)
            .map_err(|why| io::Error::new(ErrorKind::InvalidData, format!("invalid chunk {:?}: {why:?}", chunk.pos)))?;
    }
    read_characters(&mut input, &mut image.characters, rows, shared)?;
    for _ in 0..mobs {
        image.mobs.push(read_mob(&mut input, shared)?);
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

fn read_characters(
    input: &mut Stream<impl Read>,
    characters: &mut crate::characters::SavedCharacters,
    rows: usize,
    shared: &SharedContent,
) -> io::Result<()> {
    let slots = characters.slots;
    for id in 0..rows {
        let fingerprint = Fingerprint(input.take()?);
        let position = input.position()?;
        let yaw = u16::from_le_bytes(input.take()?);
        let mut played = Play { seconds: u64::from_le_bytes(input.take()?), ..Play::ZERO };
        let mut digits = played.fraction.map(u16::to_le_bytes);
        input.fill(digits.as_flattened_mut())?;
        played.fraction = digits.map(u16::from_le_bytes);
        if !played.valid() || characters.rows.iter().any(|row| row.player == fingerprint) {
            return Err(invalid("invalid duration or duplicate saved character"));
        }
        let items = &mut characters.items[id * slots..][..slots];
        input.fill(items)?;
        let [hand] = input.take()?;
        if usize::from(hand) >= slots || items.iter().any(|&item| usize::from(item) > shared.items().kinds.len()) {
            return Err(invalid("invalid character kit or hand"));
        }
        characters.hands[id] = hand;
        characters.rows.push(Character { player: fingerprint, position, yaw, played });
    }
    Ok(())
}

fn read_mob(input: &mut Stream<impl Read>, shared: &SharedContent) -> io::Result<SavedMob> {
    let [kind] = input.take()?;
    let Some(actor) = shared.actors().kinds.values().nth(usize::from(kind)) else {
        return Err(invalid("unknown mob kind"));
    };
    if actor.hunt.is_none() || actor.sight.is_none() {
        return Err(invalid("saved mob kind has no hunt or sight"));
    }
    let position = input.position()?;
    let mut velocity = [0.0; 3];
    for speed in &mut velocity {
        *speed = f32::from_le_bytes(input.take()?);
        if !speed.is_finite() {
            return Err(invalid("invalid mob velocity"));
        }
    }
    let grounded = match input.take()? {
        [0] => false,
        [1] => true,
        _ => return Err(invalid("invalid mob footing")),
    };
    let yaw = u16::from_le_bytes(input.take()?);
    let pitch = i16::from_le_bytes(input.take()?);
    if !pitch_is_valid(pitch) {
        return Err(invalid("invalid mob pitch"));
    }
    // Climb is never saved: a restore re-enters walking, and a mob restored in Climb would walk in a mode no ladder holds.
    let mode = MorkMovementMode::of(u32::from_le_bytes(input.take()?))
        .filter(|mode| *mode != MorkMovementMode::Climb)
        .ok_or_else(|| invalid("invalid mob mode"))?;
    Ok(SavedMob { kind, state: ActorState { position, velocity, grounded, yaw, pitch, mode, ..ActorState::default() } })
}
