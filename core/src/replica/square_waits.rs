//! What waits for a map square on new ground, and what ends each wait (task/client-squares, step 4b). All by hand:
//! no server and no worker thread, but the jobs run one by one on the test's own.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::tests::{advance_until, asked, bare, hold_jobs, new_ground_map, replica_and_pool_of, replica_on, serve};
use super::*;
use crate::inbox::Inbox;
use crate::predict::{Crowd, Other, ReplicaTerrain, Terrain};
use crate::session::{SQUARE_SLOTS, footprint};
use crate::workers::by_hand;
use crate::world::block::{AIR, MorkBlockTable};
use crate::world::chunk::Blocks;
use crate::world::coords::{CHUNK_EDGE_METRES, EDGE, column_index};
use crate::world::ground::{TestSquares, generate_map_chunk, map_column_top};
use crate::world::light::{ColumnTops, NO_TOP};
use crate::world::map::{square_of, square_of_voxel};
use crate::world::sky::{ColumnEdit, encode_heights};
use crate::world::store::EditEvent;
use mork_test_support::wall::HangGuard;

/// Room for a view one chunk each way on the ground, with what is kept behind it after a few leaps.
const ROOMY: MorkSessionSpec = MorkSessionSpec {
    squares: 0,
    square_buildings: 0,
    square_doors: 0,
    resident_chunks: 64,
    spare_slots: 8,
    actors: 0,
    remote_actors: 0,
    columns: 256,
    mesh_pages: 512,
    predicted_builds: 0,
    predicted_slots: 0,
};
/// The middle of the square at the origin, far enough from its borders that a view there touches no other.
const HERE: ChunkPos = ChunkPos::new(64, 0, 64);
/// The middle of the square two along, which shares its slot: 2048 m away.
const THERE: ChunkPos = ChunkPos::new(64 + 2 * 128, 0, 64);
const HOME_SQUARE: [i64; 2] = [0, 0];

fn ground_of_base() -> (MorkBlockTable, crate::world::worldgen::MorkWorldgen) {
    let world = crate::content::tests_support::base_shared();
    let mut worldgen = world.worldgen();
    worldgen.faceted = 1;
    (world.table(), worldgen)
}

fn new_replica() -> (Replica, &'static Pool) {
    let (table, worldgen) = ground_of_base();
    replica_and_pool_of(&ROOMY, &table, &worldgen)
}

fn look(replica: &mut Replica, centre: ChunkPos) {
    replica.look_from(centre, MorkViewDistance::cube(0)).expect("the view distance fits");
}

/// Takes the jobs queued, which stay out until they are run.
fn take(pool: &Pool) -> Vec<Task> {
    std::iter::from_fn(|| pool.take_for_test()).collect()
}

fn run(replica: &Replica, pool: &Pool, tasks: impl IntoIterator<Item = Task>) {
    by_hand(|hand| {
        for task in tasks {
            hand(pool, &replica.shared.inbox, task);
        }
    });
}

/// Pumps and runs what is queued until a pump queues nothing.
fn settle(replica: &mut Replica, pool: &Pool) {
    for _ in 0..50 {
        replica.advance();
        let tasks = take(pool);
        if tasks.is_empty() {
            return;
        }
        run(replica, pool, tasks);
    }
    panic!("the jobs do not end");
}

/// The chunk and column jobs and the meshes among `tasks`, by the chunk position each reads.
fn read_by(replica: &Replica, tasks: &[Task]) -> (Vec<ChunkPos>, Vec<ColumnPos>, Vec<ChunkPos>) {
    let (mut chunks, mut columns, mut meshes) = (Vec::new(), Vec::new(), Vec::new());
    for &task in tasks {
        match task {
            Task::Chunk(slot) => chunks.push(replica.api.job(slot).pos),
            Task::Column(column) => {
                let job = replica.api.column_job(column);
                columns.push(ColumnPos::new(job.x, job.z));
            }
            Task::Mesh(mesh) => meshes.push(replica.api.mesh_job(mesh).pos),
            _ => {}
        }
    }
    (chunks, columns, meshes)
}

fn squares_among(tasks: &[Task]) -> usize {
    tasks.iter().filter(|task| matches!(task, Task::Square(_))).count()
}

/// The server's ground: the map's, as a client with seed 1 makes it too.
struct Truth {
    squares: TestSquares,
    table: MorkBlockTable,
    worldgen: crate::world::worldgen::MorkWorldgen,
    made: BTreeMap<(i32, i32, i32), Box<Blocks>>,
    tops: BTreeMap<(i32, i32), ColumnTops>,
}

impl Truth {
    fn new() -> Self {
        let (table, worldgen) = ground_of_base();
        Self {
            squares: TestSquares::new(new_ground_map(), 1),
            table,
            worldgen,
            made: BTreeMap::new(),
            tops: BTreeMap::new(),
        }
    }

    fn generated(&mut self, pos: ChunkPos) -> &Blocks {
        self.made.entry((pos.x, pos.y, pos.z)).or_insert_with(|| {
            let mut blocks = crate::world::chunk::air();
            let square = square_of(pos);
            self.squares.make(square);
            let (worldgen, table, map) = (&self.worldgen, &self.table, self.squares.map());
            self.squares.read(square, |built| {
                generate_map_chunk(worldgen, table, map, built, 1, pos, &mut blocks);
            });
            blocks
        })
    }

    /// The column's tops on the map's ground, with no edit laid over them.
    fn map_tops(&mut self, column: ColumnPos) -> &ColumnTops {
        self.tops.entry((column.x, column.z)).or_insert_with(|| {
            let edge = i32::try_from(EDGE).expect("chunk edge");
            let (base_x, base_z) = (column.x * edge, column.z * edge);
            let square = square_of_voxel(base_x, base_z);
            self.squares.make(square);
            let (worldgen, table, map) = (&self.worldgen, &self.table, self.squares.map());
            let mut tops = [NO_TOP; AREA];
            self.squares.read(square, |built| {
                for z in 0..EDGE {
                    for x in 0..EDGE {
                        let (at_x, at_z) =
                            (base_x + i32::try_from(x).expect("local x"), base_z + i32::try_from(z).expect("local z"));
                        tops[column_index(x, z)] =
                            map_column_top(worldgen, map, built, 1, at_x, at_z, |id| table.opaque(id));
                    }
                }
            });
            tops
        })
    }

