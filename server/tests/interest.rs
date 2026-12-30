//! The view distance follows the camera: a client that looks from somewhere
//! new wants the chunks around it and lets go those left behind, and the server follows what it
//! lets go no longer. A view distance walked in a straight line stays within the session it was
//! sized with: the chunks, the columns and the mesh pages it holds stay bounded, and its pumps
//! allocate nothing (D-PSG42SGCEEZ762OS), nor do the server's sim and generation threads.

mod support;

use std::sync::Once;
use std::time::Duration;

use mork_capi::timings::MorkTiming;
use mork_core::replica::{MorkViewDistance, MorkWorldStats};
use mork_core::session::MorkSessionSpec;
use mork_core::world::{ChunkPos, VoxelPos};
use mork_server::threads;
use mork_test_support::wall::{HangGuard, Stopwatch};
use mork_test_support::{CountingAllocator, Group, GroupNames, group_allocations, name_groups, thread_allocations};
use support::Server;
use support::{ScriptedClient, start_server, wait_for};

#[global_allocator]
static COUNTING: CountingAllocator = CountingAllocator;

const TICK_HZ: u32 = 30;
const PUMP_INTERVAL: Duration = Duration::from_millis(1);

/// How many chunks each way the walked view distance reaches, and the chunks and columns within
/// it.
const RADIUS: u32 = 3;
const VIEW_DISTANCE_CHUNKS: u32 = (2 * RADIUS + 1).pow(3);
const VIEW_DISTANCE_COLUMNS: u32 = (2 * RADIUS + 3).pow(2);
/// Meshed at every level, each over a share of the view distance like the base set's, so that
/// each step meshes chunks again at the level they come to, and keeps others at theirs across a
/// border.
const VIEW_DISTANCE: MorkViewDistance = MorkViewDistance { coarse_beyond: [1, 2], ..MorkViewDistance::cube(RADIUS) };
/// The walk's session: the view distance, a slab of chunks kept behind it, and the columns of both.
const SPEC: MorkSessionSpec = MorkSessionSpec {
    squares: 0,
    square_buildings: 0,
    square_doors: 0,
    resident_chunks: VIEW_DISTANCE_CHUNKS + (2 * RADIUS + 1).pow(2),
    spare_slots: 16,
    actors: 0,
    remote_actors: 0,
    columns: VIEW_DISTANCE_COLUMNS + 2 * (2 * RADIUS + 3),
    mesh_pages: 1024,
    predicted_builds: 0,
    predicted_slots: 0,
};
/// Where the walk starts, a chunk above the ground of the world, and how far along x it goes.
const START: ChunkPos = ChunkPos::new(0, 1, 0);
const WALKED_CHUNKS: i32 = 24;
/// How far the view distance leaps each time in the run that follows the walk, in chunks, and how
/// many leaps it makes: each is to a view distance that shares nothing with the one before, a pump
/// after it was asked for, so chunks are let go before the server's answer for them has come.
const LEAP: i32 = 2 * RADIUS.cast_signed() + 2;
const LEAPS: i32 = 40;

/// Names the server's groups of threads, which is once per process.
fn name_server_groups() {
    static NAMED: Once = Once::new();
    NAMED.call_once(|| {
        name_groups(GroupNames {
            sim: threads::SIM,
            generation: threads::GENERATION,
            network: threads::NETWORK,
            client_network: mork_capi::state::NET_THREADS,
        });
    });
}

fn joined(server: &Server, spec: &MorkSessionSpec) -> ScriptedClient {
    let mut client = ScriptedClient::start(None);
    client.enter(server.local_addr());
    client.begin_world(spec);
    client
}

/// A client's pumps, with what they allocated on its thread.
struct Pumped {
    client: ScriptedClient,
    pumps: u64,
    allocations: u64,
    /// The most the client held at once of what the session bounds.
    most: Most,
}

