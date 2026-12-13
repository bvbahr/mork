use std::io::{BufRead, BufReader, Read, Write};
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

const ROOM: u32 = 2;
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

fn refusal(folder: &Path, room: u32) -> String {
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
        ChunkStore::new(seeds().terrain, test_shared().worldgen(), test_shared().table().kinds, ROOM as usize);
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
    codec::write(File::create(&file.draft).expect("draft"), &file.image, || {}).expect("complete draft");
    assert_ne!(fs::read(&file.draft).expect("draft"), committed);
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
    }
    refuse(&original[..original.len() - 1], ROOM, "truncated world save");
    let mut damaged = original.clone();
    damaged[24] ^= 1; // Terrain seed, not the checksum itself.
    refuse(&damaged, ROOM, "checksum mismatch");
    let mut extra = original.clone();
    extra.push(0);
    refuse(&extra, ROOM, "unexpected data");
    refuse(&original, ROOM - 1, "Increase max_edited_chunks");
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
fn one_slot_per_chunk_and_no_heap_scratch() {
    let before = thread_live_bytes();
    let image = Image::new(0, seeds(), ROOM as usize);
    assert_eq!(usize::try_from(thread_live_bytes() - before).expect("allocated"), ROOM as usize * SavedChunk::BYTES);
    drop(image);
    let dir = Scratch::new("world-bounds");
    let (mut file, mut store) = WorldFile::open(dir.path(), test_shared(), ROOM, seeds).expect("new");
    for cut in [OLD, NEW] {
        change(&mut store);
        let before = thread_allocations();
        file.capture(&mut store, cut);
        codec::write(io::sink(), &file.image, || {}).expect("encode");
        assert_eq!(thread_allocations(), before);
        file.publish().expect("publish");
    }
}

const CHILD_FOLDER: &str = "MORK_TEST_PUBLISH_FOLDER";
const CHILD_PHASE: &str = "MORK_TEST_PUBLISH_PHASE";

fn hold(phase: &str) {
    if std::env::var(CHILD_PHASE).expect("phase") == phase {
        println!("\nheld:{phase}");
        io::stdout().flush().expect("signal parent");
        let _ = io::stdin().read_exact(&mut [0]);
        panic!("parent went away");
    }
}

fn kill_at(folder: &Path, phase: &'static str) {
    let mut child = Command::new(std::env::current_exe().expect("test binary"))
        .args(["--exact", "storage::tests::crash_at_publication", "--nocapture"])
        .env(CHILD_FOLDER, folder)
        .env(CHILD_PHASE, phase)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("writer");
    let output = child.stdout.take().expect("pipe");
    let (send, receive) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        let marker = format!("held:{phase}");
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if line == marker {
                send.send(()).expect("notify");
                break;
            }
        }
    });
    let held = receive.recv_timeout(Duration::from_secs(30));
    let killed = child.kill();
    let status = child.wait().expect("reap writer");
    reader.join().expect("reader");
    held.expect("writer reached its barrier");
    killed.expect("killed");
    assert!(!status.success());
}

#[test]
fn crash_at_publication() {
    if let Some(folder) = std::env::var_os(CHILD_FOLDER) {
        let (mut file, mut store) = open(Path::new(&folder));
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
    kill_at(folder, "partial");
    compare(folder, &expected, OLD);
    change(&mut expected);
    kill_at(folder, "replaced");
    compare(folder, &expected, NEW);
}