    fn state_of_generated(&mut self, pos: ChunkPos) -> ChunkState {
        let hash = crate::world::codec::chunk_hash(self.generated(pos).iter().copied());
        ChunkState { version: 0, hash }
    }

    /// A voxel no chunk has where `index` is, whatever it has there.
    fn other_voxel(&self, blocks: &Blocks, index: usize) -> Voxel {
        bare(if blocks[index].block() == self.worldgen.slab { AIR } else { self.worldgen.slab })
    }
}

fn parcel_of(replica: &Replica, blocks: &Blocks) -> Option<Parcel> {
    let mut bytes = Vec::new();
    crate::world::codec::encode(blocks, &mut bytes);
    replica.shared.inbox.put(&bytes)
}

fn answer_never_edited(replica: &mut Replica, truth: &mut Truth, pos: ChunkPos) {
    let state = truth.state_of_generated(pos);
    replica.on_event(Event::ChunkState { pos, state, parcel: None });
}

/// The chunk at `pos` answered whole, as edited once: the generated chunk with its first voxel another.
fn answer_edited(replica: &mut Replica, truth: &mut Truth, pos: ChunkPos) {
    let mut blocks = Box::new(*truth.generated(pos));
    blocks[0] = truth.other_voxel(&blocks, 0);
    let hash = crate::world::codec::chunk_hash(blocks.iter().copied());
    let parcel = parcel_of(replica, &blocks).expect("a free buffer");
    replica.on_event(Event::ChunkState { pos, state: ChunkState { version: 1, hash }, parcel: Some(parcel) });
}

/// Answers each column asked for as one no edit has touched, and drops the other commands.
fn answer_columns(replica: &mut Replica) {
    while let Some(command) = replica.shared.try_next_command() {
        if let Command::WantColumn(column) = command {
            let state = ColumnState { version: 0, hash: heights_hash(&[SEEDED; AREA]) };
            replica.on_event(Event::ColumnState { column, state, parcel: None });
        }
    }
}

fn hear_heights(replica: &mut Replica, column: ColumnPos) {
    let mut heights = [SEEDED; AREA];
    heights[5] = 30;
    let mut bytes = Vec::new();
    encode_heights(&heights, &mut bytes);
    let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
    let state = ColumnState { version: 1, hash: heights_hash(&heights) };
    replica.on_event(Event::ColumnState { column, state, parcel: Some(parcel) });
}

fn column_of(pos: ChunkPos) -> ColumnPos {
    ColumnPos::new(pos.x, pos.z)
}

fn column_record(replica: &Replica, column: ColumnPos) -> &Column {
    &replica.tables.columns[replica.column_index(column).expect("followed")]
}

fn entry_of(replica: &Replica, pos: ChunkPos) -> &Entry {
    &replica.tables.entries[replica.entry_of(pos).expect("wanted")]
}

const TURNED: [ChunkPos; 3] = [ChunkPos::new(10, 0, 10), ChunkPos::new(20, 0, 20), ChunkPos::new(30, 0, 30)];

/// A view turned back before all was let go: what was tried while away and found its square not there, a column's
/// tops and a mesh, starts again, though nothing was made anew. With `made_anew` the other square of the slot is
/// being made as the view turns back, and all wait for this one to be made again.
fn turn_back(made_anew: bool) {
    let (mut replica, pool) = new_replica();
    let mut truth = Truth::new();
    let [meshed, reading, parcelled] = TURNED;
    look(&mut replica, HERE);
    settle(&mut replica, pool);
    for pos in TURNED {
        replica.want(pos).expect("room");
    }
    answer_columns(&mut replica);
    settle(&mut replica, pool);
    answer_never_edited(&mut replica, &mut truth, meshed);
    let generating = take(pool);
    answer_never_edited(&mut replica, &mut truth, reading);
    let held = take(pool);
    assert_eq!((generating.len(), held.len()), (1, 1), "a chunk job each");

    // Away, with nothing let go. The first job's chunk is due a mesh, and a column hears new heights.
    replica.limits.held_changes = 0;
    look(&mut replica, THERE);
    run(&replica, pool, generating);
    hear_heights(&mut replica, column_of(parcelled));
    replica.advance();
    let away = take(pool);
    assert_eq!((read_by(&replica, &away).1.len(), read_by(&replica, &away).2.len()), (0, 0), "nothing on its way out");
    assert_eq!(squares_among(&away), 0, "the slot is read, so the other square waits");
    assert!(entry_of(&replica, meshed).drawing.due && column_record(&replica, column_of(parcelled)).pending.is_some());

    let other = made_anew.then(|| {
        run(&replica, pool, held.clone());
        replica.advance();
        let tasks = take(pool);
        assert_eq!(squares_among(&tasks), 1, "the other square is handed out");
        tasks
    });
    look(&mut replica, HERE);
    answer_edited(&mut replica, &mut truth, parcelled);
    if let Some(other) = other {
        replica.advance();
        assert_eq!(take(pool), [], "the slot is being made, so nothing reads it");
        run(&replica, pool, other);
        replica.advance();
        let anew = take(pool);
        assert_eq!(squares_among(&anew), 1, "this square is made anew");
        run(&replica, pool, anew);
    }
    replica.advance();
    let tasks = take(pool);
    let (chunk_jobs, column_jobs, mesh_jobs) = read_by(&replica, &tasks);
    assert!(column_jobs.contains(&column_of(parcelled)), "the column's tops: {column_jobs:?}");
    // With the square made anew, the job that held its slot has brought its chunk too.
    let due = if made_anew { vec![meshed, reading] } else { vec![meshed] };
    assert_eq!((chunk_jobs, mesh_jobs), (vec![parcelled], due), "the parcel and the due meshes");
}

#[test]
fn a_view_that_turns_back_to_a_square_still_there_wakes_what_waited() {
    turn_back(false);
    turn_back(true);
}

