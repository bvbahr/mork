//! Explicit little-endian fields. Check compatibility in prefix order, before interpreting the
//! body. FNV-1a covers every byte except its own trailer; it detects damage, not forgery.

use std::io::{self, ErrorKind, Read, Write};
use std::num::NonZeroU32;

use mork_core::content::{HerdTable, MAX_TICK_HZ, SharedContent};
use mork_core::world::chunk::Blocks;
use mork_core::world::hash::{OFFSET_BASIS, fnv1a_step};
use mork_core::world::plants::{PlantRemovalStore, PlantRestoreError, Pool, SavedPlantRemoval};
use mork_core::world::store::ChunkStore;
use mork_core::world::voxel::Voxel;
use mork_core::world::worldgen::WORLDGEN_VERSION;
use mork_core::world::{ChunkPos, ColumnPos};

use super::{Cut, Image, Room, SavedMob, Seeds};
use crate::characters::{Character, Play};
use crate::sim::herds::{Herd, HerdId, HerdPos, MAX_HERD_QUIET_TICKS, MAX_HERD_REST_TICKS, SearchProgress};
use mork_core::actors::position::MorkPosition;
use mork_core::movement::{ActorState, MorkMovementMode, pitch_is_valid};
use mork_core::net::trust::Fingerprint;

const MAGIC: &[u8; 8] = b"MORKSAVE";
// 6: the save adds removed plant columns (13 B/record) with per-column pool provenance.
const FORMAT: u32 = 6;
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
    out.put(&u32::try_from(image.herds.rows.len()).expect("bounded herds").to_le_bytes())?;
    out.put(&image.herds.next_id.get().to_le_bytes())?;
    out.put(&HerdId::raw(image.herds.last_served).to_le_bytes())?;
    out.put(&image.tick_hz.to_le_bytes())?;
    out.put(&u32::try_from(image.plant_removals_used).expect("bounded plant removals").to_le_bytes())?;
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
        out.put(&HerdId::raw(mob.herd).to_le_bytes())?;
    }
    for herd in &image.herds.rows {
        let before = out.bytes;
        out.put(&herd.id.get().to_le_bytes())?;
        out.put(&[herd.kind])?;
        out.put(&herd.folded.to_le_bytes())?;
        for pos in [herd.place, herd.home, herd.goal] {
            out.put(&pos.x.to_le_bytes())?;
            out.put(&pos.z.to_le_bytes())?;
        }
        out.put(&herd.trips.to_le_bytes())?;
        out.put(&herd.rest_ticks.to_le_bytes())?;
        out.put(&herd.wait_ticks.to_le_bytes())?;
        out.put(&herd.search.spot.to_le_bytes())?;
        out.put(&herd.search.turn.to_le_bytes())?;
        out.put(&herd.quiet_ticks.to_le_bytes())?;
        debug_assert_eq!(out.bytes - before, Herd::ENCODED_BYTES as u64);
    }
    for entry in image.removed_plants() {
        let before = out.bytes;
        out.put(&entry.column.x.to_le_bytes())?;
        out.put(&entry.column.z.to_le_bytes())?;
        out.put(&entry.version.to_le_bytes())?;
        out.put(&[entry.packed_mask_and_pool()])?;
        debug_assert_eq!(out.bytes - before, SavedPlantRemoval::ENCODED_BYTES as u64);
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
) -> io::Result<(Image, ChunkStore, PlantRemovalStore)> {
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
    let herds = u32::from_le_bytes(input.take()?) as usize;
    let next_herd_id =
        NonZeroU32::new(u32::from_le_bytes(input.take()?)).ok_or_else(|| invalid("invalid next herd id: 0"))?;
    let last_served_herd = HerdId::from_raw(u32::from_le_bytes(input.take()?));
    if let Some(id) = last_served_herd
        && id.get() >= next_herd_id.get()
    {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            format!("last served herd id {} is not below next herd id {}", id.get(), next_herd_id.get()),
        ));
    }
    let saved_tick_hz = u32::from_le_bytes(input.take()?);
    if saved_tick_hz == 0 || saved_tick_hz > MAX_TICK_HZ {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            format!("invalid saved tick_hz {saved_tick_hz}: must be in 1..={MAX_TICK_HZ}"),
        ));
    }
    let plant_removals = u32::from_le_bytes(input.take()?) as usize;
    if rows > room.characters || mobs > room.mobs {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            format!(
                "Save needs {rows} characters and {mobs} mobs; capacity is {} and {}. Increase character or actor capacity.",
                room.characters, room.mobs
            ),
        ));
    }
    if herds > room.herds.herds {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            format!("Save needs {herds} herds; capacity is {}. Increase world.herds.max_herds.", room.herds.herds),
        ));
    }
    if plant_removals > room.plants.total() {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            format!(
                "Save needs {plant_removals} removed-plant columns; capacity is {} (dig {} + fell {}). Increase max_edited_chunks or max_felled_columns.",
                room.plants.total(),
                room.plants.dig,
                room.plants.fell
            ),
        ));
    }
    let mut image = Image::new(structural, seeds, room);
    image.cut = Cut { game_ms, stopped_at };
    image.used = count as usize;
    image.herds.next_id = next_herd_id;
    image.herds.last_served = last_served_herd;
    image.plant_removals_used = plant_removals;
    let mut store = ChunkStore::new(seeds.terrain, shared.worldgen(), &shared.table(), capacity as usize);
    let mut plants = PlantRemovalStore::new(room.plants.dig, room.plants.fell);
    read_chunks(&mut input, &mut image.chunks[..image.used], &mut store)?;
    read_characters(&mut input, &mut image.characters, rows, shared)?;
    let herd_table = shared.actors().herd_table();
    for _ in 0..mobs {
        image.mobs.push(read_mob(&mut input, shared, &herd_table)?);
    }
    read_herds(&mut input, &mut image, herds, saved_tick_hz, shared, &herd_table, room)?;
    read_plant_removals(&mut input, &mut image, &store, &mut plants, plant_removals)?;
    let mut trailer = [0; size_of::<u64>()];
    input.file.read_exact(&mut trailer)?;
    if u64::from_le_bytes(trailer) != input.checksum {
        return Err(invalid("world checksum mismatch"));
    }
    if input.file.read(&mut [0])? != 0 {
        return Err(invalid("unexpected data after world checksum"));
    }
    Ok((image, store, plants))
}

