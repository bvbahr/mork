use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use mork_core::content::ServerLocal;
use mork_core::world::VoxelPos;
use mork_core::world::block::AIR;
use mork_core::world::chunk::air;
use mork_core::world::hash::{OFFSET_BASIS, fnv1a_step};
use mork_core::world::slope::{Ground, Ramps};
use mork_core::world::store::{EditError, generated_chunk};
use mork_core::world::voxel::{RampMode, Voxel};
use mork_test_support::{Scratch, thread_allocations, thread_live_bytes};

use super::*;
use crate::block::{test_block, test_shared};

const ROOM: Room =
    Room { chunks: 2, characters: 2, slots: 3, mobs: 2, herds: HerdRoom::NONE, plants: PlantRoom::NONE, tick_hz: 30 };
const OLD: Cut = Cut { game_ms: 123, stopped_at: None };
const NEW: Cut = Cut { game_ms: 456, stopped_at: Some(0) };
const PLACES: [VoxelPos; 2] = [VoxelPos::new(33, 100, -1), VoxelPos::new(-7, 100, 0)];

fn seeds() -> Seeds {
    Seeds { terrain: 97, secret: 23 }
}

fn existing() -> Seeds {
    panic!("a committed world cannot become a new one")
}

fn open(folder: &Path) -> (WorldFile, ChunkStore, PlantRemovalStore) {
    WorldFile::open(folder, test_shared(), ROOM, existing).expect("reopen")
}

fn refusal(folder: &Path, room: Room) -> String {
    WorldFile::open(folder, test_shared(), room, existing).err().expect("refused").to_string()
}

/// First edit two chunks in non-coordinate order, then edit both back to seed.
fn change(store: &mut ChunkStore) {
    let solid = test_block("stone");
    for at in PLACES {
        let id = if store.voxel(at).block() == solid { AIR } else { solid };
        let seed = store.terrain_seed();
        let worldgen = *store.worldgen();
        store
            .edit(at, id, RampMode::Default, |out| {
                out.copy_from_slice(&*generated_chunk(&worldgen, seed, at.chunk()));
            })
            .expect("room")
            .expect("changed");
    }
}

fn first(folder: &Path) {
    let (mut file, mut store, mut plants) = WorldFile::open(folder, test_shared(), ROOM, seeds).expect("new");
    change(&mut store);
    file.capture(&mut store, &mut plants, OLD);
    file.publish().expect("first commit");
}

fn compare(folder: &Path, expected: &ChunkStore, cut: Cut) {
    let (file, store, _) = open(folder);
    assert_eq!(file.cut(), cut);
    assert_eq!(file.seeds().secret, seeds().secret);
    assert_eq!(store.terrain_seed(), seeds().terrain);
    assert_eq!(store.edited_chunks(), PLACES.len());
    for (slot, at) in PLACES.into_iter().enumerate() {
        let pos = at.chunk();
        assert_eq!(file.image.chunks[slot].pos, pos);
        let (mut got, mut want) = (air(), air());
        let state = store.copy_edited(pos, &mut got).expect("saved");
        assert_eq!(Some(state), expected.copy_edited(pos, &mut want));
        assert_eq!(got, want);
        if cut == NEW {
            assert_eq!(state.version, 2);
            assert_eq!(got, generated_chunk(store.worldgen(), store.terrain_seed(), pos));
        }
    }
}

/// Saves a new world in `folder` with stone in `mode` at each of `PLACES`, and lets go of it.
fn save_marked(folder: &Path, modes: [RampMode; 2]) {
    let (mut file, mut store, mut plants) = WorldFile::open(folder, test_shared(), ROOM, seeds).expect("new");
    for (at, mode) in PLACES.into_iter().zip(modes) {
        let (seed, worldgen) = (store.terrain_seed(), *store.worldgen());
        store
            .edit(at, test_block("stone"), mode, |out| {
                out.copy_from_slice(&*generated_chunk(&worldgen, seed, at.chunk()));
            })
            .expect("room")
            .expect("changed");
    }
    file.capture(&mut store, &mut plants, OLD);
    file.publish().expect("save");
}

/// Puts `bytes`, their checksum made right, where the world is saved.
fn put_resigned(folder: &Path, mut bytes: Vec<u8>) {
    let body_len = bytes.len() - size_of::<u64>();
    let (body, trailer) = bytes.split_at_mut(body_len);
    trailer.copy_from_slice(&body.iter().copied().fold(OFFSET_BASIS, fnv1a_step).to_le_bytes());
    fs::write(folder.join("world.save"), bytes).expect("place the save");
}

#[test]
fn marks_survive_a_save_and_an_older_format_is_refused() {
    let dir = Scratch::new("world-marks");
    let folder = dir.path();
    let modes = [RampMode::Off, RampMode::On(15)];
    save_marked(folder, modes);
    let (file, store, _) = open(folder);
    for (at, mode) in PLACES.into_iter().zip(modes) {
        let marked = Voxel::new(test_block("stone"), mode).expect("it fits");
        assert_eq!(store.voxel(at), marked);
    }
    drop(file);
    // Format 5 (before plant removals): older worlds are refused rather than silently migrated.
    let mut bytes = fs::read(folder.join("world.save")).expect("saved");
    bytes[8..12].copy_from_slice(&5_u32.to_le_bytes());
    put_resigned(folder, bytes);
    let message = refusal(folder, ROOM);
    assert!(message.contains("save format") && message.contains("saved 5, expected 6"), "{message}");
}

#[test]
fn a_save_with_no_such_mode_or_a_facing_on_a_block_without_a_shape_is_refused() {
    let dir = Scratch::new("world-no-mode");
    let folder = dir.path();
    save_marked(folder, [RampMode::On(15), RampMode::Off]);
    let saved = fs::read(folder.join("world.save")).expect("saved");
    // The first chunk's words follow the header of 89 bytes and the chunk's position and version.
    let at = 89 + 16 + 2 * PLACES[0].index();
    let word = Voxel::new(test_block("stone"), RampMode::On(15)).expect("it fits").bits();
    assert_eq!(saved[at..at + 2], word.to_le_bytes(), "the marked voxel");
    let with = |word: u16| {
        let mut bytes = saved.clone();
        bytes[at..at + 2].copy_from_slice(&word.to_le_bytes());
        put_resigned(folder, bytes);
        refusal(folder, ROOM)
    };
    // The code after the longest run's is a facing, which stone has none of.
    let faced = word + (1 << 11);
    let facing = Voxel::from_bits(faced).expect("a mode there is").mode();
    assert!(matches!(facing, RampMode::Faced(_)), "{facing:?}");
    let message = with(faced);
    assert!(message.contains("IllegalWord"), "{message}");
    // The code after the four facings' is no mode.
    let none = faced + (4 << 11);
    let message = with(none);
    assert!(message.contains(&format!("{none:#06x} is no voxel")), "{message}");
}

/// A store as the slope model reads it.
struct Stored<'a>(&'a ChunkStore);

impl Ground for Stored<'_> {
    fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
        Some(self.0.voxel(at))
    }
}

/// The test content with the player reaching `metres`, which is tuning: it keeps the save's identity.
fn reaching(metres: u8) -> SharedContent {
    let mut payload = test_shared().payload().to_vec();
    let reach = b"\"reach\": 5,";
    let at: Vec<usize> = (0..payload.len()).filter(|&at| payload[at..].starts_with(reach)).collect();
    assert_eq!(at.len(), 1, "the player's reach, and no other kind's");
    payload[at[0] + reach.len() - 2] = b'0' + metres;
    SharedContent::from_payload(&payload).expect("tuned")
}

