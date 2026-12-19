use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use mork_core::world::VoxelPos;
use mork_core::world::block::AIR;
use mork_core::world::chunk::air;
use mork_core::world::hash::{OFFSET_BASIS, fnv1a_step};
use mork_core::world::store::{EditError, generated_chunk};
use mork_test_support::{Scratch, thread_allocations, thread_live_bytes};

use super::*;
use crate::block::{test_block, test_shared};

const ROOM: Room = Room { chunks: 2, characters: 2, slots: 3, mobs: 2 };
const OLD: Cut = Cut { game_ms: 123, stopped_at: None };
const NEW: Cut = Cut { game_ms: 456, stopped_at: Some(0) };
const PLACES: [VoxelPos; 2] = [VoxelPos::new(33, 100, -1), VoxelPos::new(-7, 100, 0)];

fn seeds() -> Seeds {
    Seeds { terrain: 97, secret: 23 }
}

fn existing() -> Seeds {
    panic!("a committed world cannot become a new one")
}

fn open(folder: &Path) -> (WorldFile, ChunkStore) {
    WorldFile::open(folder, test_shared(), ROOM, existing).expect("reopen")
}

fn refusal(folder: &Path, room: Room) -> String {
    WorldFile::open(folder, test_shared(), room, existing).err().expect("refused").to_string()
}

/// First edit two chunks in non-coordinate order, then edit both back to seed.
fn change(store: &mut ChunkStore) {
    let solid = test_block("stone");
    for at in PLACES {
        let id = if store.block(at) == solid { AIR } else { solid };
        let seed = store.terrain_seed();
        let worldgen = *store.worldgen();
        store
            .edit(at, id, |out| out.copy_from_slice(&*generated_chunk(&worldgen, seed, at.chunk())))
            .expect("room")
            .expect("changed");
    }
}

fn first(folder: &Path) {
    let (mut file, mut store) = WorldFile::open(folder, test_shared(), ROOM, seeds).expect("new");
    change(&mut store);
    file.capture(&mut store, OLD);
    file.publish().expect("first commit");
}

fn compare(folder: &Path, expected: &ChunkStore, cut: Cut) {
    let (file, store) = open(folder);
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

#[test]
fn a_cut_does_not_follow_edits_while_the_writer_has_it() {
    let dir = Scratch::new("world-capture");
    let folder = dir.path();
    first(folder);
    let (mut file, mut store) = open(folder);
    let mut expected =
        ChunkStore::new(seeds().terrain, test_shared().worldgen(), test_shared().table().kinds, ROOM.chunks as usize);
    change(&mut expected);
    file.capture(&mut store, OLD);
    change(&mut store);
    file.publish().expect("old cut");
    let committed = fs::read(&file.committed).expect("old bytes");
    file.capture(&mut store, NEW);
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
    let (mut file, _) = WorldFile::open(folder, test_shared(), ROOM, seeds).expect("new");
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
    let (file, store) = open(folder);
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
        let error = crate::Server::start(options, test_shared(), &[], &key, folder).err().expect("refuse before bind");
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
    let (mut file, _) = open(folder);
    file.image.chunks[0].version = u32::MAX - 2;
    file.publish().expect("near exhaustion");
    drop(file);
    let at = PLACES[0];
    for version in u32::MAX - 2..=u32::MAX {
        let (mut file, mut store) = open(folder);
        let before = store.edited_state(at.chunk()).expect("stored");
        assert_eq!(before.version, version);
        let block = store.block(at);
        let other = if block == AIR { test_block("stone") } else { AIR };
        assert_eq!(store.edit(at, block, |_| unreachable!()), Ok(None));
        let result = store.edit(at, other, |_| unreachable!());
        if version == u32::MAX {
            assert_eq!(result, Err(EditError::VersionExhausted));
            assert_eq!(store.block(at), block);
            assert_eq!(store.edited_state(at.chunk()), Some(before));
        } else {
            assert_eq!(result.expect("room").expect("changed").version, version + 1);
        }
        file.capture(&mut store, NEW);
        file.publish().expect("save");
    }
    assert_eq!(open(folder).1.edited_state(at.chunk()).expect("stored").version, u32::MAX);
}

#[test]
fn the_complete_image_is_pinned_to_its_format() {
    use crate::characters::{Character, Play};
    use mork_core::actors::position::MorkPosition;
    use mork_core::net::trust::Fingerprint;
    let mut image = Image::new(7, seeds(), ROOM);
    image.cut = NEW;
    image.used = 1;
    image.chunks[0].pos = mork_core::world::ChunkPos::new(1, -2, 3);
    image.chunks[0].version = 4;
    image.chunks[0].blocks[0] = 1;
    let position = MorkPosition { chunk: [2, 0, -1], offset: [0.25, 0.5, 0.75] };
    let mut played = Play { seconds: 12, ..Play::ZERO };
    played.fraction[0] = 17;
    image.characters.rows.push(Character { player: Fingerprint([5; 32]), position, yaw: 37, played });
    image.characters.items[..3].copy_from_slice(&[1, 0, 1]);
    image.characters.hands[0] = 2;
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
    });
    let mut bytes = Vec::new();
    codec::write(&mut bytes, &image, || Ok(())).expect("fixture");
    let format = u32::from_le_bytes(bytes[8..12].try_into().expect("format"));
    let (body, trailer) = bytes.split_at(bytes.len() - 8);
    let hash = body.iter().copied().fold(OFFSET_BASIS, fnv1a_step);
    assert_eq!((format, body.len(), hash), (2, 8729, 0xef12_81cd_2671_8cf0));
    assert_eq!(trailer, hash.to_le_bytes());
}