#[test]
fn an_edit_is_built_while_its_square_is_away() {
    let (mut replica, pool) = new_replica();
    let mut truth = Truth::new();
    look(&mut replica, HERE);
    settle(&mut replica, pool);
    answer_columns(&mut replica);
    answer_never_edited(&mut replica, &mut truth, HERE);
    settle(&mut replica, pool);
    assert!(entry_of(&replica, HERE).drawing.mesh.is_some());

    // Away and back, with nothing let go and the other square of the slot still being made: the chunk is in view,
    // its square is not.
    let held_changes = std::mem::replace(&mut replica.limits.held_changes, 0);
    look(&mut replica, THERE);
    replica.advance();
    let other = take(pool);
    assert_eq!(squares_among(&other), 1, "the other square is being made");
    look(&mut replica, HERE);
    replica.limits.held_changes = held_changes;
    let mut blocks = Box::new(*truth.generated(HERE));
    let voxel = truth.other_voxel(&blocks, 7);
    blocks[7] = voxel;
    let hash = crate::world::codec::chunk_hash(blocks.iter().copied());
    replica.hear_edit(EditEvent { pos: HERE, version: 1, index: 7, voxel, hash });
    settle(&mut replica, pool);
    assert_eq!(replica.chunk(HERE).expect("held").state, ChunkState { version: 1, hash }, "built without a square");
    let entry = entry_of(&replica, HERE);
    assert!(entry.drawing.due && entry.drawing.job.is_none(), "its mesh waits for the square");

    run(&replica, pool, other);
    settle(&mut replica, pool);
    let entry = entry_of(&replica, HERE);
    assert!(!entry.drawing.due && entry.drawing.job.is_none() && entry.drawing.mesh.is_some(), "meshed with the edit");
}

#[test]
fn heights_that_come_late_for_the_other_square_of_a_slot_start_nothing() {
    let (mut replica, pool) = new_replica();
    look(&mut replica, HERE);
    settle(&mut replica, pool);
    answer_columns(&mut replica);
    settle(&mut replica, pool);
    replica.limits.held_changes = 0;
    look(&mut replica, THERE);
    settle(&mut replica, pool);
    assert!(replica.read_square([2, 0], |_, _| ()).is_some(), "the slot holds the other square, wanted");

    let column = column_of(HERE);
    hear_heights(&mut replica, column);
    replica.advance();
    assert_eq!(take(pool), [], "no job reads another square than its own");
    assert!(column_record(&replica, column).pending.is_some());

    look(&mut replica, HERE);
    settle(&mut replica, pool);
    let record = column_record(&replica, column);
    assert!(record.pending.is_none() && !record.inflight && record.topped, "found once that square is back");
}

#[test]
fn no_job_is_submitted_before_its_square_is_there() {
    let (mut replica, pool) = new_replica();
    let mut truth = Truth::new();
    // At the corner of four squares.
    look(&mut replica, ChunkPos::new(0, 0, 0));
    let corner = [(-1, -1), (0, -1), (-1, 0), (0, 0)].map(|(x, z)| ChunkPos::new(x, 0, z));
    let due = ChunkPos::new(-4, 0, -4);
    for pos in corner.into_iter().chain([due]) {
        replica.want(pos).expect("room");
    }
    answer_columns(&mut replica);
    answer_never_edited(&mut replica, &mut truth, corner[0]);
    answer_never_edited(&mut replica, &mut truth, corner[1]);
    answer_edited(&mut replica, &mut truth, corner[2]);
    answer_edited(&mut replica, &mut truth, corner[3]);
    let index = replica.entry_of(due).expect("wanted");
    replica.tables.entries[index].resident = Some(Resident { slot: 0, state: ChunkState { version: 0, hash: 0 } });
    replica.tables.entries[index].drawing.due = true;
    replica.list(u32::try_from(index).expect("small"));

    let followed: Vec<ColumnPos> =
        replica.tables.columns.iter().filter(|column| column.pending.is_some()).map(|column| column.pos).collect();
    let (mut there, mut chunks, mut columns, mut meshes) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for _ in 0..3 * SQUARE_SLOTS {
        replica.advance();
        let tasks = take(pool);
        let (new_chunks, new_columns, new_meshes) = read_by(&replica, &tasks);
        let square = |pos: &ChunkPos| square_of(*pos);
        for pos in new_chunks.iter().chain(&new_meshes) {
            assert!(there.contains(&square(pos)), "{pos:?} before its square: {there:?}");
        }
        for column in &new_columns {
            assert!(there.contains(&square(&ChunkPos::new(column.x, 0, column.z))), "{column:?} too soon");
        }
        chunks.extend(new_chunks);
        columns.extend(new_columns);
        meshes.extend(new_meshes);
        for &task in &tasks {
            if let Task::Square(slot) = task {
                there.push(replica.api.square_job(slot));
            }
        }
        // The other jobs too: a mesh waits for its columns' tops.
        run(&replica, pool, tasks);
    }
    assert_eq!(there.len(), SQUARE_SLOTS as usize);
    chunks.sort();
    let mut expected = corner;
    expected.sort();
    assert_eq!(chunks, expected, "each chunk job, generated or installed, once");
    assert!(meshes.contains(&due), "{meshes:?}");
    assert!(followed.iter().any(|&column| replica.entry_of(ChunkPos::new(column.x, 0, column.z)).is_none()));
    for column in followed {
        assert_eq!(columns.iter().filter(|&&of| of == column).count(), 1, "the tops of {column:?}");
    }
    let squares = replica.stats().squares;
    assert_eq!((squares.making, squares.wakes), (0, [1; 4]), "each square woke what waited once");
}

/// Answers every want of `replica` as the server would with no edit anywhere, until it asks for no more.
fn answer_all(replica: &mut Replica, pool: &Pool, truth: &mut Truth) {
    for _ in 0..50 {
        settle(replica, pool);
        let mut chunks = Vec::new();
        let mut columns = Vec::new();
        while let Some(command) = replica.shared.try_next_command() {
            match command {
                Command::Want { pos, .. } => chunks.push(pos),
                Command::WantColumn(column) => columns.push(column),
                _ => {}
            }
        }
        if chunks.is_empty() && columns.is_empty() {
            return;
        }
        for column in columns {
            let state = ColumnState { version: 0, hash: heights_hash(&[SEEDED; AREA]) };
            replica.on_event(Event::ColumnState { column, state, parcel: None });
        }
        for pos in chunks {
            answer_never_edited(replica, truth, pos);
        }
    }
    panic!("the wants do not end");
}