#[test]
fn a_retune_keeps_every_marks_word_and_changes_only_the_slope_drawn() {
    // Three lanes of floor along z, each before a wall one block high at x 12: its mark on every voxel
    // of it, and the row in its middle, along which the slope is measured.
    const LANES: [(std::ops::Range<i32>, RampMode, i32); 3] =
        [(0..11, RampMode::On(5), 5), (11..22, RampMode::On(3), 16), (22..32, RampMode::Default, 27)];
    const WALL: i32 = 12;
    // Far above the terrain, so that all but the floor and the wall is air.
    const FLOOR: i32 = 800;
    const OFF: VoxelPos = VoxelPos::new(WALL - 1, FLOOR, 30);
    let room = Room { chunks: 4, ..ROOM };
    let rock = test_block("stone");
    let dir = Scratch::new("world-retune");
    let folder = dir.path();
    let (mut file, mut store, mut plants) = WorldFile::open(folder, test_shared(), room, seeds).expect("new");
    let mut saved = Vec::new();
    for (lane, mode, _) in LANES {
        for z in lane {
            let floor = (0..16).map(|x| VoxelPos::new(x, FLOOR, z));
            for at in floor.chain([VoxelPos::new(WALL, FLOOR + 1, z)]) {
                let mode = if at == OFF { RampMode::Off } else { mode };
                let (seed, worldgen) = (store.terrain_seed(), *store.worldgen());
                store
                    .edit(at, rock, mode, |out| {
                        out.copy_from_slice(&*generated_chunk(&worldgen, seed, at.chunk()));
                    })
                    .expect("room");
                saved.push((at, Voxel::new(rock, mode).expect("it fits")));
            }
        }
    }
    file.capture(&mut store, &mut plants, OLD);
    file.publish().expect("save");
    drop((file, store, plants));

    let server = mork_test_support::content::compiled("test");
    for (reach, cap) in [(5, 5), (6, 0), (5, 5)] {
        let tuned = reaching(reach);
        assert_eq!(ServerLocal::load(&server, &tuned).expect("legal tuning").ramp_cap, cap, "a reach of {reach} m");
        let (mut file, mut store, mut plants) =
            WorldFile::open(folder, &tuned, room, existing).expect("tuning opens the save");
        for &(at, word) in &saved {
            assert_eq!(store.voxel(at), word, "at {at:?} with a reach of {reach} m");
        }
        // Content refuses a block's run while the gate is closed, so the table is given one here, and
        // none past the cap.
        let mut table = tuned.table();
        table.blocks[usize::from(rock)].ramp_length = cap.min(2);
        let ground = Stored(&store);
        let ramps = Ramps::new(&ground, &table, cap);
        let sloped = |at| ramps.slope(at).expect("the store holds the world").is_some();
        for (_, mode, row) in LANES {
            let run = match mode {
                RampMode::On(run) => run.min(cap),
                _ => cap.min(2),
            };
            let drawn: Vec<bool> = (1..=7).map(|back| sloped(VoxelPos::new(WALL - back, FLOOR, row))).collect();
            let expected: Vec<bool> = (1..=7).map(|back| back <= run).collect();
            assert_eq!(drawn, expected, "{mode:?} with a reach of {reach} m");
        }
        assert!(!sloped(OFF), "marked off");
        file.capture(&mut store, &mut plants, NEW);
        file.publish().expect("save again");
    }
}

#[test]
fn a_cut_does_not_follow_edits_while_the_writer_has_it() {
    let dir = Scratch::new("world-capture");
    let folder = dir.path();
    first(folder);
    let (mut file, mut store, mut plants) = open(folder);
    let mut expected =
        ChunkStore::new(seeds().terrain, test_shared().worldgen(), &test_shared().table(), ROOM.chunks as usize);
    change(&mut expected);
    file.capture(&mut store, &mut plants, OLD);
    change(&mut store);
    file.publish().expect("old cut");
    let committed = fs::read(&file.committed).expect("old bytes");
    file.capture(&mut store, &mut plants, NEW);
    file.publish().expect("next cut");
    drop(file);
    compare(folder, &store, NEW);
    fs::write(folder.join("world.save"), committed).expect("inspect the pending cut");
    compare(folder, &expected, OLD);
}

#[test]
fn lock_survives_replacement_and_no_draft_is_a_commit() {
    let dir = Scratch::new("world-lock");
    let folder = dir.path();
    fs::write(folder.join("world.tmp"), b"orphan").expect("abandoned draft");
    let (mut file, _, _) = WorldFile::open(folder, test_shared(), ROOM, seeds).expect("new");
    assert!(refusal(folder, ROOM).contains("Cannot lock"));
    for _ in 0..2 {
        file.publish().expect("replace");
        assert!(refusal(folder, ROOM).contains("Cannot lock"));
    }
    let committed = fs::read(&file.committed).expect("commit");
    file.image.cut = NEW;
    codec::write(File::create(folder.join("world.tmp")).expect("draft"), &file.image, || Ok(()))
        .expect("complete draft");
    assert_ne!(fs::read(folder.join("world.tmp")).expect("draft"), committed);
    drop(file);
    let (file, store, _) = open(folder);
    assert_eq!(store.edited_chunks(), 0);
    assert_eq!(file.cut(), Cut::default());
    drop(file);
    let path = folder.join("world.save");
    assert_eq!(fs::read(&path).expect("original"), committed);
    // Open the regular file successfully but deny reads, independently of user privileges.
    let error = WorldFile::open_with(folder, test_shared(), ROOM, existing, |path| {
        Ok(OpenOptions::new().write(true).open(path).expect("write-only handle"))
    })
    .err()
    .expect("read must fail");
    assert!(error.to_string().contains("Cannot load"));
    assert_ne!(error.kind(), ErrorKind::InvalidData);
    assert_eq!(fs::read(&path).expect("original"), committed);
    fs::remove_file(&path).expect("remove fixture");
    fs::create_dir(&path).expect("unreadable as file");
    assert!(refusal(folder, ROOM).contains("not a regular save"));
    assert!(path.is_dir());
}

#[test]
fn incompatible_or_broken_worlds_stay_intact_but_tuning_loads() {
    let dir = Scratch::new("world-refuse");
    let folder = dir.path();
    first(folder);
    let path = folder.join("world.save");
    let original = fs::read(&path).expect("fixture");
    let refuse = |bytes: &[u8], room, reason: &str| {
        fs::write(&path, bytes).expect("place fixture");
        let message = refusal(folder, room);
        assert!(message.contains(reason) && message.contains(&*path.display().to_string()), "{message}");
        assert_eq!(fs::read(&path).expect("still there"), bytes);
        message
    };
    for (field, start, width) in
        [("save format", 8, 4), ("worldgen version", 12, 4), ("structural content identity", 16, 8)]
    {
        let mut bytes = original.clone();
        let mut value = [0; 8];
        value[..width].copy_from_slice(&bytes[start..start + width]);
        let expected = u64::from_le_bytes(value);
        bytes[start] ^= 1;
        let (body, trailer) = bytes.split_at_mut(original.len() - size_of::<u64>());
        trailer.copy_from_slice(&body.iter().copied().fold(OFFSET_BASIS, fnv1a_step).to_le_bytes());
        let message = refuse(&bytes, ROOM, field);
        assert!(message.contains(&format!("saved {}, expected {expected}", expected ^ 1)));
        assert!(message.contains("matching server and content or a separate data folder"));
        // If binding ever comes first, an occupied address masks the identity diagnosis.
        let socket = std::net::UdpSocket::bind("127.0.0.1:0").expect("reserve address");
        let mut options = crate::block::test_options(|_| {});
        options.listen = socket.local_addr().expect("address");
        let key = mork_core::net::trust::Credential::generate();
        let error =
            crate::Server::start(options, test_shared(), &[], &[], &key, folder).err().expect("refuse before bind");
        assert_eq!(error.to_string(), message);
        assert_eq!(fs::read(&path).expect("intact"), bytes);
    }
    refuse(&original[..original.len() - 1], ROOM, "truncated world save");
    let mut damaged = original.clone();
    damaged[24] ^= 1; // Terrain seed, not the checksum itself.
    refuse(&damaged, ROOM, "checksum mismatch");
    let mut extra = original.clone();
    extra.push(0);
    refuse(&extra, ROOM, "unexpected data");
    refuse(&original, Room { chunks: ROOM.chunks - 1, ..ROOM }, "Increase max_edited_chunks");
    let mut payload = test_shared().payload().to_vec();
    let tuning = b"\"game_time_factor\": 1";
    let offset = payload.windows(tuning.len()).position(|field| field == tuning).expect("test tuning");
    payload[offset + tuning.len() - 1] = b'2';
    let tuned = SharedContent::from_payload(&payload).expect("tuned");
    assert_ne!(MorkContentIdentity::of(&tuned).full, MorkContentIdentity::of(test_shared()).full);
    WorldFile::open(folder, &tuned, ROOM, existing).expect("tuning is compatible");
}

