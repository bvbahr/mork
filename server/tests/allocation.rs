//! The server against the static-allocation decision (D-PSG42SGCEEZ762OS), judged per kind of
//! thread: the sim and the generation threads allocate nothing once the server has started, in
//! steady ticks and across a client leaving and another taking its seat; the network runtime, which
//! lives on tokio's and quinn's heap, does not grow it. The allocations the network runtime still
//! makes are not hidden: quinn's on every datagram received (B-QT3VLXEBVDOZI5X5) and the copy of
//! every datagram sent into a `Bytes` (B-KW4EBVR2F5X5OMTY) are what the control counts.

mod support;

use std::sync::{Mutex, MutexGuard, Once, PoisonError};
use std::time::{Duration, Instant};

use mork_capi::state::MorkConnState;
use mork_core::movement::MoveInput;
use mork_core::net::test_peers::join_and_stall;
use mork_core::session::MorkSessionSpec;
use mork_core::world::block::{AIR, LAMP, STONE};
use mork_core::world::sky::UNTOUCHED;
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};
use mork_server::{Server, threads};
use mork_test_support::{
    CountingAllocator, Group, GroupNames, group_allocations, group_live_bytes, name_groups, thread_allocations,
};
use support::{Player, ScriptedClient, start_server, start_server_with, wait_for};

#[global_allocator]
static COUNTING: CountingAllocator = CountingAllocator;

/// The counts are the process's, so the tests of this binary run one at a time.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

const TICK_HZ: u32 = 30;
const SPEC: MorkSessionSpec =
    MorkSessionSpec { resident_chunks: 64, spare_slots: 8, actors: 0, columns: 36, mesh_pages: 256 };
/// The walk asks for a column of chunks, two by two, at each of the first `SPANS + 2` places along
/// x, and in each span for the two chunks the player stands in and on. It holds those chunks, and
/// the columns they and the ring around them are lit from.
const _: () = assert!(
    (SPANS + 2) * 4 + (SPANS + 1) * 2 <= SPEC.resident_chunks && (SPANS + 4) * 4 <= SPEC.columns,
    "the walk's session holds what the walk asks for"
);
/// Long enough for the transport's buffers to reach the size steady play keeps them at.
const WARM_UP: Duration = Duration::from_secs(4);
/// Control messages that take the control stream's queue of them through the blocks steady play
/// fills, which a walk's few wants would take spans to: tokio allocates a block of 32 slots
/// whenever the tail of the channel moves into a new one, and keeps up to three it is done with
/// for reuse.
const CONTROL_WARM_UP_MESSAGES: usize = 4 * 32;
/// Each of the spans whose network heaps are compared, after one span of play that is not: the
/// first walk into new columns grows the runtime's buffers to what walking keeps them at. A leak
/// of one allocation a tick raises the floor in every span; a buffer that grows once, as an
/// amortised one may, raises it in one only, and is not a leak. So the heap counts as growing when
/// its floor rises across all of them.
const SPAN: Duration = Duration::from_secs(1);
const SPANS: u32 = 3;
const PUMP_INTERVAL: Duration = Duration::from_millis(1);
/// A height, in voxels, in the second chunk up, above the terrain of the places the walk edits.
const ABOVE_GROUND: i32 = 30;
/// Where a player looks to place a block: at the ground a step ahead of it.
const LOOKING_DOWN: [f32; 3] = [0.6, -1.0, 0.0];
/// Where a player looks to break the ground it stands on.
const STRAIGHT_DOWN: [f32; 3] = [0.0, -1.0, 0.0];
/// The edge, in chunks, of the cube the meshing client holds: every chunk of its centre's has all
/// its neighbours.
const MESHED_EDGE: i32 = 3;
/// The meshing client's session: the cube and its columns, with few spare slots, so that the 27
/// meshes an edit asks for find no room in one pump and wait for the next.
const MESHED_SPEC: MorkSessionSpec =
    MorkSessionSpec { resident_chunks: 27, spare_slots: 4, actors: 0, columns: 25, mesh_pages: 256 };
