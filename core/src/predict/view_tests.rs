//! What the aim reads (`Overlaid::voxel`) of a voxel that both a predicted build and the edits heard
//! of the chunk speak of, over a real replica whose jobs are not taken until a test advances it: an
//! edit's job stays in flight, and what comes after it waits.

use std::thread::JoinHandle;

use super::view::Overlaid;
use super::{Builds, Crowd, Judgement, Other, ReplicaTerrain};
use crate::build::{Build, Look};
use crate::crack_grids::tests::{empty, read};
use crate::cracks::AsOf;
use crate::protocol::{CrackWord, DamageWord};
use crate::replica::tests::{
    ORIGIN, SPEC, advance_until, exhaust_edit_pool, generated_at_origin, hold_jobs, release_jobs, replica_and_pool,
    send_chunk, serve,
};
use crate::replica::{Collision, Replica};
use crate::shared::Event;
use crate::workers::Pool;
use crate::world::VoxelPos;
use crate::world::block::{AIR, MorkBlockId, MorkBlockTable};
use crate::world::chunk::Blocks;
use crate::world::codec::chunk_hash;
use crate::world::coords::local_xyz;
use crate::world::store::{ChunkState, EditEvent};
use crate::world::voxel::{PLAYER_WORK, Voxel};

struct Nobody;

impl Crowd for Nobody {
    fn others(&self) -> impl Iterator<Item = Other<'_>> {
        std::iter::empty()
    }

    fn told_incomplete(&self) -> bool {
        false
    }
}

fn worked(block: MorkBlockId) -> Voxel {
    Voxel::new(block, PLAYER_WORK).expect("it fits")
}

/// The chunk at `ORIGIN` as the server has it (`blocks`, `version`) and a replica that holds its
/// version 0.
struct Told {
    /// The player's predicted builds, which note the edits heard as the replica takes them.
    builds: Builds,
    replica: Replica,
    pool: &'static Pool,
    worker: JoinHandle<()>,
    blocks: Box<Blocks>,
    version: u32,
}

/// The voxel the player builds at, air as the chunk is generated, and another of the chunk.
fn voxels(blocks: &Blocks) -> (usize, usize) {
    let built = blocks.iter().position(|voxel| voxel.block() == AIR).expect("open air");
    (built, (built + 1) % blocks.len())
}

fn position(index: usize) -> VoxelPos {
    let (x, y, z) = local_xyz(index);
    let [x, y, z] = [x, y, z].map(|c| i32::try_from(c).expect("within a chunk"));
    VoxelPos::new(x, y, z)
}

impl Told {
    fn held() -> Self {
        crate::clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let worker = serve(&replica, pool);
        let blocks = generated_at_origin();
        replica.want(ORIGIN).expect("room");
        let state = ChunkState { version: 0, hash: chunk_hash(blocks.iter().copied()) };
        replica.on_event(Event::ChunkState { pos: ORIGIN, state, parcel: None });
        advance_until(&mut replica, "the chunk to be held", |replica| replica.chunk(ORIGIN).is_some());
        Self { builds: Builds::new(), replica, pool, worker, blocks, version: 0 }
    }

    fn state(&self) -> ChunkState {
        ChunkState { version: self.version, hash: chunk_hash(self.blocks.iter().copied()) }
    }

    /// The server changes a voxel, and the replica does not hear of it.
    fn missed(&mut self, index: usize, voxel: Voxel) {
        self.blocks[index] = voxel;
        self.version += 1;
    }

    fn edit(&mut self, index: usize, voxel: Voxel) {
        self.missed(index, voxel);
        let ChunkState { version, hash } = self.state();
        let index = u16::try_from(index).expect("a voxel index");
        let edit = EditEvent { pos: ORIGIN, version, index, voxel, hash };
        // As the client takes it: the builds note it, and the replica takes it.
        self.builds.hear(edit.pos.voxel(usize::from(edit.index)), edit.version);
        self.replica.hear_edit(edit);
    }

    /// The server tells its state, and sends the whole chunk as it asks to be repaired with.
    fn repair(&mut self) {
        let state = self.state();
        self.digest();
        send_chunk(&mut self.replica, state, &self.blocks);
    }

    /// The server tells its state.
    fn digest(&mut self) {
        let state = self.state();
        self.replica.on_event(Event::Digest { pos: ORIGIN, state });
    }