#[test]
fn the_last_two_versions_survive_and_the_next_change_cannot_wrap() {
    let dir = Scratch::new("world-versions");
    let folder = dir.path();
    first(folder);
    let (mut file, _, _) = open(folder);
    file.image.chunks[0].version = u32::MAX - 2;
    file.publish().expect("near exhaustion");
    drop(file);
    let at = PLACES[0];
    for version in u32::MAX - 2..=u32::MAX {
        let (mut file, mut store, mut plants) = open(folder);
        let before = store.edited_state(at.chunk()).expect("stored");
        assert_eq!(before.version, version);
        let block = store.voxel(at).block();
        let other = if block == AIR { test_block("stone") } else { AIR };
        assert_eq!(store.edit(at, block, RampMode::Default, |_| unreachable!()), Ok(None));
        let result = store.edit(at, other, RampMode::Default, |_| unreachable!());
        if version == u32::MAX {
            assert_eq!(result, Err(EditError::VersionExhausted));
            assert_eq!(store.voxel(at).block(), block);
            assert_eq!(store.edited_state(at.chunk()), Some(before));
        } else {
            assert_eq!(result.expect("room").expect("changed").version, version + 1);
        }
        file.capture(&mut store, &mut plants, NEW);
        file.publish().expect("save");
    }
    assert_eq!(open(folder).1.edited_state(at.chunk()).expect("stored").version, u32::MAX);
}

#[test]
fn the_complete_image_is_pinned_to_its_format() {
    use crate::characters::{Character, Play};
    use crate::sim::herds::{Herd, HerdId, HerdPos, SearchProgress};
    use mork_core::actors::position::MorkPosition;
    use mork_core::net::trust::Fingerprint;
    use mork_core::world::ColumnPos;
    use mork_core::world::plants::{Pool, SavedPlantRemoval};
    use std::num::NonZeroU32;
    let room =
        Room { herds: HerdRoom { herds: 2, members: 64, per_herd: 32 }, plants: PlantRoom { dig: 2, fell: 2 }, ..ROOM };
    let mut image = Image::new(7, seeds(), room);
    image.cut = NEW;
    image.used = 1;
    image.chunks[0].pos = mork_core::world::ChunkPos::new(1, -2, 3);
    image.chunks[0].version = 4;
    image.chunks[0].blocks[0] = Voxel::bare(1).expect("it fits");
    let position = MorkPosition { chunk: [2, 0, -1], offset: [0.25, 0.5, 0.75] };
    let mut played = Play { seconds: 12, ..Play::ZERO };
    played.fraction[0] = 17;
    image.characters.rows.push(Character { player: Fingerprint([5; 32]), position, yaw: 37, played });
    image.characters.items[..3].copy_from_slice(&[1, 0, 1]);
    image.characters.hands[0] = 2;
    let herd_id = HerdId::new(NonZeroU32::new(7).expect("non-zero"));
    image.mobs.push(SavedMob {
        kind: 3,
        state: ActorState {
            position,
            velocity: [1.0, -2.0, 3.0],
            grounded: true,
            yaw: 123,
            pitch: -45,
            ..ActorState::default()
        },
        herd: Some(herd_id),
    });
    image.herds.next_id = NonZeroU32::new(11).expect("non-zero");
    image.herds.last_served = Some(herd_id);
    image.herds.rows.push(Herd {
        place: HerdPos { x: 1_234_567, z: -2_345_678 },
        home: HerdPos { x: 3_456_789, z: -4_567_890 },
        goal: HerdPos { x: 5_678_901, z: -6_789_012 },
        id: herd_id,
        trips: 13,
        rest_ticks: 14,
        wait_ticks: 15,
        search: SearchProgress { spot: 16, turn: 17 },
        quiet_ticks: 18,
        folded: 19,
        kind: 3,
    });
    image.plant_removals_used = 2;
    image.plant_removals[0] =
        SavedPlantRemoval { column: ColumnPos::new(-5, 9), version: 3, mask: 0b0101, pool: Pool::DigReserve };
    image.plant_removals[1] =
        SavedPlantRemoval { column: ColumnPos::new(12, -4), version: 7, mask: 0b1010, pool: Pool::FellingPool };
    let mut bytes = Vec::new();
    codec::write(&mut bytes, &image, || Ok(())).expect("fixture");
    let format = u32::from_le_bytes(bytes[8..12].try_into().expect("format"));
    let (body, trailer) = bytes.split_at(bytes.len() - 8);
    let hash = body.iter().copied().fold(OFFSET_BASIS, fnv1a_step);
    assert_eq!((format, body.len(), hash), (6, 8858, 16_332_271_669_601_898_144));
    assert_eq!(trailer, hash.to_le_bytes());
}

#[test]
fn one_slot_per_chunk_and_no_heap_scratch() {
    let before = thread_live_bytes();
    let image = Image::new(0, seeds(), ROOM);
    assert_eq!(usize::try_from(thread_live_bytes() - before).expect("allocated"), ROOM.bytes());
    drop(image);
    let dir = Scratch::new("world-bounds");
    let (mut file, mut store, mut plants) = WorldFile::open(dir.path(), test_shared(), ROOM, seeds).expect("new");
    for cut in [OLD, NEW] {
        change(&mut store);
        let before = thread_allocations();
        file.capture(&mut store, &mut plants, cut);
        codec::write(io::sink(), &file.image, || Ok(())).expect("encode");
        file.publish().expect("publish");
        assert_eq!(thread_allocations(), before);
    }
}

const CHILD_FOLDER: &str = "MORK_TEST_PUBLISH_FOLDER";
const CHILD_PHASE: &str = "MORK_TEST_PUBLISH_PHASE";

pub(crate) fn child_folder() -> Option<PathBuf> {
    std::env::var_os(CHILD_FOLDER).map(PathBuf::from)
}

pub(crate) fn child_phase() -> String {
    std::env::var(CHILD_PHASE).expect("phase")
}

#[allow(clippy::unnecessary_wraps, reason = "it stands in for the world file's failable hook")]
pub(crate) fn hold(phase: &str) -> io::Result<()> {
    if child_phase() == phase {
        block_writer(phase, || {});
    }
    Ok(())
}

pub(crate) fn block_writer(phase: &str, at_barrier: impl FnOnce()) {
    println!("\nreached:{phase}");
    io::stdout().flush().expect("signal parent");
    at_barrier();
    let _ = io::stdin().read_exact(&mut [0]);
    panic!("parent went away");
}

pub(crate) fn run_child(folder: &Path, test: &str, phase: &'static str, kill: bool) {
    let mut child = Command::new(std::env::current_exe().expect("test binary"))
        .args(["--exact", test, "--nocapture"])
        .env(CHILD_FOLDER, folder)
        .env(CHILD_PHASE, phase)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(if phase == "stderr" { Stdio::piped() } else { Stdio::inherit() })
        .spawn()
        .expect("writer");
    let output = child.stdout.take().expect("pipe");
    let (send, receive) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        let marker = format!("reached:{phase}");
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if line == marker {
                let _ = send.send(());
            }
        }
    });
    let held = receive.recv_timeout(Duration::from_secs(30)); // wall: guard
    // EOF without a parent kill proves that a blocked writer cannot keep the process alive.
    let ended =
        !kill && matches!(receive.recv_timeout(Duration::from_secs(30)), Err(mpsc::RecvTimeoutError::Disconnected)); // wall: guard
    if !ended {
        let _ = child.kill();
    }
    let status = child.wait().expect("reap writer");
    reader.join().expect("reader");
    if let Some(mut pipe) = child.stderr {
        let mut bytes = Vec::new();
        pipe.read_to_end(&mut bytes).expect("stderr");
        assert!(bytes.starts_with(b"full") && bytes.len() > 4);
    }
    held.expect("child reached its expected barrier or failed stop");
    if kill {
        assert!(!status.success());
    } else {
        assert!(ended);
        assert_eq!(status.code(), Some(1));
    }
}