const MESHED_WITHIN: Duration = Duration::from_secs(20);
/// Pumps after the edited chunk is meshed again, ample for its neighbours to be too.
const REMESH_PUMPS: u32 = 100;

/// Takes the turn, after naming the groups, which is once per process.
fn serialized() -> MutexGuard<'static, ()> {
    static NAMED: Once = Once::new();
    let turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    NAMED.call_once(|| {
        name_groups(GroupNames { sim: threads::SIM, generation: threads::GENERATION, network: threads::NETWORK });
    });
    turn
}

/// A column of chunks at `x`, which a client walking along the world asks for next.
fn column(x: i32) -> Vec<ChunkPos> {
    (0..2).flat_map(|z| (0..2).map(move |y| ChunkPos::new(x, y, z))).collect()
}

/// A client that has joined and holds its first column, and the chunk its player landed in, which
/// it aims at the ground in.
fn join(server: &Server) -> ScriptedClient {
    let mut client = ScriptedClient::start(None);
    client.enter(server.local_addr());
    client.pump_until("the player to land", |view| view.player.tick > 0 && view.player.grounded);
    client.begin_world(&SPEC);
    walk_to(&mut client, 0);
    let [x, y, z] = client.player().position.chunk;
    let held = client.view().world.chunks_resident;
    client.want(ChunkPos::new(x, y, z));
    client.pump_until("the chunk it stands in", |view| view.world.chunks_resident == held + 1);
    client
}

/// Asks for the column at `x` and pumps until it is held.
fn walk_to(client: &mut ScriptedClient, x: i32) {
    let held = client.view().world.chunks_resident as usize;
    for pos in column(x) {
        client.want(pos);
    }
    client.pump_until("the column", |view| view.world.chunks_resident as usize == held + column(x).len());
}

/// Asks for the chunk the player stands in and the one below it, if the client does not hold them,
/// wherever its walk took it, and pumps until they are held: the ground it aims at is in them.
fn hold_around_player(client: &mut ScriptedClient) {
    let [x, y, z] = client.player().position.chunk;
    let held = client.view().world.chunks_resident;
    let mut asked = 0;
    for pos in [ChunkPos::new(x, y, z), ChunkPos::new(x, y - 1, z)] {
        if client.held(pos).is_none() {
            client.want(pos);
            asked += 1;
        }
    }
    client.pump_until("the chunks around the player", |view| view.world.chunks_resident == held + asked);
}

/// Plays a tick as a client does: one input for each tick heard, walking ahead and turning, so that
/// the player crosses into chunks the sim has yet to hold.
fn keep_walking(client: &mut ScriptedClient) {
    let heard = client.view().last_server_tick;
    let yaw = u16::try_from(heard * 400 % 65536).expect("wrapped to a turn");
    client.walk_once_a_tick(MoveInput { forward: 127, strafe: 0, yaw, jump: false });
}