#[test]
fn a_squares_first_drawn_chunk_is_timed_from_the_view_distance_reaching_it() {
    // As the client's start does: a touch at the clock's own beginning would read as none.
    crate::clock::start();
    let (mut replica, pool) = new_replica();
    let mut truth = Truth::new();
    let look = |replica: &mut Replica, x| {
        replica.look_from(ChunkPos::new(x, 0, 64), MorkViewDistance::cube(1)).expect("the view distance fits");
    };
    let slot = crate::session::square_slot([1, 0]);
    let before_touch = crate::clock::now_ns(); // wall: measure
    // A chunk of view distance and one more reach the square east, which the view distance itself does not.
    look(&mut replica, 126);
    answer_all(&mut replica, pool, &mut truth);
    assert!(replica.read_square([1, 0], |_, _| ()).is_some(), "touched, so made");
    let before_reach = crate::clock::now_ns(); // wall: measure
    look(&mut replica, 130);
    answer_all(&mut replica, pool, &mut truth);
    let squares = replica.stats().squares;
    assert_eq!(squares.drawn[slot], 1, "a square's first drawn chunk, once");
    let since_reach_us = (crate::clock::now_ns() - before_reach) / 1000; // wall: measure
    assert!(u64::from(squares.drawn_us[slot]) <= since_reach_us, "{} of {since_reach_us}", squares.drawn_us[slot]);
    let whole_us = u64::from(squares.whole_us[slot]);
    assert!(whole_us > 0 && whole_us <= (before_reach - before_touch) / 1000, "whole after {whole_us} us");
    // More of its chunks are drawn as the view goes on.
    look(&mut replica, 134);
    answer_all(&mut replica, pool, &mut truth);
    assert_eq!(replica.stats().squares.drawn[slot], 1);
}

#[test]
fn a_square_made_and_left_before_it_is_seen_is_timed_when_the_view_comes_back() {
    crate::clock::start();
    let (mut replica, pool) = new_replica();
    let mut truth = Truth::new();
    let mut walk = |replica: &mut Replica, x| {
        replica.look_from(ChunkPos::new(x, 0, 64), MorkViewDistance::cube(1)).expect("the view distance fits");
        answer_all(replica, pool, &mut truth);
    };
    let slot = crate::session::square_slot([1, 0]);
    // Touches the square east, then leaves it unseen.
    walk(&mut replica, 126);
    walk(&mut replica, 120);
    assert_eq!(replica.squares[slot].wanted, None, "left");
    walk(&mut replica, 126);
    assert_eq!(replica.stats().squares.drawn[slot], 0, "not seen yet");
    walk(&mut replica, 130);
    let squares = replica.stats().squares;
    assert_eq!((squares.drawn[slot], squares.whole_us[slot]), (1, 0), "told once, and it was whole when touched");
    // Away and back again after it is told.
    walk(&mut replica, 120);
    walk(&mut replica, 130);
    assert_eq!(replica.stats().squares.drawn[slot], 1);
}

#[test]
fn a_square_that_comes_asks_for_no_refused_chunk() {
    let (mut replica, pool) = new_replica();
    look(&mut replica, HERE);
    replica.want(HERE).expect("room");
    replica.hear_edit(EditEvent { pos: HERE, version: 3, index: 0, voxel: bare(AIR), hash: 1 });
    replica.on_event(Event::Refused { pos: HERE, reason: Refusal::FarFromPlayer });
    // Placed since the refusal, so the chunk may be asked for again, by a walk that has not come to it yet.
    replica.limits.held_checks = 0;
    replica.placed_anew();
    while replica.shared.try_next_command().is_some() {}
    settle(&mut replica, pool);
    assert!(replica.read_square(HOME_SQUARE, |_, _| ()).is_some());
    let asked: Vec<_> = asked(&replica).into_iter().filter(|&(pos, _)| pos == HERE).collect();
    assert_eq!(asked, [], "a refused chunk is left to the walk over what a look holds");
}

/// A mesh job reads the trees and rocks of the columns beside its chunk too, which at a corner of squares stand in four.
#[test]
fn a_mesh_at_a_corner_of_squares_holds_and_waits_for_all_four() {
    const CORNER: ChunkPos = ChunkPos::new(0, 0, 0);
    // The middle of the square that shares the slot of the one across the corner.
    const ACROSS: ChunkPos = ChunkPos::new(64 + 128, 0, 64 + 128);
    let (mut replica, pool) = new_replica();
    let mut truth = Truth::new();
    look(&mut replica, CORNER);
    settle(&mut replica, pool);
    answer_columns(&mut replica);
    answer_never_edited(&mut replica, &mut truth, CORNER);
    let mut mesh = Vec::new();
    for _ in 0..50 {
        replica.advance();
        let (meshes, others): (Vec<_>, Vec<_>) = take(pool).into_iter().partition(|task| matches!(task, Task::Mesh(_)));
        run(&replica, pool, others);
        mesh = meshes;
        if !mesh.is_empty() {
            break;
        }
    }
    assert_eq!(read_by(&replica, &mesh).2, [CORNER]);
    assert_eq!(replica.squares.map(|record| record.readers), [1; SQUARE_SLOTS as usize], "each of the four is read");

    // Away, with nothing let go: the slot across the corner is another square's once the mesh is made.
    let held_changes = std::mem::replace(&mut replica.limits.held_changes, 0);
    look(&mut replica, ACROSS);
    replica.advance();
    assert_eq!(squares_among(&take(pool)), 0, "the mesh job still reads the slot");
    run(&replica, pool, mesh);
    replica.advance();
    let other = take(pool);
    assert_eq!(squares_among(&other), 1, "the other square is handed out");
    run(&replica, pool, other);
    replica.touch_meshes(replica.entry_of(CORNER).expect("wanted"));

    // Back: the chunk's own square never went, and its mesh waits for the one across the corner all the same.
    look(&mut replica, CORNER);
    replica.limits.held_changes = held_changes;
    replica.advance();
    let anew = take(pool);
    assert_eq!((squares_among(&anew), read_by(&replica, &anew).2.len()), (1, 0), "a square is not there");
    assert!(replica.ground_there(CORNER), "but not the chunk's own");
    run(&replica, pool, anew);
    replica.advance();
    assert_eq!(read_by(&replica, &take(pool)).2, [CORNER], "its coming wakes the mesh");
}