#[test]
fn crash_at_publication() {
    if let Some(folder) = child_folder() {
        let (mut file, mut store, mut plants) = open(&folder);
        change(&mut store);
        file.capture(&mut store, &mut plants, NEW);
        file.at = hold;
        file.publish().expect("publish");
        panic!("missed barrier");
    }
    let dir = Scratch::new("world-crash");
    let folder = dir.path();
    first(folder);
    let (_, mut expected, _) = open(folder);
    run_child(folder, "storage::tests::crash_at_publication", "partial", true);
    compare(folder, &expected, OLD);
    change(&mut expected);
    run_child(folder, "storage::tests::crash_at_publication", "replaced", true);
    compare(folder, &expected, NEW);
}

#[test]
fn publish_failures_before_and_after_replacement_preserve_a_complete_cut() {
    let dir = Scratch::new("world-publish-faults");
    let folder = dir.path();
    first(folder);
    let (_, original, _) = open(folder);

    // Failure before replacement leaves the partial draft behind and the committed old cut intact.
    let (mut file, mut store, mut plants) = open(folder);
    change(&mut store);
    file.capture(&mut store, &mut plants, NEW);
    file.at = |stage| {
        if stage == "partial" { Err(io::Error::other("injected write error before replace")) } else { Ok(()) }
    };
    let error = file.publish().expect_err("partial write must fail");
    assert!(error.to_string().contains("before replace"), "{error}");
    assert!(folder.join("world.tmp").is_file(), "partial draft was created before failure");
    drop(file);
    compare(folder, &original, OLD);

    // Failure after replacement still returns an error, while the committed name holds the complete new cut.
    let (mut file, mut store, mut plants) = open(folder);
    change(&mut store);
    file.capture(&mut store, &mut plants, NEW);
    file.at = |stage| {
        if stage == "replaced" { Err(io::Error::other("injected dir sync error after replace")) } else { Ok(()) }
    };
    let error = file.publish().expect_err("post-replace sync must fail");
    assert!(error.to_string().contains("after replace"), "{error}");
    drop(file);
    compare(folder, &store, NEW);
}

#[test]
#[allow(clippy::too_many_lines)] // full fault matrix of malformed sections, duplicates, fields and capacities
fn malformed_sections_duplicates_invalid_fields_and_insufficient_capacities_stay_intact() {
    use crate::characters::{Character, Play};
    use mork_core::actors::position::MorkPosition;
    use mork_core::movement::{MAX_PITCH, MorkMovementMode};
    use mork_core::net::trust::Fingerprint;
    use mork_core::world::ChunkPos;

    let dir = Scratch::new("world-fault-matrix");
    let folder = dir.path();
    let path = folder.join("world.save");
    let shared = test_shared();
    let slots = shared.items().spawn_kit().slots();
    let room =
        Room { chunks: 2, characters: 2, slots, mobs: 2, herds: HerdRoom::NONE, plants: PlantRoom::NONE, tick_hz: 30 };
    let hunter = shared.actors().kind_number("mork.test:hunter").expect("the test set's hunter");
    let stone = test_block("stone");
    let structural = MorkContentIdentity::of(shared).structural;

    let valid_image = || {
        let mut image = Image::new(structural, seeds(), room);
        image.cut = Cut { game_ms: 500, stopped_at: Some(1_700_000_000) };
        image.used = 2;
        for (slot, at) in PLACES.into_iter().enumerate() {
            image.chunks[slot].pos = at.chunk();
            image.chunks[slot].version = u32::try_from(slot).expect("few") + 1;
            image.chunks[slot].blocks[at.index()] = Voxel::bare(stone).expect("it fits");
        }
        let pos0 = MorkPosition { chunk: [1, 2, -1], offset: [0.25, 0.5, 0.75] };
        let pos1 = MorkPosition { chunk: [-2, 0, 3], offset: [1.5, 2.0, 3.5] };
        let mut play0 = Play { seconds: 10, ..Play::ZERO };
        play0.fraction[0] = 511; // Largest valid base-512 digit for prime 2.
        let play1 = Play { seconds: 25, ..Play::ZERO };
        image.characters.rows.push(Character { player: Fingerprint([1; 32]), position: pos0, yaw: 100, played: play0 });
        image.characters.rows.push(Character { player: Fingerprint([2; 32]), position: pos1, yaw: 200, played: play1 });
        let spawn = shared.items().spawn_kit();
        image.characters.items[..slots].copy_from_slice(spawn.items());
        image.characters.items[slots..2 * slots].copy_from_slice(spawn.items());
        image.characters.hands[0] = 0;
        image.characters.hands[1] = u8::try_from(slots - 1).expect("few");
        image.mobs.push(SavedMob {
            kind: hunter,
            state: ActorState {
                position: pos0,
                velocity: [1.0, -2.0, 0.5],
                grounded: true,
                yaw: 123,
                pitch: MAX_PITCH,
                mode: MorkMovementMode::Walk,
                ..ActorState::default()
            },
            herd: None,
        });
        image.mobs.push(SavedMob {
            kind: hunter,
            state: ActorState {
                position: pos1,
                velocity: [0.0, 0.0, 0.0],
                grounded: false,
                yaw: 456,
                pitch: -MAX_PITCH,
                mode: MorkMovementMode::Fly,
                ..ActorState::default()
            },
            herd: None,
        });
        image
    };

    let encode = |image: &Image| {
        let mut bytes = Vec::new();
        codec::write(&mut bytes, image, || Ok(())).expect("encode");
        bytes
    };
    let resign = |bytes: &mut [u8]| {
        let len = bytes.len();
        let (body, trailer) = bytes.split_at_mut(len - size_of::<u64>());
        let hash = body.iter().copied().fold(OFFSET_BASIS, fnv1a_step);
        trailer.copy_from_slice(&hash.to_le_bytes());
    };
    let refuse = |bytes: &[u8], test_room: Room, reason: &str| {
        fs::write(&path, bytes).expect("write fixture");
        let error = WorldFile::open(folder, shared, test_room, existing).err().expect("must refuse");
        assert_eq!(error.kind(), ErrorKind::InvalidData, "{error}");
        let message = error.to_string();
        assert!(message.contains(reason), "expected {reason:?} in {message:?}");
        assert_eq!(fs::read(&path).expect("intact"), bytes, "bad save must stay intact on disk");
    };

    // Baseline fixture loads cleanly.
    let baseline = encode(&valid_image());
    fs::write(&path, &baseline).expect("baseline");
    let (loaded, chunks, _) = WorldFile::open(folder, shared, room, existing).expect("baseline loads");
    assert_eq!(loaded.cut(), Cut { game_ms: 500, stopped_at: Some(1_700_000_000) });
    assert_eq!(chunks.edited_chunks(), 2);
    assert_eq!(loaded.image.characters.rows.len(), 2);
    assert_eq!(loaded.image.mobs.len(), 2);
    drop(loaded);

    // Bad magic and malformed clean-stop timestamp.
    let mut bad_magic = baseline.clone();
    bad_magic[0] ^= 0xff;
    resign(&mut bad_magic);
    refuse(&bad_magic, room, "not a world save");

    // Prefix layout: magic(8) + format(4) + worldgen(4) + structural(8) + seeds(16) + game_ms(8) = 48.
    let stopped_flag_at = 48;
    for (flag, stamp) in [(0_u8, 1_u64), (2_u8, 0_u64)] {
        let mut bad_stop = baseline.clone();
        bad_stop[stopped_flag_at] = flag;
        bad_stop[stopped_flag_at + 1..stopped_flag_at + 9].copy_from_slice(&stamp.to_le_bytes());
        resign(&mut bad_stop);
        refuse(&bad_stop, room, "invalid clean stop timestamp");
    }

    // Truncations inside header, chunk section, character section, mob section and trailer.
    let header_len = stopped_flag_at + 9 + 32; // flag + stamp + 4 counts + next_herd_id + last_served + tick_hz + plant_count
    let chunk_bytes = 16 + size_of::<mork_core::world::chunk::Blocks>();
    let char_bytes = 32 + 24 + 2 + 8 + 168 * 2 + slots + 1;
    let mob_bytes = 1 + 24 + 12 + 1 + 2 + 2 + 4 + 4;
    let chunks_end = header_len + 2 * chunk_bytes;
    let chars_end = chunks_end + 2 * char_bytes;
    let mobs_end = chars_end + 2 * mob_bytes;
    assert_eq!(mobs_end + 8, baseline.len());
    for cut_at in [10, header_len + 20, chunks_end + 10, chars_end + 10, mobs_end + 4] {
        refuse(&baseline[..cut_at], room, "truncated world save");
    }

    // Insufficient capacities for each section independently.
    refuse(&baseline, Room { chunks: 1, ..room }, "Increase max_edited_chunks");
    refuse(&baseline, Room { characters: 1, ..room }, "Increase character or actor capacity");
    refuse(&baseline, Room { mobs: 1, ..room }, "Increase character or actor capacity");

    // Malformed chunk section fields.
    for (bad_pos, label) in [
        (ChunkPos::new(0, 64, 0), "InvalidPosition"),
        (ChunkPos::new(0, -65, 0), "InvalidPosition"),
        (ChunkPos::new(1 << 27, 0, 0), "InvalidPosition"),
    ] {
        let mut img = valid_image();
        img.chunks[0].pos = bad_pos;
        refuse(&encode(&img), room, label);
    }
    {
        let mut img = valid_image();
        img.chunks[1].pos = img.chunks[0].pos;
        refuse(&encode(&img), room, "DuplicatePosition");
    }
    {
        let mut img = valid_image();
        img.chunks[0].version = 0;
        refuse(&encode(&img), room, "ZeroVersion");
    }
    {
        let mut img = valid_image();
        let past = u16::try_from(shared.table().kinds).expect("small palette");
        img.chunks[0].blocks[0] = Voxel::bare(past).expect("it fits");
        refuse(&encode(&img), room, "UnknownBlock");
    }

    // Malformed character rows: duplicate fingerprint, invalid positions, duration digit, item, hand.
    {
        let mut img = valid_image();
        img.characters.rows[1].player = img.characters.rows[0].player;
        refuse(&encode(&img), room, "duplicate saved character");
    }
    for bad_pos in [
        MorkPosition { chunk: [0, 0, 0], offset: [f32::NAN, 0.0, 0.0] },
        MorkPosition { chunk: [0, 0, 0], offset: [-0.01, 0.0, 0.0] },
        MorkPosition { chunk: [0, 0, 0], offset: [8.0, 0.0, 0.0] },
        MorkPosition { chunk: [0, 64, 0], offset: [0.5, 0.5, 0.5] },
    ] {
        let mut img = valid_image();
        img.characters.rows[0].position = bad_pos;
        refuse(&encode(&img), room, "invalid actor position");
    }
    {
        let mut img = valid_image();
        img.characters.rows[0].played.fraction[0] = 512; // Out of range for prime-2 radix 512.
        refuse(&encode(&img), room, "invalid duration");
    }
    {
        // Item 0 is empty, so the last kind's number is the last valid item and the next is not.
        let mut img = valid_image();
        img.characters.items[0] = u8::try_from(shared.items().kinds.len()).expect("few items");
        fs::write(&path, encode(&img)).expect("write fixture");
        drop(WorldFile::open(folder, shared, room, existing).expect("the last item kind is valid"));
        img.characters.items[0] += 1;
        refuse(&encode(&img), room, "invalid character kit or hand");
    }
    {
        let mut img = valid_image();
        img.characters.hands[0] = u8::try_from(slots).expect("few slots");
        refuse(&encode(&img), room, "invalid character kit or hand");
    }

    // Malformed mob fields: unknown kind, the players' kind, position, velocity, footing, pitch, mode.
    {
        let mut img = valid_image();
        img.mobs[0].kind = u8::try_from(shared.actors().kinds.len()).expect("few kinds");
        refuse(&encode(&img), room, "unknown mob kind");
    }
    {
        let mut img = valid_image();
        img.mobs[0].kind = shared.actors().player_kind();
        refuse(&encode(&img), room, "is the players'");
    }
    for bad_pos in [
        MorkPosition { chunk: [0, 0, 0], offset: [0.0, f32::NAN, 0.0] },
        MorkPosition { chunk: [0, -65, 0], offset: [0.5, 0.5, 0.5] },
    ] {
        let mut img = valid_image();
        img.mobs[0].state.position = bad_pos;
        refuse(&encode(&img), room, "invalid actor position");
    }
    for bad_speed in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut img = valid_image();
        img.mobs[0].state.velocity[1] = bad_speed;
        refuse(&encode(&img), room, "invalid mob velocity");
    }
    for bad_pitch in [MAX_PITCH + 1, -MAX_PITCH - 1] {
        let mut img = valid_image();
        img.mobs[0].state.pitch = bad_pitch;
        refuse(&encode(&img), room, "invalid mob pitch");
    }
    // Patch invalid grounded byte (2) and invalid movement mode (99) directly in the encoded mob record.
    {
        let mut bad_footing = baseline.clone();
        bad_footing[chars_end + 1 + 24 + 12] = 2;
        resign(&mut bad_footing);
        refuse(&bad_footing, room, "invalid mob footing");
    }
    // 99 names no mode; 3 names Climb, and 4 to 6 the three of a stance, which only movement enters and no save holds.
    for bad in [99_u32, 3, 4, 5, 6] {
        let mut bad_mode = baseline.clone();
        let mode_at = chars_end + 1 + 24 + 12 + 1 + 2 + 2;
        bad_mode[mode_at..mode_at + 4].copy_from_slice(&bad.to_le_bytes());
        resign(&mut bad_mode);
        refuse(&bad_mode, room, "invalid mob mode");
    }
}