#[derive(Debug, Default)]
struct Most {
    wanted: u32,
    resident: u32,
    columns: u32,
    pages: u32,
}

impl Pumped {
    fn pump(&mut self) -> MorkWorldStats {
        let before = thread_allocations();
        let world = self.client.view().world;
        self.allocations += thread_allocations() - before;
        self.pumps += 1;
        self.most = Most {
            wanted: self.most.wanted.max(world.chunks_wanted),
            resident: self.most.resident.max(world.chunks_resident),
            columns: self.most.columns.max(world.columns_held),
            pages: self.most.pages.max(world.pages_live),
        };
        std::thread::sleep(PUMP_INTERVAL); // wall: pace
        world
    }

    /// Pumps until the client holds, and has meshed, all within its view distance.
    fn until_the_view_distance_is_there(&mut self, what: &str) -> MorkWorldStats {
        let mut guard = HangGuard::start();
        loop {
            let world = self.pump();
            if world.view_distance_chunks > 0 && world.view_distance_meshed == world.view_distance_chunks {
                return world;
            }
            guard.saw((world.view_distance_meshed.into(), world.view_distance_chunks.into()));
            guard.check(format_args!("{what}: {world:?}"));
        }
    }
}

/// Letting go of a chunk stops the server following it or sending its edits, and wanting it again delivers
/// its current state; runs as a phase of
/// `a_view_distance_walked_in_a_straight_line_stays_within_its_session_and_allocates_nothing`.
fn a_chunk_let_go_is_followed_no_longer(server: &Server, client: &mut ScriptedClient) {
    let (kept, gone) = (ChunkPos::new(0, 0, 0), ChunkPos::new(4, 0, 0));
    client.want(kept);
    client.want(gone);
    client.pump_until("both chunks", |view| view.world.chunks_resident == 2);
    let followed = || (server.stats().chunks_followed, server.stats().columns_followed);
    assert_eq!(wait_for("the server to follow both", followed, |&(chunks, _)| chunks == 2), (2, 18));

    client.unwant(gone);
    assert_eq!(client.view().world.chunks_resident, 1);
    assert!(client.held(gone).is_none() && client.held(kept).is_some());
    assert_eq!(
        wait_for("the server to follow one", followed, |&(chunks, columns)| (chunks, columns) == (1, 9)),
        (1, 9)
    );

    // An edit of the chunk let go is told to nobody; one of the chunk kept arrives as before.
    let edits_before = client.view().world.edits_applied;
    server
        .edit(VoxelPos::new(4 * 16 + 3, 5, 3), support::lamp())
        .expect("the edit is allowed")
        .expect("the voxel changes");
    let edit =
        server.edit(VoxelPos::new(3, 5, 3), support::lamp()).expect("the edit is allowed").expect("the voxel changes");
    client.pump_until("the edit of the chunk kept", |view| view.world.edits_applied > edits_before);
    assert_eq!(client.held(kept).map(|(state, _)| state.version), Some(edit.version));
    assert_eq!(client.view().world.edits_applied, edits_before + 1, "only the chunk kept was told of");

    // Wanted again, the chunk comes as the server has it now.
    client.want(gone);
    client.pump_until("the chunk to come back", |view| view.world.chunks_resident == 2);
    assert_eq!(client.held(gone).map(|(state, _)| state), Some(server.chunk_state(gone)));

    client.unwant(gone);
    client.unwant(kept);
    assert_eq!(wait_for("the server to follow nothing", followed, |&followed| followed == (0, 0)), (0, 0));
    let world = client.view().world;
    assert_eq!((world.chunks_wanted, world.chunks_resident, world.columns_held, world.pages_live), (0, 0, 0, 0));
}