#[test]
fn a_slot_is_not_made_anew_while_a_job_reads_it() {
    let (mut replica, pool) = new_replica();
    let mut truth = Truth::new();
    let [meshed, ..] = TURNED;
    look(&mut replica, HERE);
    settle(&mut replica, pool);
    replica.want(meshed).expect("room");
    answer_columns(&mut replica);
    settle(&mut replica, pool);
    answer_never_edited(&mut replica, &mut truth, meshed);
    let generating = take(pool);
    run(&replica, pool, generating);
    replica.advance();
    let mesh = take(pool);
    assert_eq!(read_by(&replica, &mesh).2, [meshed], "held in a mesh");
    replica.unwant(meshed).expect("the server is told");

    look(&mut replica, THERE);
    for _ in 0..3 {
        replica.advance();
        let tasks = take(pool);
        assert_eq!(squares_among(&tasks), 0, "the slot is read");
        run(&replica, pool, tasks);
    }
    run(&replica, pool, mesh);
    replica.advance();
    assert_eq!(squares_among(&take(pool)), 1);
}

struct Nobody;

impl Crowd for Nobody {
    fn others(&self) -> impl Iterator<Item = Other<'_>> {
        std::iter::empty()
    }

    fn told_incomplete(&self) -> bool {
        false
    }
}

/// A replica whose one worker is held as it begins the square at the origin, and what holds it.
#[allow(unsafe_code)]
fn held_making() -> (
    Replica,
    &'static Pool,
    std::thread::JoinHandle<()>,
    std::sync::MutexGuard<'static, Option<crate::session::SquareSource>>,
) {
    let (mut replica, pool) = new_replica();
    // SAFETY: the session's block is never freed.
    let held = unsafe { replica.api.hold_the_makers() };
    let worker = serve(&replica, pool);
    look(&mut replica, HERE);
    replica.advance();
    let guard = HangGuard::start();
    while replica.api.makers_begun() == 0 {
        guard.check("the worker to begin the square");
        std::thread::yield_now();
    }
    (replica, pool, worker, held)
}

#[test]
fn the_frame_reads_nothing_and_does_not_wait_while_a_square_is_made() {
    clock::start();
    let (mut replica, pool, worker, held) = held_making();
    // The column of the view's chunk has its answer, so that the square is all a read of its plants lacks.
    answer_columns(&mut replica);
    assert_eq!(replica.column_plant_mask(column_of(HERE)), Some(0));
    // Read on the test's own thread while the maker stands: a wait here would never end.
    assert!(replica.read_square(HOME_SQUARE, |_, _| ()).is_none());
    // As a walk and an aim read the plants.
    let plants = mork_test_support::content::compiled("new-ground");
    let rules = crate::content::SharedContent::load(&plants).expect("it loads").plants().expect("it has plants");
    let table = crate::world::block::MorkBlockTable::default();
    let terrain = ReplicaTerrain::with_plants(&replica, &table, &Nobody, Some(&rules));
    assert!(terrain.plant_column(column_of(HERE)).is_none());
    assert_eq!(take(pool), [], "and nothing is asked for by reading");
    drop(held);
    pool.stop();
    worker.join().expect("the worker stops");
    assert!(replica.read_square(HOME_SQUARE, |_, _| ()).is_some(), "there as soon as it is made, pumped or not");
    let terrain = ReplicaTerrain::with_plants(&replica, &table, &Nobody, Some(&rules));
    assert!(terrain.plant_column(column_of(HERE)).is_some(), "and the plants with it");
}

#[test]
fn a_session_ends_while_a_square_is_made() {
    clock::start();
    let (mut replica, pool, worker, held) = held_making();
    replica.begin_end();
    assert!(!replica.finish_end(), "the block is kept while the worker writes into it");
    drop(held);
    let guard = HangGuard::start();
    while !replica.finish_end() {
        guard.check("the making to end");
        std::thread::yield_now();
    }
    assert!(replica.api.squares().expect("new ground").read(0, HOME_SQUARE, |_| ()).is_some(), "it ran to its end");

    // The same pool and worker take the next session.
    assert!(!pool.has_tasks_out(), "no completion is left for it");
    pool.detach();
    let (table, worldgen) = ground_of_base();
    let mut next = replica_on(replica.shared, pool, &ROOMY, &table, &worldgen);
    look(&mut next, HERE);
    advance_until(&mut next, "the next session's square", |next| next.read_square(HOME_SQUARE, |_, _| ()).is_some());
    pool.stop();
    worker.join().expect("the worker stops");

    // Ended with the making only queued: nothing is made.
    let (mut queued, queued_pool) = new_replica();
    look(&mut queued, HERE);
    queued.advance();
    let task = take(queued_pool);
    assert_eq!(squares_among(&task), 1);
    queued.begin_end();
    run(&queued, queued_pool, task);
    assert_eq!(queued.api.makers_begun(), 0);
    assert!(queued.api.squares().expect("new ground").read(0, HOME_SQUARE, |_| ()).is_none());
    assert!(queued.finish_end());
}

/// A generator of the steps, the same for a seed everywhere (xorshift).
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % n as u64).expect("below a usize")
    }

    /// Between `-reach` and `reach`.
    fn near(&mut self, reach: i32) -> i32 {
        i32::try_from(self.below(2 * reach.unsigned_abs() as usize + 1)).expect("small") - reach
    }
}

/// What is sent in one order: a chunk's or a column's answers, or its changes, which may overtake them.
type Stream = (bool, bool, i32, i32);

// Boxing the heights would buy a test nothing.
#[allow(clippy::large_enum_variant)]
enum Sent {
    Chunk { pos: ChunkPos, state: ChunkState, blocks: Option<Box<Blocks>> },
    Refused(ChunkPos),
    Edit(EditEvent),
    Column { column: ColumnPos, state: ColumnState, heights: Option<Heights> },
    Change(ColumnEdit),
}