#[test]
fn every_herd_field_next_id_and_mob_herd_round_trip_through_save_and_fresh_start() {
    use crate::block::{Block, herding_test_options, herding_test_shared};
    use crate::sim::herds::{Herd, HerdId, HerdPos, SearchProgress};
    use crate::stats::HerdStats;
    use mork_core::actors::position::MorkPosition;
    use mork_core::net::MorkLinkStats;
    use std::num::NonZeroU32;

    let shared = herding_test_shared();
    let options = herding_test_options(|_| {});
    let room = Room::new(&options.content, options.spawn_kit.slots(), options.herd_table.any(), false);
    let hunter = shared.actors().kind_number("mork.test:hunter").expect("hunter");
    let steerer = shared.actors().kind_number("mork.test:steerer").expect("steerer");

    // Preallocated Image::new matches Room::bytes() including herds, with zero heap scratch during writes.
    let before = thread_live_bytes();
    let probe = Image::new(0, seeds(), room);
    assert_eq!(usize::try_from(thread_live_bytes() - before).expect("allocated"), room.bytes());
    drop(probe);

    let dir = Scratch::new("world-herds-roundtrip");
    let (mut file, mut store, mut plants) = WorldFile::open(dir.path(), shared, room, seeds).expect("create");
    let id1 = HerdId::new(NonZeroU32::new(7).expect("non-zero"));
    let id2 = HerdId::new(NonZeroU32::new(19).expect("non-zero"));
    let herd1 = Herd {
        place: HerdPos { x: 12_345_678, z: -23_456_789 },
        home: HerdPos { x: 34_567_890, z: -45_678_901 },
        goal: HerdPos { x: 56_789_012, z: -67_890_123 },
        id: id1,
        trips: 11,
        rest_ticks: 222,
        wait_ticks: 3333,
        search: SearchProgress { spot: 444, turn: 55 },
        quiet_ticks: 666,
        folded: 17,
        kind: hunter,
    };
    let herd2 = Herd {
        place: HerdPos { x: -500_000_000_000_123, z: 500_000_000_000_456 },
        home: HerdPos { x: -100_000_000_000_789, z: 200_000_000_000_321 },
        goal: HerdPos { x: 300_000_000_000_654, z: -400_000_000_000_987 },
        id: id2,
        trips: 77,
        rest_ticks: 888,
        wait_ticks: 9999,
        search: SearchProgress { spot: 123, turn: 45 },
        quiet_ticks: 789,
        folded: 31,
        kind: steerer,
    };
    file.image.herds.next_id = NonZeroU32::new(42).expect("non-zero");
    file.image.herds.last_served = Some(id1);
    file.image.herds.rows.push(herd1);
    file.image.herds.rows.push(herd2);
    let pos = |x: i32| ActorState { position: MorkPosition::of_voxel_centre([x, 100, 8]), ..ActorState::default() };
    file.image.mobs.push(SavedMob { kind: hunter, state: pos(1), herd: Some(id1) });
    file.image.mobs.push(SavedMob { kind: steerer, state: pos(5), herd: Some(id2) });
    file.image.mobs.push(SavedMob { kind: hunter, state: pos(9), herd: None });
    file.capture(&mut store, &mut plants, NEW);
    let allocs = thread_allocations();
    codec::write(io::sink(), &file.image, || Ok(())).expect("encode");
    file.publish().expect("publish");
    assert_eq!(thread_allocations(), allocs, "encoding and publishing herds allocate nothing");
    drop((file, store, plants));

    // Fresh start into Sim: restore every line, next_id, and each mob's herd, then re-capture and re-open.
    let (mut file, store, plants) = WorldFile::open(dir.path(), shared, room, existing).expect("reopen 1");
    assert_eq!(file.image.herds.next_id.get(), 42);
    assert_eq!(file.image.herds.last_served, Some(id1));
    assert_eq!(file.image.herds.rows, [herd1, herd2]);
    assert_eq!(file.image.mobs.iter().map(|m| m.herd).collect::<Vec<_>>(), [Some(id1), Some(id2), None]);
    let mut block =
        Block::from_world(&options, shared.payload(), &[], &[], store, plants, Some(&file.image)).expect("restore");
    let stats = block.shared.stats.snapshot(MorkLinkStats::default(), Vec::new());
    // Mob 2 is hundreds of kilometres from herd2, so it counts as far_from_herd.
    assert_eq!(stats.herds, HerdStats { herds: 2, folded: 48, live: 2, far_from_herd: 1, ..HerdStats::default() });

    let allocs = thread_allocations();
    block.sim.capture(&mut file, 0, NEW);
    file.publish().expect("publish 2");
    assert_eq!(thread_allocations(), allocs, "sim capture and publish with herds allocate nothing");
    drop((file, block));

    let (file2, _, _) = WorldFile::open(dir.path(), shared, room, existing).expect("reopen 2");
    assert_eq!(file2.image.herds.next_id.get(), 42);
    assert_eq!(file2.image.herds.last_served, Some(id1));
    assert_eq!(file2.image.herds.rows, [herd1, herd2]);
    assert_eq!(file2.image.mobs.iter().map(|m| m.herd).collect::<Vec<_>>(), [Some(id1), Some(id2), None]);
}