fn read_chunks(
    input: &mut Stream<impl Read>,
    chunks: &mut [mork_core::world::store::SavedChunk],
    store: &mut ChunkStore,
) -> io::Result<()> {
    let mut scratch: Scratch = [0; size_of::<Blocks>()];
    for chunk in chunks {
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
    Ok(())
}

fn read_plant_removals(
    input: &mut Stream<impl Read>,
    image: &mut Image,
    store: &ChunkStore,
    plants: &mut PlantRemovalStore,
    count: usize,
) -> io::Result<()> {
    for slot in &mut image.plant_removals[..count] {
        let column = ColumnPos::new(i32::from_le_bytes(input.take()?), i32::from_le_bytes(input.take()?));
        let version = u32::from_le_bytes(input.take()?);
        let [mask_and_pool] = input.take()?;
        let (mask, pool) = Pool::from_packed(mask_and_pool).ok_or_else(|| {
            io::Error::new(
                ErrorKind::InvalidData,
                format!("invalid plant removal column {column:?}: bad mask/pool byte {mask_and_pool:#04x}"),
            )
        })?;
        // DigReserve entries are only written when an edited chunk clears a support voxel inside
        // that same column, and edited chunks are never removed from `ChunkStore`.
        if pool == Pool::DigReserve && !store.has_edited_column(column) {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                format!("invalid plant removal column {column:?}: DigReserve without an edited chunk in that column"),
            ));
        }
        let saved = SavedPlantRemoval { column, version, mask, pool };
        plants.restore(saved).map_err(|why| {
            let extra = match why {
                PlantRestoreError::DigPoolFull => " (Increase max_edited_chunks)",
                PlantRestoreError::FellingPoolFull => " (Increase max_felled_columns)",
                _ => "",
            };
            io::Error::new(ErrorKind::InvalidData, format!("invalid plant removal column {column:?}: {why:?}{extra}"))
        })?;
        *slot = saved;
    }
    Ok(())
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