/// A span of steady play: both clients walk on to the column at `x`, which the generation threads
/// build and the sim sends, while the ticks go on. Says the least the network runtime held in it.
fn play_span(server: &Server, clients: &mut [ScriptedClient], x: i32) -> i64 {
    // The operator edits a chunk both clients follow; the sim applies it and tells them. A stone
    // high above the ground also raises a height, so that the column's change, its digest and its
    // heights' encoding are made too.
    server.edit(VoxelPos::new(3 + x, 5, 7), LAMP).expect("the edit is allowed").expect("the voxel changes");
    server.edit(VoxelPos::new(3 + x, ABOVE_GROUND, 7), STONE).expect("the edit is allowed");
    assert_ne!(server.column_state(ColumnPos::new(0, 0)), UNTOUCHED, "a stone above the ground moved a height");
    // Taking it away finds the top below it again, which the sim does by reading what it holds.
    server.edit(VoxelPos::new(3 + x, ABOVE_GROUND, 7), AIR).expect("the edit is allowed");
    let mut floor = i64::MAX;
    for client in &mut *clients {
        walk_to(client, x);
        floor = floor.min(group_live_bytes(Group::Network));
    }
    // Each player breaks the ground it stands on and places a block against the ground it looks
    // at, which the sim judges and applies as it does the operator's.
    for client in &mut *clients {
        hold_around_player(client);
        if let Some(ground) = client.aim(STRAIGHT_DOWN) {
            client.build(ground.breaking());
        }
        if let Some(placing) = client.aim(LOOKING_DOWN).and_then(|aim| aim.placing(STONE)) {
            client.build(placing);
        }
    }
    let until = Instant::now() + SPAN;
    while Instant::now() < until {
        for client in &mut *clients {
            keep_walking(client);
        }
        floor = floor.min(group_live_bytes(Group::Network));
        std::thread::sleep(PUMP_INTERVAL);
    }
    floor
}

/// Sends the server `CONTROL_WARM_UP_MESSAGES`: lets the chunk the player stands in go and wants it
/// again, over and over, and pumps until it is held again.
fn warm_up_control(client: &mut ScriptedClient) {
    let held = client.view().world.chunks_resident;
    let [x, y, z] = client.player().position.chunk;
    let pos = ChunkPos::new(x, y, z);
    for _ in 0..CONTROL_WARM_UP_MESSAGES / 2 {
        client.unwant(pos);
        client.want(pos);
    }
    client.pump_until("the chunk it stands in, again", |view| view.world.chunks_resident == held);
}

fn pump_for(clients: &mut [ScriptedClient], span: Duration) {
    let until = Instant::now() + span;
    while Instant::now() < until {
        for client in &mut *clients {
            assert_eq!(client.view().state, MorkConnState::Connected);
        }
        std::thread::sleep(PUMP_INTERVAL);
    }
}

/// Pumps the clients for `span`, each sending an input a tick that stands its player still.
fn stand_for(clients: &mut [ScriptedClient], span: Duration) {
    let until = Instant::now() + span;
    while Instant::now() < until {
        for client in &mut *clients {
            assert_eq!(client.view().state, MorkConnState::Connected);
            client.walk_once_a_tick(MoveInput::default());
        }
        std::thread::sleep(PUMP_INTERVAL);
    }
}

/// The negative control of the groups: a thread named as the server names its own allocates, and
/// the group of that name counts it, so a count of none is not for want of looking.
fn registers(group: Group, prefix: &str) {
    let before = group_allocations(group);
    std::thread::Builder::new()
        .name(format!("{prefix}-control"))
        .spawn(|| std::hint::black_box(vec![0_u8; 64]).len())
        .expect("a thread starts")
        .join()
        .expect("the control thread ends");
    assert!(group_allocations(group) > before, "{prefix} threads are not counted as {group:?}");
}

/// What the sim and the generation threads have allocated so far.
fn owned_threads_allocations() -> (u64, u64) {
    (group_allocations(Group::Sim), group_allocations(Group::Generation))
}