    fn stands_on(&self, index: usize) -> Collision {
        let table = crate::content::tests_support::test_shared().table();
        let terrain = ReplicaTerrain::new(&self.replica, &table, &Nobody);
        Overlaid { terrain: &terrain, builds: &self.builds }.collision(position(index))
    }

    fn aim(&self, index: usize) -> Option<Voxel> {
        let table = crate::content::tests_support::test_shared().table();
        let terrain = ReplicaTerrain::new(&self.replica, &table, &Nobody);
        Overlaid { terrain: &terrain, builds: &self.builds }.voxel(position(index))
    }

    /// Lets every job run, and ends the worker.
    fn settle(mut self) -> Self {
        let state = self.state();
        advance_until(&mut self.replica, "the server's state to be held", |replica| {
            replica.chunk(ORIGIN).is_some_and(|chunk| chunk.state == state)
        });
        self
    }

    fn end(self) {
        self.pool.stop();
        self.worker.join().expect("the worker ends");
    }
}

fn look() -> Look {
    Look::along([0.0, -1.0, 0.0]).expect("a direction")
}

fn placing(index: usize) -> Build {
    Build::Place { at: position(index), block: 1, look: look() }
}

/// The player's place of block 1 at `index`, sent and judged to land.
fn pending(index: usize) -> Builds {
    let mut builds = Builds::new();
    builds.open(1, &MorkBlockTable::default());
    assert!(builds.insert(1, placing(index), None));
    builds.judge(1, Judgement::Landed);
    builds
}

/// The player's place of block 1 at `index`, landed at `version`.
fn landed(index: usize, version: u32) -> Builds {
    let mut builds = Builds::new();
    builds.open(1, &MorkBlockTable::default());
    assert!(builds.insert(1, placing(index), None));
    assert!(builds.land(1, version));
    builds
}

#[test]
fn a_break_heard_behind_a_held_repair_hides_the_landed_place_it_broke() {
    let mut told = Told::held();
    let (at, beside) = voxels(&told.blocks);
    told.edit(beside, worked(2));
    told.missed(at, worked(1));
    told.builds = landed(at, told.version);
    told.repair();
    told.edit(at, worked(AIR));
    assert_eq!(told.replica.heard_version(ORIGIN), Some(1), "the repair and the break are not contiguous yet");
    assert_eq!(told.aim(at), Some(worked(AIR)), "the break is newer than the place");
    let told = told.settle();
    assert_eq!(told.aim(at), Some(worked(AIR)));
    told.end();
}

/// A hash that differs at the version held: the edits behind the repair are contiguous from it, and are
/// counted by `heard_version` as ever.
#[test]
fn a_break_behind_a_repair_of_the_held_version_hides_the_landed_place_it_broke() {
    let mut told = Told::held();
    let (at, beside) = voxels(&told.blocks);
    told.blocks[beside] = worked(2);
    told.repair();
    told.edit(at, worked(1));
    told.builds = landed(at, told.version);
    told.edit(at, worked(AIR));
    assert_eq!(told.replica.heard_version(ORIGIN), Some(2));
    assert_eq!(told.aim(at), Some(worked(AIR)));
    let told = told.settle();
    assert_eq!(told.aim(at), Some(worked(AIR)));
    told.end();
}

#[test]
fn the_newest_edit_heard_of_a_voxel_is_the_one_a_landed_build_is_held_against() {
    let mut told = Told::held();
    let (at, _) = voxels(&told.blocks);
    told.edit(at, worked(2));
    told.missed(at, worked(1));
    told.builds = landed(at, told.version);
    told.repair();
    assert_eq!(told.aim(at), Some(worked(1)), "the place is newer than the edit in flight");
    told.edit(at, worked(AIR));
    told.edit(at, worked(2));
    assert_eq!(told.replica.voxel(position(at)), Some(worked(2)), "queued after queued, and after the one in flight");
    assert_eq!(told.aim(at), Some(worked(2)));
    let told = told.settle();
    assert_eq!(told.aim(at), Some(worked(2)));
    told.end();
}