fn read_mob(input: &mut Stream<impl Read>, shared: &SharedContent, herd_table: &HerdTable) -> io::Result<SavedMob> {
    let [kind] = input.take()?;
    if usize::from(kind) >= shared.actors().kinds.len() {
        return Err(invalid("unknown mob kind"));
    }
    if kind == shared.actors().player_kind() {
        return Err(invalid("saved mob kind is the players'"));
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
        // Modes only movement enters are never saved: a mob is written standing (`ActorState::unattached`).
        .filter(|mode| *mode != MorkMovementMode::Climb && !mode.lies())
        .ok_or_else(|| invalid("invalid mob mode"))?;
    let herd = HerdId::from_raw(u32::from_le_bytes(input.take()?));
    if herd.is_some() && herd_table.of(kind).is_none() {
        return Err(invalid("saved mob belongs to a herd but its kind has no herd entry"));
    }
    Ok(SavedMob {
        kind,
        state: ActorState { position, velocity, grounded, yaw, pitch, mode, ..ActorState::default() },
        herd,
    })
}

fn read_herd_pos(input: &mut Stream<impl Read>, label: &'static str) -> io::Result<HerdPos> {
    let pos = HerdPos { x: i64::from_le_bytes(input.take()?), z: i64::from_le_bytes(input.take()?) };
    if !pos.in_world() {
        return Err(io::Error::new(ErrorKind::InvalidData, format!("herd {label} is out of world bounds")));
    }
    Ok(pos)
}

/// Converts a saved tick count from `from_hz` to `to_hz`, rounded to nearest and clamped to `max`.
/// Exact when `from_hz == to_hz`.
fn scale_ticks(ticks: u32, from_hz: u32, to_hz: u32, max: u32) -> u32 {
    if from_hz == to_hz {
        return ticks;
    }
    let scaled = (u64::from(ticks) * u64::from(to_hz) + u64::from(from_hz) / 2) / u64::from(from_hz);
    u32::try_from(scaled.min(u64::from(max))).expect("clamped to u32")
}

fn read_herds(
    input: &mut Stream<impl Read>,
    image: &mut Image,
    count: usize,
    saved_tick_hz: u32,
    shared: &SharedContent,
    herd_table: &HerdTable,
    room: Room,
) -> io::Result<()> {
    let next_id = image.herds.next_id;
    for _ in 0..count {
        let id = HerdId::from_raw(u32::from_le_bytes(input.take()?)).ok_or_else(|| invalid("invalid herd id: 0"))?;
        if id.get() >= next_id.get() {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                format!("herd id {} is not below next herd id {}", id.get(), next_id.get()),
            ));
        }
        if image.herds.rows.iter().any(|existing| existing.id == id) {
            return Err(io::Error::new(ErrorKind::InvalidData, format!("duplicate herd id {}", id.get())));
        }
        if let Some(prev) = image.herds.rows.last()
            && id < prev.id
        {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                format!("herd id {} is out of order after {}", id.get(), prev.id.get()),
            ));
        }
        let [kind] = input.take()?;
        if usize::from(kind) >= shared.actors().kinds.len() {
            return Err(invalid("unknown herd kind"));
        }
        if herd_table.of(kind).is_none() {
            return Err(invalid("saved herd kind has no herd entry"));
        }
        let folded = u16::from_le_bytes(input.take()?);
        let place = read_herd_pos(input, "place")?;
        let home = read_herd_pos(input, "home")?;
        let goal = read_herd_pos(input, "goal")?;
        let trips = u32::from_le_bytes(input.take()?);
        let rest_ticks = u32::from_le_bytes(input.take()?);
        if rest_ticks > MAX_HERD_REST_TICKS {
            return Err(invalid("herd rest_ticks is out of bounds"));
        }
        let wait_ticks = u32::from_le_bytes(input.take()?);
        let search =
            SearchProgress { spot: u32::from_le_bytes(input.take()?), turn: u32::from_le_bytes(input.take()?) };
        let quiet_ticks = u32::from_le_bytes(input.take()?);
        if quiet_ticks > MAX_HERD_QUIET_TICKS {
            return Err(invalid("herd quiet_ticks is out of bounds"));
        }
        let rest_ticks = scale_ticks(rest_ticks, saved_tick_hz, room.tick_hz, MAX_HERD_REST_TICKS);
        let wait_ticks = scale_ticks(wait_ticks, saved_tick_hz, room.tick_hz, u32::MAX);
        let quiet_ticks = scale_ticks(quiet_ticks, saved_tick_hz, room.tick_hz, MAX_HERD_QUIET_TICKS);
        image.herds.rows.push(Herd {
            place,
            home,
            goal,
            id,
            trips,
            rest_ticks,
            wait_ticks,
            search,
            quiet_ticks,
            folded,
            kind,
        });
    }
    check_herd_members(&image.herds.rows, &image.mobs, room)
}

fn check_herd_members(rows: &[Herd], mobs: &[SavedMob], room: Room) -> io::Result<()> {
    for mob in mobs {
        let Some(id) = mob.herd else { continue };
        let Some(herd) = rows.iter().find(|row| row.id == id) else {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                format!("live mob belongs to missing herd {}", id.get()),
            ));
        };
        if herd.kind != mob.kind {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                format!("live mob kind {} does not match herd {} kind {}", mob.kind, id.get(), herd.kind),
            ));
        }
    }
    let mut total_members: u64 = 0;
    for herd in rows {
        let live = mobs.iter().filter(|mob| mob.herd == Some(herd.id)).count() as u64;
        let members = u64::from(herd.folded) + live;
        if members == 0 {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                format!("herd {} has 0 folded and 0 live members", herd.id.get()),
            ));
        }
        if members > u64::from(room.herds.per_herd) {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                format!(
                    "Save has herd {} with {members} members; capacity is {}. Increase world.herds.max_per_herd.",
                    herd.id.get(),
                    room.herds.per_herd
                ),
            ));
        }
        total_members += members;
    }
    if total_members > u64::from(room.herds.members) {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            format!(
                "Save needs {total_members} herd members; capacity is {}. Increase world.herds.max_members.",
                room.herds.members
            ),
        ));
    }
    Ok(())
}