#[test]
fn one_slot_per_chunk_and_no_heap_scratch() {
    let before = thread_live_bytes();
    let image = Image::new(0, seeds(), ROOM);
    assert_eq!(usize::try_from(thread_live_bytes() - before).expect("allocated"), ROOM.bytes());
    drop(image);
    let dir = Scratch::new("world-bounds");
    let (mut file, mut store) = WorldFile::open(dir.path(), test_shared(), ROOM, seeds).expect("new");
    for cut in [OLD, NEW] {
        change(&mut store);
        let before = thread_allocations();
        file.capture(&mut store, cut);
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
        let (mut file, mut store) = open(&folder);
        change(&mut store);
        file.capture(&mut store, NEW);
        file.at = hold;
        file.publish().expect("publish");
        panic!("missed barrier");
    }
    let dir = Scratch::new("world-crash");
    let folder = dir.path();
    first(folder);
    let (_, mut expected) = open(folder);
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
    let (_, original) = open(folder);

    // Failure before replacement leaves the partial draft behind and the committed old cut intact.
    let (mut file, mut store) = open(folder);
    change(&mut store);
    file.capture(&mut store, NEW);
    file.at = |stage| {
        if stage == "partial" { Err(io::Error::other("injected write error before replace")) } else { Ok(()) }
    };
    let error = file.publish().expect_err("partial write must fail");
    assert!(error.to_string().contains("before replace"), "{error}");
    assert!(folder.join("world.tmp").is_file(), "partial draft was created before failure");
    drop(file);
    compare(folder, &original, OLD);

    // Failure after replacement still returns an error, while the committed name holds the complete new cut.
    let (mut file, mut store) = open(folder);
    change(&mut store);
    file.capture(&mut store, NEW);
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
    let room = Room { chunks: 2, characters: 2, slots, mobs: 2 };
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
            image.chunks[slot].blocks[at.index()] = stone;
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
    let (loaded, chunks) = WorldFile::open(folder, shared, room, existing).expect("baseline loads");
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
    let header_len = stopped_flag_at + 9 + 12; // flag + stamp + 3 section counts
    let chunk_bytes = 16 + size_of::<mork_core::world::chunk::Blocks>();
    let char_bytes = 32 + 24 + 2 + 8 + 168 * 2 + slots + 1;
    let mob_bytes = 1 + 24 + 12 + 1 + 2 + 2 + 4;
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
        img.chunks[0].blocks[0] = u16::try_from(shared.table().kinds).expect("small palette");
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

    // Malformed mob fields: unknown kind, non-hunter kind, position, velocity, footing, pitch, mode.
    {
        let mut img = valid_image();
        img.mobs[0].kind = u8::try_from(shared.actors().kinds.len()).expect("few kinds");
        refuse(&encode(&img), room, "unknown mob kind");
    }
    {
        let mut img = valid_image();
        img.mobs[0].kind = shared.actors().player_kind();
        refuse(&encode(&img), room, "no hunt or sight");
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
    // 99 names no mode, and 3 names Climb, which is never saved.
    for bad in [99_u32, 3] {
        let mut bad_mode = baseline.clone();
        let mode_at = chars_end + 1 + 24 + 12 + 1 + 2 + 2;
        bad_mode[mode_at..mode_at + 4].copy_from_slice(&bad.to_le_bytes());
        resign(&mut bad_mode);
        refuse(&bad_mode, room, "invalid mob mode");
    }
}