/// How far along x or z a player asks for squares, in chunks, as the real server does for a view of one chunk
/// (`player_reach` in server/src/squares/table.rs): the farther of that view and the shipped `world.sim_reach`,
/// which is the reach's 16 m, and `PLAYER_MARGIN_M`'s 184 m past it, 200 m.
const ASK_CHUNKS: i32 = (16_u32 + 184).div_ceil(CHUNK_EDGE_METRES).cast_signed();

/// A server small enough to be sure of: it answers only what was really sent, and keeps what it has said.
struct Server {
    truth: Truth,
    edits: BTreeMap<(i32, i32), Vec<(usize, Voxel)>>,
    heights: BTreeMap<(i32, i32), (u32, Heights)>,
    chunks: BTreeSet<(i32, i32)>,
    columns: BTreeSet<(i32, i32)>,
    streams: BTreeMap<Stream, VecDeque<Sent>>,
    /// The chunk the player was last put in: a chunk of a square it does not ask for from there is refused.
    placed: ChunkPos,
}

impl Server {
    fn new() -> Self {
        Self {
            truth: Truth::new(),
            edits: BTreeMap::new(),
            heights: BTreeMap::new(),
            chunks: BTreeSet::new(),
            columns: BTreeSet::new(),
            streams: BTreeMap::new(),
            placed: HERE,
        }
    }

    fn chunk(&mut self, pos: ChunkPos) -> (ChunkState, Box<Blocks>) {
        let mut blocks = Box::new(*self.truth.generated(pos));
        let edits = self.edits.get(&(pos.x, pos.z)).map_or(&[][..], Vec::as_slice);
        for &(index, voxel) in edits {
            blocks[index] = voxel;
        }
        let version = u32::try_from(edits.len()).expect("few");
        (ChunkState { version, hash: crate::world::codec::chunk_hash(blocks.iter().copied()) }, blocks)
    }

    fn column(&self, column: ColumnPos) -> (ColumnState, Heights) {
        let (version, heights) = self.heights.get(&(column.x, column.z)).copied().unwrap_or((0, [SEEDED; AREA]));
        (ColumnState { version, hash: heights_hash(&heights) }, heights)
    }

    fn send(&mut self, stream: Stream, sent: Sent) {
        self.streams.entry(stream).or_default().push_back(sent);
    }

    /// Whether the player asks for the square of `pos`: whether its reach touches it.
    fn asks(&self, pos: ChunkPos) -> bool {
        let sides = [-ASK_CHUNKS, ASK_CHUNKS];
        let corner = |x, z| square_of(ChunkPos::new(self.placed.x + x, 0, self.placed.z + z));
        sides.into_iter().any(|x| sides.into_iter().any(|z| corner(x, z) == square_of(pos)))
    }

    fn take_commands(&mut self, replica: &Replica) {
        while let Some(command) = replica.shared.try_next_command() {
            match command {
                Command::Want { pos, full } => {
                    let stream = (false, false, pos.x, pos.z);
                    if !self.asks(pos) {
                        self.chunks.remove(&(pos.x, pos.z));
                        self.send(stream, Sent::Refused(pos));
                        continue;
                    }
                    self.chunks.insert((pos.x, pos.z));
                    let (state, blocks) = self.chunk(pos);
                    let blocks = (full || state.version > 0).then_some(blocks);
                    self.send(stream, Sent::Chunk { pos, state, blocks });
                }
                Command::WantColumn(column) => {
                    self.columns.insert((column.x, column.z));
                    let (state, heights) = self.column(column);
                    let heights = (state.version > 0).then_some(heights);
                    self.send((true, false, column.x, column.z), Sent::Column { column, state, heights });
                }
                Command::Unwant(pos) => {
                    self.chunks.remove(&(pos.x, pos.z));
                }
                Command::UnwantColumn(column) => {
                    self.columns.remove(&(column.x, column.z));
                }
                _ => {}
            }
        }
    }

    /// Changes a voxel of a chunk the client has asked for, or a height of a column.
    fn change(&mut self, dice: &mut Dice) {
        if dice.below(3) == 0 {
            let Some(&(x, z)) = self.columns.iter().nth(dice.below(self.columns.len().max(1))) else { return };
            let column = ColumnPos::new(x, z);
            let (state, mut heights) = self.column(column);
            let index = dice.below(AREA);
            heights[index] = 1 + i32::try_from(
                (usize::try_from(heights[index].max(0)).expect("not negative") + 1 + dice.below(7)) % 40,
            )
            .expect("small");
            let (version, hash) = (state.version + 1, heights_hash(&heights));
            self.heights.insert((x, z), (version, heights));
            let change =
                ColumnEdit { column, version, index: u8::try_from(index).expect("an area"), top: heights[index], hash };
            self.send((true, true, x, z), Sent::Change(change));
        } else {
            let Some(&(x, z)) = self.chunks.iter().nth(dice.below(self.chunks.len().max(1))) else { return };
            let pos = ChunkPos::new(x, 0, z);
            let (_, blocks) = self.chunk(pos);
            let index = dice.below(blocks.len());
            let voxel = self.truth.other_voxel(&blocks, index);
            self.edits.entry((x, z)).or_default().push((index, voxel));
            let (ChunkState { version, hash }, _) = self.chunk(pos);
            let index = u16::try_from(index).expect("a voxel index");
            self.send((false, true, x, z), Sent::Edit(EditEvent { pos, version, index, voxel, hash }));
        }
    }

    /// Delivers the next of one stream, picked by `at`; false where there is none, or no buffer for it.
    fn deliver(&mut self, replica: &mut Replica, at: usize) -> bool {
        let Some(&stream) = self.streams.keys().nth(at % self.streams.len().max(1)) else { return false };
        let queue = self.streams.get_mut(&stream).expect("its key");
        let sent = queue.pop_front().expect("no stream is kept empty");
        let event = match &sent {
            Sent::Chunk { pos, state, blocks } => {
                let parcel = blocks.as_ref().map(|blocks| parcel_of(replica, blocks));
                (parcel != Some(None)).then(|| Event::ChunkState { pos: *pos, state: *state, parcel: parcel.flatten() })
            }
            Sent::Column { column, state, heights } => {
                let parcel = heights.as_ref().map(|heights| {
                    let mut bytes = Vec::new();
                    encode_heights(heights, &mut bytes);
                    replica.shared.inbox.put(&bytes)
                });
                (parcel != Some(None)).then(|| Event::ColumnState {
                    column: *column,
                    state: *state,
                    parcel: parcel.flatten(),
                })
            }
            &Sent::Refused(pos) => Some(Event::Refused { pos, reason: Refusal::FarFromPlayer }),
            &Sent::Edit(edit) => {
                replica.hear_edit(edit);
                None
            }
            &Sent::Change(change) => {
                replica.hear_change(change);
                None
            }
        };
        let blocked = event.is_none() && matches!(sent, Sent::Chunk { .. } | Sent::Column { .. });
        if let Some(event) = event {
            replica.on_event(event);
        }
        if blocked {
            queue.push_front(sent);
        }
        if queue.is_empty() {
            self.streams.remove(&stream);
        }
        !blocked
    }
}