#[test]
fn steady_ticks_allocate_nothing_on_the_sim_and_generation_threads_and_grow_no_network_heap() {
    let _one = serialized();
    registers(Group::Sim, threads::SIM);
    registers(Group::Generation, threads::GENERATION);
    let server = start_server(TICK_HZ, None);
    let mut clients = vec![join(&server), join(&server)];
    clients.iter_mut().for_each(warm_up_control);
    // Sending inputs, so that the input stream, its buffers and the reader's frame on the server
    // among them, is opened and sized before the counting starts, as it is in steady play.
    stand_for(&mut clients, WARM_UP);
    let warmed_up = play_span(&server, &mut clients, 1);

    let stats_before = server.stats();
    let before = owned_threads_allocations();
    let network_before = group_allocations(Group::Network);
    let started_at: Vec<_> = clients.iter_mut().map(|client| client.player().position).collect();
    let spans = 2..=i32::try_from(SPANS).expect("a few spans") + 1;
    let network_floors: Vec<_> = spans.map(|x| play_span(&server, &mut clients, x)).collect();
    let (sim, generation) = {
        let after = owned_threads_allocations();
        (after.0 - before.0, after.1 - before.1)
    };
    let stats = server.stats();
    let ticks = stats.ticks - stats_before.ticks;
    println!(
        "steady play: {ticks} ticks with two clients walking; the sim made {sim} allocations, the generation \
         threads {generation}; the network runtime's live bytes held at {network_floors:?}, after {warmed_up} in \
         the first span"
    );
    assert!(ticks > 0, "the server did not tick");
    let (breaks, placings) =
        (stats.breaks_applied - stats_before.breaks_applied, stats.placings_applied - stats_before.placings_applied);
    assert!(
        breaks > 0 && placings > 0,
        "the players did not both break and place in the counted spans: {breaks} breaks and {placings} placings \
         applied, {} builds ignored",
        stats.builds_ignored() - stats_before.builds_ignored()
    );
    for (client, from) in clients.iter_mut().zip(&started_at) {
        let [dx, _, dz] = from.to(&client.player().position);
        assert!(dx.hypot(dz) > 1.0, "a player that was told to walk for {SPANS} spans moved {} m", dx.hypot(dz));
    }
    // The negative control: the network runtime does allocate, so the groups are being told apart.
    assert!(group_allocations(Group::Network) > network_before, "the network group was never counted");
    assert_eq!((sim, generation), (0, 0), "a thread that owns the world allocated");
    assert!(
        !network_floors.windows(2).all(|pair| pair[1] > pair[0]),
        "the network runtime's heap grew in every span of steady play: {network_floors:?}"
    );
}

/// The client's pumps, on the thread that calls them, while its chunks arrive and the workers light
/// and mesh them, and while an edit is meshed again: everything they touch was sized with the
/// session.
#[test]
fn the_clients_pumps_allocate_nothing_while_its_chunks_are_meshed() {
    let _one = serialized();
    let server = start_server(TICK_HZ, None);
    let mut client = ScriptedClient::start(None);
    client.enter(server.local_addr());
    client.begin_world(&MESHED_SPEC);
    let window: Vec<ChunkPos> = (0..MESHED_EDGE)
        .flat_map(|x| (0..MESHED_EDGE).flat_map(move |y| (0..MESHED_EDGE).map(move |z| ChunkPos::new(x, y, z))))
        .collect();
    for &pos in &window {
        client.want(pos);
    }

    let mut allocations = 0;
    let mut pumped = 0;
    let mut pump = |client: &mut ScriptedClient| {
        let before = thread_allocations();
        client.view();
        allocations += thread_allocations() - before;
        pumped += 1;
        std::thread::sleep(PUMP_INTERVAL);
    };
    let started = Instant::now();
    while !window.iter().all(|&pos| client.mesh_version(pos).is_some()) {
        assert!(started.elapsed() < MESHED_WITHIN, "the window was not meshed");
        pump(&mut client);
    }
    let centre = ChunkPos::new(1, 1, 1);
    let edit = server.edit(VoxelPos::new(21, 21, 21), LAMP).expect("the edit is allowed").expect("the voxel changes");
    while client.mesh_version(centre).is_none_or(|version| version < edit.version) {
        assert!(started.elapsed() < MESHED_WITHIN, "the edit was not meshed");
        pump(&mut client);
    }
    // A stone above the ground raises a height, which the client applies and lights its chunks
    // from anew: the column's change is applied, and found by a worker, and the chunks remeshed.
    let column = ColumnPos::new(1, 1);
    server.edit(VoxelPos::new(21, ABOVE_GROUND + 16, 21), STONE).expect("the edit is allowed");
    let raised = server.column_state(column);
    assert_ne!(raised, UNTOUCHED, "a stone above the ground moved a height");
    while client.column_state(column) != Some(raised) {
        assert!(started.elapsed() < MESHED_WITHIN, "the raised height was not applied");
        pump(&mut client);
    }
    // The neighbours the edit's light may reach are meshed again after it.
    for _ in 0..REMESH_PUMPS {
        pump(&mut client);
    }
    // Taking the stone away lowers the height again, which is applied the same way.
    server.edit(VoxelPos::new(21, ABOVE_GROUND + 16, 21), AIR).expect("the edit is allowed");
    let lowered = server.column_state(column);
    while client.column_state(column) != Some(lowered) {
        assert!(started.elapsed() < MESHED_WITHIN, "the lowered height was not applied");
        pump(&mut client);
    }
    for _ in 0..REMESH_PUMPS {
        pump(&mut client);
    }
    println!(
        "the client meshed {} chunks and an edit over {pumped} pumps, which made {allocations} allocations",
        window.len()
    );
    assert_eq!(allocations, 0, "the client's pumps allocated");
}