#[test]
#[allow(clippy::too_many_lines)] // full matrix of herd save capacity and broken-invariant refusals
fn herd_save_refusals_check_capacities_and_broken_invariants() {
    use crate::block::herding_test_shared;
    use crate::sim::herds::{
        Herd, HerdId, HerdPos, MAX_HERD_QUIET_TICKS, MAX_HERD_REST_TICKS, MAX_WORLD_UM, MIN_WORLD_UM, SearchProgress,
    };
    use mork_core::actors::position::MorkPosition;
    use std::num::NonZeroU32;

    let shared = herding_test_shared();
    let slots = shared.items().spawn_kit().slots();
    let room = Room {
        chunks: 2,
        characters: 2,
        slots,
        mobs: 4,
        herds: HerdRoom { herds: 2, members: 20, per_herd: 12 },
        plants: PlantRoom::NONE,
        tick_hz: 30,
    };
    let hunter = shared.actors().kind_number("mork.test:hunter").expect("hunter");
    let steerer = shared.actors().kind_number("mork.test:steerer").expect("steerer");
    let crawler = shared.actors().kind_number("mork.test:crawler").expect("crawler without herd");
    let structural = MorkContentIdentity::of(shared).structural;

    let id1 = HerdId::new(NonZeroU32::new(3).expect("non-zero"));
    let id2 = HerdId::new(NonZeroU32::new(8).expect("non-zero"));
    let valid_herd = |id: HerdId, kind: u8, folded: u16| Herd {
        place: HerdPos::from_metres(10, -20),
        home: HerdPos::from_metres(30, -40),
        goal: HerdPos::from_metres(50, -60),
        id,
        trips: 2,
        rest_ticks: 100,
        wait_ticks: 50,
        search: SearchProgress { spot: 7, turn: 1 },
        quiet_ticks: 25,
        folded,
        kind,
    };
    let mob_at = |kind: u8, herd: Option<HerdId>| SavedMob {
        kind,
        state: ActorState { position: MorkPosition::of_voxel_centre([4, 100, 4]), ..ActorState::default() },
        herd,
    };

    // Baseline: herd 1 (9 folded + 1 live = 10), herd 2 (8 folded + 0 live = 8); total = 18 <= 20.
    let valid_image = || {
        let mut image = Image::new(structural, seeds(), room);
        image.herds.next_id = NonZeroU32::new(10).expect("non-zero");
        image.herds.rows.push(valid_herd(id1, hunter, 9));
        image.herds.rows.push(valid_herd(id2, steerer, 8));
        image.mobs.push(mob_at(hunter, Some(id1)));
        image
    };
    let encode = |image: &Image| {
        let mut bytes = Vec::new();
        codec::write(&mut bytes, image, || Ok(())).expect("encode");
        bytes
    };
    let resign = |bytes: &mut [u8]| {
        let len = bytes.len();
        let (body, trailer) = bytes.split_at_mut(len - size_of::<u64>());
        let hash = body.iter().copied().fold(OFFSET_BASIS, fnv1a_step);
        trailer.copy_from_slice(&hash.to_le_bytes());
    };

    let dir = Scratch::new("world-herd-refusals");
    let folder = dir.path();
    let path = folder.join("world.save");
    let refuse = |bytes: &[u8], test_room: Room, reason: &str| {
        fs::write(&path, bytes).expect("write fixture");
        let error = WorldFile::open(folder, shared, test_room, existing).err().expect("must refuse");
        assert_eq!(error.kind(), ErrorKind::InvalidData, "{error}");
        let message = error.to_string();
        assert!(message.contains(reason), "expected {reason:?} in {message:?}");
        assert_eq!(fs::read(&path).expect("intact"), bytes, "bad save must stay intact on disk");
    };

    // Baseline loads cleanly, and truncation inside the herds section is refused.
    let baseline = encode(&valid_image());
    fs::write(&path, &baseline).expect("baseline");
    drop(WorldFile::open(folder, shared, room, existing).expect("baseline loads"));
    let herd_start = baseline.len() - 8 - 2 * Herd::ENCODED_BYTES;
    refuse(&baseline[..herd_start + 10], room, "truncated world save");

    // Capacity refusals, each naming the setting to raise.
    refuse(&baseline, Room { herds: HerdRoom { herds: 1, ..room.herds }, ..room }, "Increase world.herds.max_herds");
    // Herd 1 has 9 folded + 1 live = 10 members: per_herd = 9 catches folded + live together.
    refuse(
        &baseline,
        Room { herds: HerdRoom { per_herd: 9, ..room.herds }, ..room },
        "Increase world.herds.max_per_herd",
    );
    // Total is 9 + 1 + 8 = 18 members: members = 17 catches sum including live members.
    refuse(
        &baseline,
        Room { herds: HerdRoom { members: 17, ..room.herds }, ..room },
        "Increase world.herds.max_members",
    );

    // Broken: 0 folded with 0 live members.
    {
        let mut img = valid_image();
        img.herds.rows[1].folded = 0;
        refuse(&encode(&img), room, "0 folded and 0 live members");
    }
    // Valid boundary: 0 folded WITH 1 live member is accepted.
    {
        let mut img = valid_image();
        img.herds.rows[0].folded = 0;
        fs::write(&path, encode(&img)).expect("write");
        drop(WorldFile::open(folder, shared, room, existing).expect("live member keeps line alive"));
    }

    // Broken: live mob belonging to a herd not in the table.
    {
        let mut img = valid_image();
        img.mobs[0].herd = Some(HerdId::new(NonZeroU32::new(9).expect("non-zero")));
        refuse(&encode(&img), room, "missing herd 9");
    }
    // Broken: live mob kind differs from its herd's kind.
    {
        let mut img = valid_image();
        img.mobs[0].kind = steerer;
        refuse(&encode(&img), room, "does not match herd 3 kind");
    }
    // Broken: live mob with herd whose kind has no `herd` entry.
    {
        let mut img = valid_image();
        img.mobs[0].kind = crawler;
        refuse(&encode(&img), room, "has no herd entry");
    }

    // Broken: duplicate herd id, and herd ids out of ascending order.
    {
        let mut img = valid_image();
        img.herds.rows[1].id = id1;
        refuse(&encode(&img), room, "duplicate herd id 3");
    }
    {
        let mut img = valid_image();
        img.herds.rows.swap(0, 1);
        refuse(&encode(&img), room, "herd id 3 is out of order after 8");
    }
    // Broken: herd id == next_id and herd id > next_id.
    for next in [8_u32, 7_u32] {
        let mut img = valid_image();
        img.herds.next_id = NonZeroU32::new(next).expect("non-zero");
        refuse(&encode(&img), room, "not below next herd id");
    }
    // Broken: next_herd_id == 0 in header (offset 73..77).
    {
        let mut bytes = baseline.clone();
        bytes[73..77].copy_from_slice(&0_u32.to_le_bytes());
        resign(&mut bytes);
        refuse(&bytes, room, "invalid next herd id: 0");
    }
    // Broken: last_served >= next_herd_id in header (offset 77..81).
    for bad_last in [10_u32, 11_u32] {
        let mut img = valid_image();
        img.herds.last_served = Some(HerdId::new(NonZeroU32::new(bad_last).expect("non-zero")));
        refuse(&encode(&img), room, "last served herd id");
    }
    // Valid boundary: last_served may refer to a removed herd id strictly below next_id.
    {
        let mut img = valid_image();
        let removed = HerdId::new(NonZeroU32::new(5).expect("non-zero"));
        img.herds.last_served = Some(removed);
        fs::write(&path, encode(&img)).expect("write");
        let (reopened, _, _) = WorldFile::open(folder, shared, room, existing).expect("removed last_served loads");
        assert_eq!(reopened.image.herds.last_served, Some(removed));
    }
    // Broken: saved tick_hz == 0 or > MAX_TICK_HZ in header (offset 81..85).
    for bad_hz in [0_u32, mork_core::content::MAX_TICK_HZ + 1] {
        let mut bytes = baseline.clone();
        bytes[81..85].copy_from_slice(&bad_hz.to_le_bytes());
        resign(&mut bytes);
        refuse(&bytes, room, &format!("invalid saved tick_hz {bad_hz}"));
    }
    // Broken: herd id == 0 in herd record.
    {
        let mut bytes = baseline.clone();
        bytes[herd_start..herd_start + 4].copy_from_slice(&0_u32.to_le_bytes());
        resign(&mut bytes);
        refuse(&bytes, room, "invalid herd id: 0");
    }

    // Broken: unknown herd kind, and herd kind without `herd` entry.
    {
        let mut img = valid_image();
        img.herds.rows[0].kind = u8::try_from(shared.actors().kinds.len()).expect("few");
        refuse(&encode(&img), room, "unknown herd kind");
    }
    {
        let mut img = valid_image();
        img.herds.rows[1].kind = crawler;
        refuse(&encode(&img), room, "saved herd kind has no herd entry");
    }

    // Broken: place, home, goal out of world bounds.
    for bad in [
        HerdPos { x: MIN_WORLD_UM - 1, z: 0 },
        HerdPos { x: MAX_WORLD_UM, z: 0 },
        HerdPos { x: 0, z: MIN_WORLD_UM - 1 },
        HerdPos { x: 0, z: MAX_WORLD_UM },
    ] {
        let mut img = valid_image();
        img.herds.rows[0].place = bad;
        refuse(&encode(&img), room, "herd place is out of world bounds");

        let mut img = valid_image();
        img.herds.rows[0].home = bad;
        refuse(&encode(&img), room, "herd home is out of world bounds");

        let mut img = valid_image();
        img.herds.rows[0].goal = bad;
        refuse(&encode(&img), room, "herd goal is out of world bounds");
    }

    // Broken: rest_ticks and quiet_ticks past mechanism ceilings.
    {
        let mut img = valid_image();
        img.herds.rows[0].rest_ticks = MAX_HERD_REST_TICKS + 1;
        refuse(&encode(&img), room, "herd rest_ticks is out of bounds");
    }
    {
        let mut img = valid_image();
        img.herds.rows[0].quiet_ticks = MAX_HERD_QUIET_TICKS + 1;
        refuse(&encode(&img), room, "herd quiet_ticks is out of bounds");
    }
}