/// Gives job slots back, without the pump `release_jobs` makes.
fn free(replica: &mut Replica, slots: Vec<u32>) {
    for slot in slots {
        replica.tables.free_slots.push(slot);
    }
}

/// Answers everything and runs every job until nothing is left to do, in a bounded number of pumps.
fn drain(
    seed: u64,
    replica: &mut Replica,
    server: &mut Server,
    out: &mut Vec<Task>,
    run: &mut dyn FnMut(&Pool, &Inbox, Task),
    pool: &Pool,
) {
    for _ in 0..60 {
        server.take_commands(replica);
        let mut at = 0;
        while at < server.streams.len() {
            at = if server.deliver(replica, at) { 0 } else { at + 1 };
        }
        for task in out.drain(..) {
            run(pool, &replica.shared.inbox, task);
        }
        replica.advance();
        out.extend(take(pool));
        // What the pump asked for is on the server's side before the run is judged to be over.
        server.take_commands(replica);
        if out.is_empty() && server.streams.is_empty() && replica.is_at_rest() {
            return;
        }
    }
    panic!("seed {seed}: never at rest, {} jobs, {} streams", out.len(), server.streams.len());
}

fn view_around(centre: ChunkPos) -> impl Iterator<Item = ChunkPos> {
    (-1..=1).flat_map(move |x| (-1..=1).map(move |z| ChunkPos::new(centre.x + x, 0, centre.z + z)))
}

fn refused_in_view(replica: &Replica, centre: ChunkPos) -> Vec<ChunkPos> {
    view_around(centre).filter(|&pos| entry_of(replica, pos).refused.is_some()).collect()
}

/// One run of `steps` random steps of the seed, then the view stays and the player is put in it: a bounded number of
/// pumps must bring everything in view to what the server holds.
fn every_wait_ends_from(seed: u64, steps: usize) {
    let (mut replica, pool) = new_replica();
    let mut server = Server::new();
    let mut dice = Dice(seed);
    let view = MorkViewDistance { horizontal: 1, ..MorkViewDistance::cube(0) };
    // Few changes a pump, so that a view turned back finds chunks on their way out still held.
    replica.limits.held_changes = 2;
    let (mut centre, mut before) = (HERE, HERE);
    replica.look_from(centre, view).expect("fits");
    let (mut out, mut held) = (Vec::new(), None);
    by_hand(|run| {
        for _ in 0..steps {
            match dice.below(200) {
                0..3 => {
                    std::mem::swap(&mut centre, &mut before);
                    replica.look_from(centre, view).expect("fits");
                }
                3..6 => {
                    // Nine squares, at a square's middle or its border.
                    let [x, z] = [0; 2].map(|_| {
                        let side = i32::try_from(dice.below(3)).expect("small") * 128;
                        side + [0, 64][dice.below(2)] + dice.near(2)
                    });
                    (before, centre) = (centre, ChunkPos::new(x, 0, z));
                    replica.look_from(centre, view).expect("fits");
                }
                6..9 => {
                    // Far enough from the view that the square across a border is asked for from some places and not others.
                    server.placed = ChunkPos::new(centre.x + dice.near(40), 0, centre.z + dice.near(40));
                    replica.placed_anew();
                }
                9..29 => server.change(&mut dice),
                29..60 => server.take_commands(&replica),
                60..110 => {
                    server.deliver(&mut replica, dice.below(usize::MAX));
                }
                110..155 => {
                    if !out.is_empty() {
                        let task = out.swap_remove(dice.below(out.len()));
                        run(pool, &replica.shared.inbox, task);
                    }
                }
                155..195 => replica.advance(),
                195..197 => while replica.shared.send_command(Command::Disconnect) {},
                _ => match held.take() {
                    Some(slots) => free(&mut replica, slots),
                    None => held = Some(hold_jobs(&mut replica)),
                },
            }
            out.extend(take(pool));
        }

        free(&mut replica, held.take().unwrap_or_default());
        // Drained once as the player lies, then placed in the view: what only the placement would bring is no wait
        // that ended by itself.
        drain(seed, &mut replica, &mut server, &mut out, run, pool);
        holds_the_servers_word(seed, &replica, &mut server, centre);
        server.placed = centre;
        replica.placed_anew();
        drain(seed, &mut replica, &mut server, &mut out, run, pool);
        assert_eq!(refused_in_view(&replica, centre), [], "seed {seed}: refused where the player is");
    });
    holds_the_servers_word(seed, &replica, &mut server, centre);
}