#[test]
fn a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads() {
    let _one = serialized();
    let server = start_server(TICK_HZ, None);
    let mut stays = vec![join(&server)];
    let mut leaves = join(&server);
    pump_for(&mut stays, WARM_UP);

    let before = owned_threads_allocations();
    leaves.disconnect();
    leaves.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    wait_for("the seat to be free", || server.stats(), |stats| stats.seats_held == 1);
    let mut returns = join(&server);
    pump_for(&mut stays, WARM_UP);
    walk_to(&mut returns, 1);
    let after = owned_threads_allocations();

    println!(
        "a leave and a join: the sim made {} allocations, the generation threads {}",
        after.0 - before.0,
        after.1 - before.1
    );
    assert_eq!(after, before, "a seat's leave or join allocated on a thread that owns the world");
    assert_eq!(server.stats().connections.len(), 2);
}

/// A stream window that takes the welcome but no chunk's answer after it.
const STALLED_WINDOW: u32 = 600;

/// A session that ends while an answer is on its way, its client having broken the protocol on
/// its input stream while its control stream gave the answer no room, gives the answer's buffer
/// back: the next client in the seat is answered in it, without allocating.
#[test]
fn a_session_ended_while_an_answer_waits_to_be_sent_leaves_the_answer_buffer_to_the_next() {
    let _one = serialized();
    // One seat and one buffer for answers that carry blocks: the one the stalled answer was in.
    let server = start_server_with(TICK_HZ, None, |mut content| {
        (content.capacity.players, content.capacity.chunk_answers_in_flight) = (1, 1);
        content
    });
    let address = server.local_addr();
    let runtime = tokio::runtime::Runtime::new().expect("a runtime for the raw clients");
    let wants = || (0..4).map(|x| ChunkPos::new(x, 0, 0));
    let stalled = runtime.block_on(join_and_stall(address, &Player::new().key(), STALLED_WINDOW, wants()));
    let stalled = stalled.expect("joined");
    wait_for("the answer to be held up", || stalled.holds_the_server_back(), |held| *held);
    runtime.block_on(stalled.breach_the_input_stream()).expect("breached");
    wait_for("the seat to be free", || server.stats(), |stats| stats.sessions_ended_lost == 1 && stats.seats_held == 0);

    let before = owned_threads_allocations();
    let wanted = server.stats().chunks_served + wants().count() as u64;
    let next = runtime.block_on(join_and_stall(address, &Player::new().key(), u32::MAX >> 2, wants()));
    let _next = next.expect("joined");
    wait_for("the next client's answers", || server.stats().chunks_served, |&now| now == wanted);
    let after = owned_threads_allocations();
    assert_eq!(after, before, "the next client's answers were built in a buffer that had lost its room");
}