#[test]
fn herd_durations_scale_across_tick_rates_stay_exact_at_same_rate_and_clamp_at_bounds() {
    use crate::block::herding_test_shared;
    use crate::sim::herds::{Herd, HerdId, HerdPos, MAX_HERD_QUIET_TICKS, MAX_HERD_REST_TICKS, SearchProgress};
    use std::num::NonZeroU32;

    let shared = herding_test_shared();
    let slots = shared.items().spawn_kit().slots();
    let room_at = |tick_hz: u32| Room {
        chunks: 2,
        characters: 2,
        slots,
        mobs: 2,
        herds: HerdRoom { herds: 4, members: 32, per_herd: 16 },
        plants: PlantRoom::NONE,
        tick_hz,
    };
    let hunter = shared.actors().kind_number("mork.test:hunter").expect("hunter");
    let make_herd = |id: u32, rest_ticks: u32, wait_ticks: u32, quiet_ticks: u32| Herd {
        place: HerdPos::from_metres(10, 20),
        home: HerdPos::from_metres(10, 20),
        goal: HerdPos::from_metres(10, 20),
        id: HerdId::new(NonZeroU32::new(id).expect("non-zero")),
        trips: 1,
        rest_ticks,
        wait_ticks,
        search: SearchProgress { spot: 3, turn: 1 },
        quiet_ticks,
        folded: 5,
        kind: hunter,
    };

    // Save at 30 Hz: herd 1 holds 10 s (300 ticks) on all three timers; herd 2 tests rounding.
    let dir = Scratch::new("world-herds-rate");
    let (mut file, mut store, mut plants) = WorldFile::open(dir.path(), shared, room_at(30), seeds).expect("create");
    let h1 = make_herd(1, 300, 300, 300);
    let h2 = make_herd(2, 1, 2, 4);
    file.image.herds.next_id = NonZeroU32::new(3).expect("non-zero");
    file.image.herds.rows.extend_from_slice(&[h1, h2]);
    file.capture(&mut store, &mut plants, Cut::default());
    file.publish().expect("save 30 Hz");
    drop((file, store, plants));

    // Same rate (30 Hz): durations come back identically.
    let (same, _, _) = WorldFile::open(dir.path(), shared, room_at(30), existing).expect("reopen 30 Hz");
    assert_eq!(same.image.herds.rows, [h1, h2]);
    drop(same);

    let ticks = |h: &Herd| (h.rest_ticks, h.wait_ticks, h.quiet_ticks);

    // Faster rate (60 Hz): 10 s becomes 600 ticks; saving again writes 60 Hz so reopening at 30 Hz returns 300.
    let (fast, _, _) = WorldFile::open(dir.path(), shared, room_at(60), existing).expect("reopen 60 Hz");
    assert_eq!(ticks(&fast.image.herds.rows[0]), (600, 600, 600));
    assert_eq!(ticks(&fast.image.herds.rows[1]), (2, 4, 8));
    let dir_fast = Scratch::new("world-herds-rate-resave");
    fs::copy(dir.path().join(COMMITTED), dir_fast.path().join(COMMITTED)).expect("copy");
    drop(fast);
    let (mut resaved, _, _) = WorldFile::open(dir_fast.path(), shared, room_at(60), existing).expect("open 60 Hz");
    resaved.publish().expect("republish at 60 Hz");
    drop(resaved);
    let (back, _, _) = WorldFile::open(dir_fast.path(), shared, room_at(30), existing).expect("reopen at 30 Hz");
    assert_eq!(ticks(&back.image.herds.rows[0]), (300, 300, 300));
    drop(back);

    // Slower non-integer ratio (30 Hz -> 20 Hz): exact 200 and nearest rounding (2/3->1, 4/3->1, 8/3->3).
    let (slow, _, _) = WorldFile::open(dir.path(), shared, room_at(20), existing).expect("reopen 20 Hz");
    assert_eq!(ticks(&slow.image.herds.rows[0]), (200, 200, 200));
    assert_eq!(ticks(&slow.image.herds.rows[1]), (1, 1, 3));
    drop(slow);

    // Scaling up near ceilings clamps at bounds rather than overflowing or exceeding them.
    let dir_cap = Scratch::new("world-herds-rate-clamp");
    let (mut file, mut store, mut plants) =
        WorldFile::open(dir_cap.path(), shared, room_at(30), seeds).expect("create cap");
    file.image.herds.next_id = NonZeroU32::new(2).expect("non-zero");
    file.image.herds.rows.push(make_herd(1, MAX_HERD_REST_TICKS, u32::MAX - 5, MAX_HERD_QUIET_TICKS));
    file.capture(&mut store, &mut plants, Cut::default());
    file.publish().expect("save cap");
    drop((file, store, plants));

    let (mut clamped, _, _) = WorldFile::open(dir_cap.path(), shared, room_at(60), existing).expect("reopen clamped");
    assert_eq!(clamped.image.herds.rows[0].rest_ticks, MAX_HERD_REST_TICKS);
    assert_eq!(clamped.image.herds.rows[0].wait_ticks, u32::MAX);
    assert_eq!(clamped.image.herds.rows[0].quiet_ticks, MAX_HERD_QUIET_TICKS);
    clamped.publish().expect("clamped save remains valid");
    drop(clamped);
    WorldFile::open(dir_cap.path(), shared, room_at(60), existing).expect("clamped save reloads");
}