#[test]
fn a_landed_build_newer_than_the_edit_heard_of_its_voxel_shows() {
    let mut told = Told::held();
    let (at, _) = voxels(&told.blocks);
    told.edit(at, worked(2));
    told.builds = landed(at, told.version + 1);
    assert_eq!(told.aim(at), Some(worked(1)));
    told.end();
}

#[test]
fn an_edit_heard_of_another_voxel_hides_no_landed_build() {
    let mut told = Told::held();
    let (at, beside) = voxels(&told.blocks);
    told.edit(beside, worked(2));
    told.missed(at, worked(1));
    told.builds = landed(at, told.version);
    told.repair();
    told.edit(beside, worked(AIR));
    assert_eq!(told.aim(at), Some(worked(1)));
    assert_eq!(told.aim(beside), Some(worked(AIR)));
    told.end();
}

/// A build not yet landed has no version to be older than an edit: it is the replay's to judge again.
#[test]
fn an_edit_heard_of_its_voxel_hides_no_build_still_pending() {
    let mut told = Told::held();
    let (at, _) = voxels(&told.blocks);
    told.edit(at, worked(2));
    told.builds = pending(at);
    assert_eq!(told.aim(at), Some(worked(1)));
    told.end();
}

/// The player's place at `at` landed and then broken, the break heard behind a repair that is held: the aim,
/// with its builds, and the voxel there before the place.
fn broken_behind_a_held_repair() -> (Told, usize, usize, Voxel) {
    let mut told = Told::held();
    let (at, beside) = voxels(&told.blocks);
    let was = told.blocks[at];
    told.edit(beside, worked(2));
    told.missed(at, worked(1));
    told.builds = landed(at, told.version);
    told.repair();
    told.edit(at, worked(AIR));
    assert_eq!(told.aim(at), Some(worked(AIR)), "the break is heard");
    (told, at, beside, was)
}

#[test]
fn a_broken_place_stays_broken_when_a_later_gap_takes_the_break_from_the_queue() {
    let (mut told, at, beside, _) = broken_behind_a_held_repair();
    told.missed(beside, worked(1));
    told.missed(beside, worked(2));
    told.digest();
    assert_eq!(told.aim(at), Some(worked(AIR)), "the break is still read");
    told.end();
}

#[test]
fn a_broken_place_stays_broken_when_the_queue_overflows() {
    let (mut told, at, beside, was) = broken_behind_a_held_repair();
    for block in [1, 2, 1] {
        told.edit(beside, worked(block));
        assert_eq!(told.aim(at), Some(worked(AIR)), "the break is still queued");
    }
    exhaust_edit_pool(&mut told.replica);
    told.edit(beside, worked(2));
    assert_eq!(told.aim(at), Some(was), "the place is not shown again");
    told.end();
}

#[test]
fn a_broken_place_stays_broken_when_a_newer_chunk_covers_the_break() {
    let (mut told, at, ..) = broken_behind_a_held_repair();
    told.repair();
    assert_eq!(told.aim(at), Some(worked(AIR)), "the break is read until the chunk that has it is installed");
    let told = told.settle();
    assert_eq!(told.aim(at), Some(worked(AIR)));
    told.end();
}

#[test]
fn a_break_heard_before_the_place_is_said_to_have_landed_hides_it() {
    let mut told = Told::held();
    let (at, beside) = voxels(&told.blocks);
    told.builds = pending(at);
    told.edit(beside, worked(2));
    told.missed(at, worked(1));
    let placed_at = told.version;
    told.missed(beside, worked(1));
    told.edit(at, worked(AIR));
    assert_eq!(told.aim(at), Some(worked(1)), "a pending build has no version to be passed");
    assert!(told.builds.land(1, placed_at));
    assert_eq!(told.aim(at), Some(worked(AIR)), "the break, heard past a gap, and not the place");
    told.end();
}

