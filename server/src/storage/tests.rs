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
    codec::write(File::create(folder.join("world.tmp")).expect("draft"), &file.image, || {}).expect("complete draft");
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
    codec::write(&mut bytes, &image, || {}).expect("fixture");
    let format = u32::from_le_bytes(bytes[8..12].try_into().expect("format"));
    let (body, trailer) = bytes.split_at(bytes.len() - 8);
    let hash = body.iter().copied().fold(OFFSET_BASIS, fnv1a_step);
    assert_eq!((format, body.len(), hash), (2, 8729, 0xc2bc_32ec_ce0e_85df));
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
        codec::write(io::sink(), &file.image, || {}).expect("encode");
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

pub(crate) fn hold(phase: &str) {
    if child_phase() == phase {
        block_writer(phase, || {});
    }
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