#[test]
#[allow(clippy::too_many_lines)] // full fault matrix of malformed plant-removal sections, duplicates, fields and capacities
fn plant_removals_round_trip_preserve_pools_zero_alloc_and_refuse_malformed_or_over_cap_saves() {
    use mork_core::world::ColumnPos;
    use mork_core::world::plants::{PlantId, Pool, SavedPlantRemoval};

    let shared = test_shared();
    let room = Room { plants: PlantRoom { dig: 2, fell: 2 }, ..ROOM };
    let before = thread_live_bytes();
    let probe = Image::new(0, seeds(), room);
    assert_eq!(usize::try_from(thread_live_bytes() - before).expect("allocated"), room.bytes());
    drop(probe);

    let dir = Scratch::new("world-plants-roundtrip");
    let folder = dir.path();
    let (mut file, mut store, mut plants) = WorldFile::open(folder, shared, room, seeds).expect("create");
    let col_a = ColumnPos::new(-3, 7);
    let col_b = ColumnPos::new(11, -19);
    let col_c = ColumnPos::new(0, 0);
    // DigReserve requires an edited chunk in the same column (`col_a`); FellingPool does not.
    let solid = test_block("stone");
    let dig_at = VoxelPos::new(col_a.x * 16, 0, col_a.z * 16);
    let dig_id = if store.voxel(dig_at).block() == solid { AIR } else { solid };
    let (seed, worldgen) = (store.terrain_seed(), *store.worldgen());
    store
        .edit(dig_at, dig_id, RampMode::Default, |out| {
            out.copy_from_slice(&*generated_chunk(&worldgen, seed, dig_at.chunk()));
        })
        .expect("room")
        .expect("edited col_a");
    assert_eq!(plants.remove(PlantId::new(col_a, 0), Pool::DigReserve).expect("a0").expect("changed").version, 1);
    assert_eq!(plants.remove(PlantId::new(col_a, 3), Pool::FellingPool).expect("a3").expect("changed").version, 2);
    assert_eq!(plants.remove(PlantId::new(col_b, 1), Pool::FellingPool).expect("b1").expect("changed").version, 1);
    assert_eq!(plants.remove(PlantId::new(col_c, 2), Pool::FellingPool).expect("c2").expect("changed").version, 1);
    assert_eq!((plants.dig_used(), plants.fell_used()), (1, 2));

    let allocs = thread_allocations();
    file.capture(&mut store, &mut plants, NEW);
    codec::write(io::sink(), &file.image, || Ok(())).expect("encode");
    file.publish().expect("publish");
    assert_eq!(thread_allocations(), allocs, "capturing, encoding and publishing plant removals allocate nothing");
    drop((file, store, plants));

    let (reopened, _, restored) = WorldFile::open(folder, shared, room, existing).expect("reopen");
    assert_eq!(reopened.image.plant_removals_used, 3);
    assert_eq!((restored.dig_used(), restored.fell_used()), (1, 2));
    assert_eq!(
        restored.entry(col_a),
        Some(SavedPlantRemoval { column: col_a, version: 2, mask: 0b1001, pool: Pool::DigReserve })
    );
    assert_eq!(
        restored.entry(col_b),
        Some(SavedPlantRemoval { column: col_b, version: 1, mask: 0b0010, pool: Pool::FellingPool })
    );
    assert_eq!(
        restored.entry(col_c),
        Some(SavedPlantRemoval { column: col_c, version: 1, mask: 0b0100, pool: Pool::FellingPool })
    );
    drop(reopened);

    // Per-pool capacity enforcement on load: total cap (3) still fits, but fell_cap = 1 rejects
    // the 2 FellingPool entries while dig_cap = 0 rejects the 1 DigReserve entry.
    let path = folder.join(COMMITTED);
    let baseline = fs::read(&path).expect("saved");
    let refuse = |bytes: &[u8], test_room: Room, reason: &str| {
        fs::write(&path, bytes).expect("write fixture");
        let error = WorldFile::open(folder, shared, test_room, existing).err().expect("must refuse");
        assert_eq!(error.kind(), ErrorKind::InvalidData, "{error}");
        let message = error.to_string();
        assert!(message.contains(reason), "expected {reason:?} in {message:?}");
        assert_eq!(fs::read(&path).expect("intact"), bytes);
    };
    let resign = |bytes: &mut [u8]| {
        let len = bytes.len();
        let (body, trailer) = bytes.split_at_mut(len - size_of::<u64>());
        let hash = body.iter().copied().fold(OFFSET_BASIS, fnv1a_step);
        trailer.copy_from_slice(&hash.to_le_bytes());
    };

    refuse(&baseline, Room { plants: PlantRoom { dig: 2, fell: 1 }, ..room }, "Increase max_felled_columns");
    refuse(&baseline, Room { plants: PlantRoom { dig: 0, fell: 3 }, ..room }, "Increase max_edited_chunks");
    refuse(&baseline[..baseline.len() - 8 - 5], room, "truncated world save");

    let section_start = baseline.len() - 8 - 3 * SavedPlantRemoval::ENCODED_BYTES;
    // Mask == 0 (with DigReserve or FellingPool bit).
    for bad_mask in [0x00_u8, 0x10_u8, 0x21_u8, 0x81_u8] {
        let mut bad = baseline.clone();
        bad[section_start + 12] = bad_mask;
        resign(&mut bad);
        refuse(&bad, room, "bad mask/pool byte");
    }
    // Version == 0 and version != mask.count_ones() (entry 0 has mask 0b1001, popcount 2).
    for bad_ver in [0_u32, 1, 3, u32::MAX] {
        let mut bad = baseline.clone();
        bad[section_start + 8..section_start + 12].copy_from_slice(&bad_ver.to_le_bytes());
        resign(&mut bad);
        refuse(&bad, room, "InvalidVersion");
    }
    // DigReserve entry on a column with no edited chunk (flip entry 1's FellingPool bit off).
    {
        let mut bad = baseline.clone();
        bad[section_start + SavedPlantRemoval::ENCODED_BYTES + 12] &= !0x10;
        resign(&mut bad);
        refuse(&bad, room, "DigReserve without an edited chunk");
    }
    // Out-of-world column position on a FellingPool entry (so the DigReserve edited-column guard
    // does not answer ahead of `PlantRemovalStore::restore`'s `InvalidPosition`).
    {
        let mut bad = baseline.clone();
        let entry1 = section_start + SavedPlantRemoval::ENCODED_BYTES;
        bad[entry1..entry1 + 4].copy_from_slice(&(1_i32 << 27).to_le_bytes());
        resign(&mut bad);
        refuse(&bad, room, "InvalidPosition");
    }
    // Duplicate column position (copy entry 0's column over entry 1).
    {
        let mut bad = baseline.clone();
        let col0: [u8; 8] = bad[section_start..section_start + 8].try_into().expect("8");
        bad[section_start + SavedPlantRemoval::ENCODED_BYTES..section_start + SavedPlantRemoval::ENCODED_BYTES + 8]
            .copy_from_slice(&col0);
        resign(&mut bad);
        refuse(&bad, room, "DuplicatePosition");
    }
}