#[test]
fn a_view_distance_walked_in_a_straight_line_stays_within_its_session_and_allocates_nothing() {
    name_server_groups();
    let server = start_server(TICK_HZ, None);
    let mut walker = Pumped { client: joined(&server, &SPEC), pumps: 0, allocations: 0, most: Most::default() };
    a_chunk_let_go_is_followed_no_longer(&server, &mut walker.client);
    walker.client.look_from(START, VIEW_DISTANCE);
    let world = walker.until_the_view_distance_is_there("the first view distance");
    assert!(
        world.view_distance_chunks <= VIEW_DISTANCE_CHUNKS && world.view_distance_chunks > VIEW_DISTANCE_CHUNKS / 2,
        "{world:?}"
    );
    assert!(world.pages_live > 0, "the surface has faces to draw");

    // From here the session block is all the client has: the walk allocates nothing on its thread,
    // and nothing on the server's threads that own the world.
    (walker.pumps, walker.allocations) = (0, 0);
    let owners_before = (group_allocations(Group::Sim), group_allocations(Group::Generation));
    let served_before = server.stats().chunks_served;
    let let_go_before = walker.client.view().world.chunks_let_go;
    let walking = Stopwatch::start();

    // A walk: each step waits for all within the view distance.
    for step in 1..=WALKED_CHUNKS {
        walker.client.look_from(ChunkPos::new(START.x + step, START.y, START.z), VIEW_DISTANCE);
        walker.until_the_view_distance_is_there("a step of the walk");
    }
    let walk_took = walking.wall();
    walk_took.report("interest.walk.seconds");
    let let_go_walking = walker.client.view().world.chunks_let_go - let_go_before;
    // A run: the held volume is centred anew before its chunks arrive, so chunks are let go while
    // they are on their way, and their answers arrive for nobody.
    for leap in 1..=LEAPS {
        walker.client.look_from(ChunkPos::new(START.x + WALKED_CHUNKS + leap * LEAP, START.y, START.z), VIEW_DISTANCE);
        walker.pump();
    }
    let world = walker.until_the_view_distance_is_there("the view distance at the end of the run");

    let stats = server.stats();
    let owners_after = (group_allocations(Group::Sim), group_allocations(Group::Generation));
    println!(
        "a view distance of {} chunks walked {WALKED_CHUNKS} chunks in {walk_took:?} and leapt {LEAPS} times: {} pumps made \
         {} allocations; the most held was {:?} of {SPEC:?}; {} chunks let go ({let_go_walking} walking), {} jobs \
         orphaned; the server served {} chunks and dropped {} answers; mesh jobs [{}] {}",
        world.view_distance_chunks,
        walker.pumps,
        walker.allocations,
        walker.most,
        world.chunks_let_go - let_go_before,
        world.jobs_orphaned,
        stats.chunks_served - served_before,
        stats.answers_dropped,
        MorkTiming::MeshJob.clock(),
        walker.client.mesh_timing(),
    );
    assert_eq!(walker.allocations, 0, "the client's pumps allocated");
    assert_eq!(owners_after, owners_before, "a thread that owns the world allocated");
    assert!(walker.most.wanted <= SPEC.resident_chunks && walker.most.columns <= SPEC.columns);
    assert!(walker.most.pages <= SPEC.mesh_pages);
    // Each step brings a slab of chunks into the view distance, and lets as much go once the room
    // is used.
    let slab = u64::from(world.view_distance_chunks / (2 * RADIUS + 1));
    assert!(let_go_walking >= (u64::from(WALKED_CHUNKS.unsigned_abs()) - 1) * slab, "{let_go_walking} let go");
    assert_eq!(world.wants_refused, 0, "the server follows what a view distance of this reach wants");
    // The server follows what the client wants, and no more: what was let go is not held for it.
    let followed = wait_for(
        "the server to follow what the client wants",
        || (server.stats().chunks_followed, server.stats().columns_followed),
        |&(chunks, columns)| chunks == u64::from(world.chunks_wanted) && columns <= u64::from(SPEC.columns),
    );
    assert!(followed.1 >= u64::from(VIEW_DISTANCE_COLUMNS), "the view distance's columns are followed: {followed:?}");
}