/// The place's outcome is lost and the break's is not: the break's entry leaves once the chunk held has it,
/// and the place's waits to expire.
#[test]
fn a_place_under_a_landed_break_stays_broken_after_the_break_has_left() {
    let mut told = Told::held();
    let (at, _) = voxels(&told.blocks);
    told.builds.open(2, &MorkBlockTable::default());
    assert!(told.builds.insert(1, placing(at), None));
    told.builds.judge(1, Judgement::Landed);
    assert!(told.builds.insert(2, Build::Break { at: position(at), look: look() }, None));
    told.builds.judge(2, Judgement::Landed);
    told.edit(at, worked(1));
    told.edit(at, worked(AIR));
    told.builds.retire(2);
    assert!(told.builds.land(2, told.version));
    assert_eq!(told.aim(at), Some(worked(AIR)));
    assert_eq!(told.stands_on(at), Collision::Voxel(worked(AIR)));
    let mut told = told.settle();
    let replica = &told.replica;
    told.builds.leave(|chunk| replica.chunk_held(chunk));
    assert_eq!(told.builds.len(), 1, "the place's entry is all that is left");
    assert_eq!(told.aim(at), Some(worked(AIR)));
    assert_eq!(told.stands_on(at), Collision::Voxel(worked(AIR)));
    told.end();
}

/// One job builds a run of edits, and a build that landed at a version inside it is handed to the
/// server's word as soon as the run is under way, not only at a chunk of that very version.
#[test]
fn a_landed_build_hands_over_in_the_middle_of_a_run() {
    let mut told = Told::held();
    let (at, beside) = voxels(&told.blocks);
    let held = hold_jobs(&mut told.replica);
    told.edit(beside, worked(2));
    told.edit(at, worked(1));
    told.builds = landed(at, told.version);
    told.edit(beside, worked(AIR));
    release_jobs(&mut told.replica, held);
    assert_eq!(told.replica.chunk(ORIGIN).map(|chunk| chunk.state.version), Some(0), "the run is not built yet");
    let written = told.builds.written(position(at), || told.replica.heard_version(ORIGIN));
    assert_eq!(written, None, "the server's word has passed the build");
    assert_eq!((told.aim(at), told.stands_on(at)), (Some(worked(1)), Collision::Voxel(worked(1))));
    let mut told = told.settle();
    let replica = &told.replica;
    told.builds.leave(|chunk| replica.chunk_held(chunk));
    assert_eq!(told.builds.len(), 0, "the chunk held has passed it");
    told.end();
}

/// The terrain keeps the chunk it read last, which a voxel of another chunk must not be answered from.
#[test]
fn a_terrain_asked_across_two_chunks_answers_each_from_its_own() {
    let told = Told::held();
    let table = crate::content::tests_support::test_shared().table();
    let terrain = ReplicaTerrain::new(&told.replica, &table, &Nobody);
    let terrain = Overlaid { terrain: &terrain, builds: &told.builds };
    let (here, unheld) = (position(0), VoxelPos::new(-1, 0, 0));
    for at in [here, unheld, here, position(1), unheld] {
        assert_eq!(terrain.collision(at), told.replica.collision(at), "{at:?}");
    }
    assert_ne!(terrain.collision(here), terrain.collision(unheld), "the two differ");
    told.end();
}

#[test]
fn a_crack_marks_the_voxel_over_it_only_while_that_is_drawn_as_air() {
    let told = Told::held();
    let solid = |index: usize| told.blocks[index].block() != AIR;
    let layer = 16 * 16;
    let pairs = 0..told.blocks.len() - layer;
    // A block with open air over it, and one under another block.
    let open = pairs.clone().find(|&at| solid(at) && !solid(at + layer)).expect("a surface");
    let buried = pairs.clone().find(|&at| solid(at) && solid(at + layer)).expect("ground");
    let mut told = told;
    for index in [open, buried] {
        let word = CrackWord { at: position(index), stage: 2, version: told.version };
        told.replica.on_crack(AsOf::end_of(1), DamageWord::Block(word), position(index));
    }
    let mut grids = empty();
    let mut over = |builds: &Builds, index: usize| {
        grids.fill_from(&told.replica, builds);
        (read(&grids, position(index)), read(&grids, position(index + layer)))
    };
    assert_eq!((over(&Builds::new(), open), over(&Builds::new(), buried)), ((2, 2), (2, 0)), "as the server says");
    assert_eq!(over(&pending(open + layer), open), (2, 0), "a block the player put there is no air");
    let mut dug = Builds::new();
    dug.open(1, &MorkBlockTable::default());
    assert!(dug.insert(1, Build::Break { at: position(buried + layer), look: look() }, None));
    dug.judge(1, Judgement::Landed);
    assert_eq!(over(&dug, buried), (2, 2), "a block the player dug away is");
    told.end();
}