#[allow(unsafe_code)] // the tops are read while the replica is at rest
fn holds_the_servers_word(seed: u64, replica: &Replica, server: &mut Server, centre: ChunkPos) {
    assert!(!replica.pool.has_tasks_out(), "seed {seed}: tops are read at rest");
    let refused = refused_in_view(replica, centre);
    for pos in view_around(centre).filter(|pos| !refused.contains(pos)) {
        let (state, blocks) = server.chunk(pos);
        let at = format!("seed {seed}: {pos:?}");
        let resident = entry_of(replica, pos).resident.unwrap_or_else(|| panic!("{at} is not held"));
        assert_eq!(resident.state, state, "{at}");
        let wrong = (0..blocks.len()).find(|&i| replica.api.chunk_voxel(resident.slot, i) != Some(blocks[i]));
        assert_eq!(wrong, None, "{at}: a voxel is not the server's");
        for c in 0..NEIGHBOUR_COLUMNS {
            let [dx, dz] = neighbour_column_offset(c);
            let column = ColumnPos::new(pos.x + dx, pos.z + dz);
            let (state, heights) = server.column(column);
            let record = column_record(replica, column);
            let lit = record.held.is_some_and(|held| held.version == state.version);
            assert!(lit, "{at}: {column:?} holds {:?}, the server {state:?}", record.held);
            assert_eq!(replica.tables.heights[replica.column_index(column).expect("followed")], heights, "{at}");
            assert!(record.topped && record.pending.is_none() && !record.inflight, "{at}: {column:?} has no tops");
            let mut tops = *server.truth.map_tops(column);
            for (top, &height) in tops.iter_mut().zip(&heights) {
                if height != SEEDED {
                    *top = height;
                }
            }
            let index = u32::try_from(replica.column_index(column).expect("followed")).expect("a column record");
            // SAFETY: no job is out, and none is asked for while `replica` is borrowed.
            assert!(unsafe { replica.api.held_tops(index) } == &tops, "{at}: {column:?} has other tops");
        }
    }
    let due: Vec<_> = replica
        .tables
        .entries
        .iter()
        .zip(replica.tables.places.iter())
        .filter(|(entry, place)| {
            place.is_some() && entry.resident.is_some() && (entry.drawing.due || entry.drawing.job.is_some())
        })
        .map(|(entry, _)| entry.pos)
        .collect();
    assert_eq!(due, [], "seed {seed}: a mesh is owed");
    assert!(replica.squares.iter().all(|record| record.readers == 0), "seed {seed}: a slot is read");
}

const STEPS: usize = 500;

/// Seeds on which an old way of waiting, put back by itself, leaves a wait that never ends: an answer for a chunk on
/// its way out thrown away unheard (121), waking on a square's completion alone (2), and asking whether the slot holds
/// a square instead of whether it holds this one (5).
const SEEDS: [u64; 3] = [121, 2, 5];

#[test]
fn every_wait_ends() {
    clock::start();
    for seed in SEEDS {
        every_wait_ends_from(seed, STEPS);
    }
}

#[test]
#[ignore = "a search for seeds, run by hand"]
fn every_wait_ends_on_many_seeds() {
    clock::start();
    let fails = |&seed: &u64| std::panic::catch_unwind(|| every_wait_ends_from(seed, STEPS)).is_err();
    let failed: Vec<u64> = (1..=200).filter(fails).collect();
    assert_eq!(failed, Vec::<u64>::new());
}

/// The figures of task/client-squares step 4b: what the waking pass, a pump of `after_look` and the slots' room cost.
#[test]
#[ignore = "figures, printed: run in a release build"]
fn square_wait_figures() {
    use std::time::Instant;
    clock::start();
    let spec = MorkSessionSpec { resident_chunks: 63 * 63 * 7, columns: 65 * 65, mesh_pages: 63 * 63 * 7, ..ROOMY };
    let view = MorkViewDistance { horizontal: 31, vertical: 3, ..MorkViewDistance::cube(0) };
    let spread = |mut times: Vec<f64>| {
        times.sort_by(f64::total_cmp);
        format!("median {:.3} ms, least {:.3}, most {:.3}", times[times.len() / 2], times[0], times[times.len() - 1])
    };
    let (table, worldgen) = ground_of_base();
    for (name, centre) in [("few", ChunkPos::new(-28, 0, 64)), ("nearly all", ChunkPos::new(64, 0, 64))] {
        let (mut replica, _) = replica_and_pool_of(&spec, &table, &worldgen);
        replica.look_from(centre, view).expect("fits");
        for x in -31..=31 {
            for z in -31..=31 {
                for y in -3..=3 {
                    replica.want(ChunkPos::new(centre.x + x, y, centre.z + z)).expect("room");
                    while replica.shared.try_next_command().is_some() {}
                }
            }
        }
        for (entry, place) in replica.tables.entries.iter_mut().zip(replica.tables.places.iter()) {
            if place.is_some() {
                entry.server = Some(Word::of(1, 1));
                entry.drawing.due = true;
            }
        }
        for column in replica.tables.columns.iter_mut() {
            column.pending = Some(ColumnMode::Fresh);
        }
        let square = [0, 0];
        let held = replica.tables.places.iter().flatten().count();
        let matching = replica.tables.places.iter().flatten().filter(|&&pos| square_of(pos) == square).count();
        let times = (0..41)
            .map(|_| {
                while replica.tables.retry_entries.take().is_some() {}
                while replica.tables.retry_columns.take().is_some() {}
                while replica.tables.to_mesh.pop().is_some() {}
                for entry in replica.tables.entries.iter_mut() {
                    entry.drawing.listed = false;
                }
                let began = Instant::now(); // wall: measure
                replica.wake_square(square);
                began.elapsed().as_secs_f64() * 1e3 // wall: measure
            })
            .collect();
        println!("waking pass, {name}: {matching} of {held} entries: {}", spread(times));

        // A pump's worth of the walk over what a look holds: first with nothing to do, then with every chunk behind.
        replica.limits.held_checks = 4096;
        for (what, behind) in [("current", false), ("behind", true)] {
            for entry in replica.tables.entries.iter_mut() {
                entry.server = behind.then(|| Word::of(1, 1));
                entry.drawing.due = false;
                entry.ask = Ask::Open;
            }
            let mut checked = 0;
            let times = (0..41)
                .map(|_| {
                    replica.placed_anew();
                    while replica.shared.try_next_command().is_some() {}
                    let left = replica.after_look_left;
                    let began = Instant::now(); // wall: measure
                    replica.after_look(0);
                    let took = began.elapsed().as_secs_f64() * 1e3; // wall: measure
                    checked = left - replica.after_look_left;
                    took
                })
                .collect();
            println!("after_look, {what}: {checked} checked of {held}: {}", spread(times));
        }
    }
    let map = new_ground_map();
    for (name, spec) in [("64 chunks", ROOMY), ("27,783 chunks", spec)] {
        let (old, new) = (footprint(&spec), footprint(&spec.with_squares_of(Some(&map))));
        println!("session of {name}: without the slots (old ground, or before) {old:?} B, with them {new:?} B");
    }
}
