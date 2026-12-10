//! The server against the static-allocation decision (D-PSG42SGCEEZ762OS), judged per kind of
//! thread: the sim and the generation threads allocate nothing once the server has started, in
//! steady ticks and across a client leaving and another taking its seat; the network runtime, which
//! lives on tokio's and quinn's heap, does not grow it. The allocations the network runtime still
//! makes are not hidden: quinn's on every datagram received and the copy of
//! every datagram sent into a `Bytes` are what the control counts (B-7YKVF46JR7RUJEPJ).

mod support;

use std::sync::Once;
use std::time::{Duration, Instant};

use mork_capi::state::MorkConnState;
use mork_core::actors::stamp::STAMP_FILE;
use mork_core::build::Build;
use mork_core::movement::MoveInput;
use mork_core::net::test_peers::{join_and_stall, join_and_want, want_content};
use mork_core::session::MorkSessionSpec;
use mork_core::world::block::AIR;
use mork_core::world::sky::UNTOUCHED;
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};
use mork_server::{Server, threads};
use mork_test_support::wall::HangGuard;
use mork_test_support::{
    CountingAllocator, Group, GroupNames, group_allocations, group_live_bytes, name_groups, thread_allocations,
};
use support::{Player, ScriptedClient, start_server, start_server_of, start_server_with, wait_for};

#[global_allocator]
static COUNTING: CountingAllocator = CountingAllocator;

const TICK_HZ: u32 = 30;
const SPEC: MorkSessionSpec =
    MorkSessionSpec { resident_chunks: 64, spare_slots: 8, actors: 0, columns: 36, mesh_pages: 256 };
/// The walk asks for a column of chunks, two by two, at each of the first `SPANS + 2` places along
/// x, and in each span for the chunk the player stands in and the ones above and below it. It holds
/// those chunks, and the columns they and the ring around them are lit from.
const _: () = assert!(
    (SPANS + 2) * 4 + (SPANS + 1) * 3 <= SPEC.resident_chunks && (SPANS + 4) * 4 <= SPEC.columns,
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
/// Where a player looks to place a block: at the ground a step ahead of it, each way in turn until
/// one meets ground the client holds with room on it, as a chunk's edge or a wall may stand in
/// the first.
const LOOKING_DOWN: [[f32; 3]; 4] = [[0.6, -1.0, 0.0], [0.0, -1.0, 0.6], [-0.6, -1.0, 0.0], [0.0, -1.0, -0.6]];
/// The edge, in chunks, of the cube the meshing client holds: every chunk of its centre's has all
/// its neighbours.
const MESHED_EDGE: i32 = 3;
/// The meshing client's session: the cube and its columns, with few spare slots, so that the 27
/// meshes an edit asks for find no room in one pump and wait for the next.
const MESHED_SPEC: MorkSessionSpec =
    MorkSessionSpec { resident_chunks: 27, spare_slots: 4, actors: 0, columns: 25, mesh_pages: 256 };
/// Pumps after the edited chunk is meshed again, ample for its neighbours to be too.
const REMESH_PUMPS: u32 = 100;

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

/// A column of chunks at `x`, which a client walking along the world asks for next.
fn column(x: i32) -> Vec<ChunkPos> {
    (0..2).flat_map(|z| (0..2).map(move |y| ChunkPos::new(x, y, z))).collect()
}

/// A client that has joined and holds its first column, and the chunk its player stands in, which
/// it aims at the ground in.
fn join(server: &Server) -> ScriptedClient {
    let mut client = ScriptedClient::start(None);
    client.enter(server.local_addr());
    client.stepping();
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

/// Asks for the chunk the player stands in and the ones above and below it, if the client does not
/// hold them, wherever its walk took it, and pumps until they are held: the player's eyes, which
/// it aims from, and the ground it aims at are in them.
fn hold_around_player(client: &mut ScriptedClient) {
    let [x, y, z] = client.player().position.chunk;
    let held = client.view().world.chunks_resident;
    let mut asked = 0;
    for pos in [ChunkPos::new(x, y + 1, z), ChunkPos::new(x, y, z), ChunkPos::new(x, y - 1, z)] {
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
    client.walk_once_a_tick(MoveInput { forward: 127, strafe: 0, yaw, pitch: 0, jump: false });
}

/// What a span of play showed: the least the network runtime held in it, and how far each player
/// walked across the ground, in metres.
struct Span {
    network_floor: i64,
    walked: Vec<f32>,
}

/// A span of steady play: both clients walk on to the column at `x`, which the generation threads
/// build and the sim sends, while the ticks go on.
fn play_span(server: &Server, clients: &mut [ScriptedClient], x: i32) -> Span {
    // The operator edits a chunk both clients follow; the sim applies it and tells them. A stone
    // high above the ground also raises a height, so that the column's change, its digest and its
    // heights' encoding are made too.
    server.edit(VoxelPos::new(3 + x, 5, 7), support::lamp()).expect("the edit is allowed").expect("the voxel changes");
    server.edit(VoxelPos::new(3 + x, ABOVE_GROUND, 7), support::rock()).expect("the edit is allowed");
    assert_ne!(server.column_state(ColumnPos::new(0, 0)), UNTOUCHED, "a stone above the ground moved a height");
    // Taking it away finds the top below it again, which the sim does by reading what it holds.
    server.edit(VoxelPos::new(3 + x, ABOVE_GROUND, 7), AIR).expect("the edit is allowed");
    let mut floor = i64::MAX;
    for client in &mut *clients {
        walk_to(client, x);
        floor = floor.min(group_live_bytes(Group::Network));
    }
    // Each player places a block against the ground it looks at and breaks it again, which the sim
    // judges and applies as it does the operator's. The ground is left as it was, so that no player
    // digs or walls itself in over the spans.
    for client in &mut *clients {
        stand_still(server, client);
        hold_around_player(client);
        let placing = LOOKING_DOWN.iter().find_map(|&look| client.aim(look)?.placing(support::rock()));
        if let Some(placing) = placing {
            build_applied(client, placing);
            build_applied(client, Build::Break { at: placing.at(), look: placing.look() });
        }
    }
    let from: Vec<_> = clients.iter_mut().map(|client| client.player().position).collect();
    pump_for(clients, SPAN, |client| {
        keep_walking(client);
        floor = floor.min(group_live_bytes(Group::Network));
    });
    let walked = clients
        .iter_mut()
        .zip(&from)
        .map(|(client, from)| {
            let [dx, _, dz] = from.to(&client.player().position);
            dx.hypot(dz)
        })
        .collect();
    Span { network_floor: floor, walked }
}

/// Pumps, standing, until the player stands still on the ground, the sim holds the ground around
/// every player, and the client has heard the server's tick: then a build is judged from where
/// the client aims it, as an honest client's is. A player still walking is judged from where it
/// has walked to by the tick its build applies, and one whose ground the sim does not yet hold is
/// held, its build dropped.
fn stand_still(server: &Server, client: &mut ScriptedClient) {
    let now = server.stats().last_tick();
    client.stand_until("the player to stand still", |view| {
        view.last_server_tick >= now
            && view.player.grounded != 0
            && view.player.velocity.iter().all(|&speed| speed == 0.0)
    });
    wait_for("the ground around every player to be held", || server.stats().residency_settled, |settled| *settled);
    let now = server.stats().last_tick();
    client.pump_until("the player to hear the server's tick", |view| view.last_server_tick >= now);
}

/// Sends `build` and pumps until the sim has applied the input that carries it.
fn build_applied(client: &mut ScriptedClient, build: Build) {
    let seq = client.build(build);
    client.pump_until("the build's input to be applied", |view| view.player.applied_seq >= seq);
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

/// Pumps the clients for `span`, doing `each` to every client before each of its pumps.
fn pump_for(clients: &mut [ScriptedClient], span: Duration, mut each: impl FnMut(&mut ScriptedClient)) {
    let until = Instant::now() + span;
    while Instant::now() < until {
        for client in &mut *clients {
            each(client);
            assert_eq!(client.view().state, MorkConnState::Connected);
        }
        std::thread::sleep(PUMP_INTERVAL); // wall: pace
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
    name_server_groups();
    registers(Group::Sim, threads::SIM);
    registers(Group::Generation, threads::GENERATION);
    let server = start_server(TICK_HZ, None);
    let mut clients = vec![join(&server), join(&server)];
    clients.iter_mut().for_each(warm_up_control);
    // Sending inputs, so that the input stream, its buffers and the reader's frame on the server
    // among them, is opened and sized before the counting starts, as it is in steady play.
    pump_for(&mut clients, WARM_UP, |client| client.walk_once_a_tick(MoveInput::default()));
    let warmed_up = play_span(&server, &mut clients, 1);

    let stats_before = server.stats();
    let before = owned_threads_allocations();
    let network_before = group_allocations(Group::Network);
    let spans: Vec<_> =
        (2..=i32::try_from(SPANS).expect("a few spans") + 1).map(|x| play_span(&server, &mut clients, x)).collect();
    let (sim, generation) = {
        let after = owned_threads_allocations();
        (after.0 - before.0, after.1 - before.1)
    };
    let stats = server.stats();
    let ticks = stats.ticks - stats_before.ticks;
    let network_floors: Vec<_> = spans.iter().map(|span| span.network_floor).collect();
    println!(
        "steady play: {ticks} ticks with two clients walking; the sim made {sim} allocations, the generation \
         threads {generation}; the network runtime's live bytes held at {network_floors:?}, after {} in the \
         first span",
        warmed_up.network_floor
    );
    assert!(ticks > 0, "the server did not tick");
    let (breaks, placings) =
        (stats.breaks_applied - stats_before.breaks_applied, stats.placings_applied - stats_before.placings_applied);
    let ignored = stats.builds_ignored() - stats_before.builds_ignored();
    let denied: Vec<_> = stats
        .denials()
        .zip(stats_before.denials())
        .map(|((reason, after), (_, before))| (reason, after - before))
        .filter(|&(_, count)| count > 0)
        .collect();
    assert!(
        breaks > 0 && placings > 0 && ignored == 0,
        "the players did not both break and place in the counted spans, every build applied: {breaks} breaks and \
         {placings} placings applied, {ignored} builds ignored: {} stalled, {} unstored, denied {denied:?}",
        stats.builds_stalled - stats_before.builds_stalled,
        stats.builds_unstored - stats_before.builds_unstored
    );
    let walked: Vec<f32> =
        (0..clients.len()).map(|player| spans.iter().map(|span| span.walked[player]).sum()).collect();
    assert!(walked.iter().all(|&metres| metres > 1.0), "players told to walk for {SPANS} spans walked {walked:?} m");
    // The negative control: the network runtime does allocate, so the groups are being told apart.
    assert!(group_allocations(Group::Network) > network_before, "the network group was never counted");
    assert_eq!((sim, generation), (0, 0), "a thread that owns the world allocated");
    assert!(
        !network_floors.windows(2).all(|pair| pair[1] > pair[0]),
        "the network runtime's heap grew in every span of steady play: {network_floors:?}"
    );
}

/// A content seed, footprint, fill and release each leave the heap as they found it
/// (D-VJ4AJBXXRDPTBKNA): what they read, and the seed's placing and pruning of the cache, is freed
/// before they return, and what they place is in the client's content block, which the caller lends
/// and frees outside each call. The first calls of the process are measured, without the kinds and
/// then with them.
#[test]
fn a_content_seed_footprint_fill_and_release_each_leave_no_net_heap() {
    let mut client = ScriptedClient::start_holding_nothing(&Player::new(), None);
    let assets = mork_test_support::assets::unpacked(STAMP_FILE);
    for (kinds, assets) in [("without the kinds", None), ("with the kinds", Some(assets.as_path()))] {
        for (call, left) in client.content_calls_heap(assets) {
            assert_eq!(left, 0, "the content's {call}, {kinds}, left {left} bytes of heap");
        }
    }
}

/// The client's pumps, on the thread that calls them, while its chunks arrive and the workers light
/// and mesh them, and while an edit is meshed again: everything they touch was sized with the
/// session.
#[test]
fn the_clients_pumps_allocate_nothing_while_its_chunks_are_meshed() {
    name_server_groups();
    let server = start_server(TICK_HZ, None);
    let mut client = ScriptedClient::start(None);
    client.enter(server.local_addr());
    client.begin_world(&MESHED_SPEC);
    let held: Vec<ChunkPos> = (0..MESHED_EDGE)
        .flat_map(|x| (0..MESHED_EDGE).flat_map(move |y| (0..MESHED_EDGE).map(move |z| ChunkPos::new(x, y, z))))
        .collect();
    for &pos in &held {
        client.want(pos);
    }

    let mut allocations = 0;
    let mut pumped = 0;
    let mut pump = |client: &mut ScriptedClient| {
        let before = thread_allocations();
        client.view();
        allocations += thread_allocations() - before;
        pumped += 1;
        std::thread::sleep(PUMP_INTERVAL); // wall: pace
    };
    let mut guard = HangGuard::start();
    loop {
        let meshed = held.iter().filter(|&&pos| client.mesh_version(pos).is_some()).count();
        if meshed == held.len() {
            break;
        }
        guard.saw((meshed as u64, held.len() as u64));
        guard.check("the held volume to be meshed");
        pump(&mut client);
    }
    let centre = ChunkPos::new(1, 1, 1);
    let edit = server
        .edit(VoxelPos::new(21, 21, 21), support::lamp())
        .expect("the edit is allowed")
        .expect("the voxel changes");
    let guard = HangGuard::start();
    while client.mesh_version(centre).is_none_or(|version| version < edit.version) {
        guard.check("the edit to be meshed");
        pump(&mut client);
    }
    // A stone above the ground raises a height, which the client applies and lights its chunks
    // from anew: the column's change is applied, and found by a worker, and the chunks remeshed.
    let column = ColumnPos::new(1, 1);
    server.edit(VoxelPos::new(21, ABOVE_GROUND + 16, 21), support::rock()).expect("the edit is allowed");
    let raised = server.column_state(column);
    assert_ne!(raised, UNTOUCHED, "a stone above the ground moved a height");
    let guard = HangGuard::start();
    while client.column_state(column) != Some(raised) {
        guard.check("the raised height to be applied");
        pump(&mut client);
    }
    // The neighbours the edit's light may reach are meshed again after it.
    for _ in 0..REMESH_PUMPS {
        pump(&mut client);
    }
    // Taking the stone away lowers the height again, which is applied the same way.
    server.edit(VoxelPos::new(21, ABOVE_GROUND + 16, 21), AIR).expect("the edit is allowed");
    let lowered = server.column_state(column);
    let guard = HangGuard::start();
    while client.column_state(column) != Some(lowered) {
        guard.check("the lowered height to be applied");
        pump(&mut client);
    }
    for _ in 0..REMESH_PUMPS {
        pump(&mut client);
    }
    println!(
        "the client meshed {} chunks and an edit over {pumped} pumps, which made {allocations} allocations",
        held.len()
    );
    assert_eq!(allocations, 0, "the client's pumps allocated");
}

#[test]
fn a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads() {
    name_server_groups();
    let server = start_server(TICK_HZ, None);
    let mut stays = vec![join(&server)];
    let mut leaves = join(&server);
    pump_for(&mut stays, WARM_UP, |_| {});

    let before = owned_threads_allocations();
    leaves.disconnect();
    leaves.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    wait_for("the seat to be free", || server.stats(), |stats| stats.seats_taken == 1);
    let mut returns = join(&server);
    pump_for(&mut stays, WARM_UP, |_| {});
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
    name_server_groups();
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
    wait_for("the server to be blocked", || stalled.blocks_the_server(), |blocked| *blocked);
    runtime.block_on(stalled.breach_the_input_stream()).expect("breached");
    wait_for(
        "the seat to be free",
        || server.stats(),
        |stats| stats.sessions_ended_lost == 1 && stats.seats_taken == 0,
    );

    let before = owned_threads_allocations();
    let wanted = server.stats().chunks_served + wants().count() as u64;
    let next = runtime.block_on(join_and_want(address, &Player::new().key(), wants()));
    let _next = next.expect("joined");
    wait_for("the next client's answers", || server.stats().chunks_served, |&now| now == wanted);
    let after = owned_threads_allocations();
    assert_eq!(after, before, "the next client's answers were built in a buffer that had lost its room");
}

/// A set whose content a scenario's client holds none of, which it fetches from a server of it.
const FETCHED: &str = "test-skewed";
/// Joins the client gives the cache the server's entry in, after the join that fetched it, to see
/// how far its net runtime's heap moves between joins that do the same.
const CACHED_JOINS: usize = 5;
/// Rounds of clients asking a server for its content, each a connection that asks and leaves.
const FETCH_ROUNDS: usize = 3;
const FETCHES_A_ROUND: usize = 4;
const SETTLED_FOR: Duration = Duration::from_millis(100);
const SETTLE_WITHIN: Duration = Duration::from_secs(10);

/// The client's net runtime holds what a connection holds once it is welcomed, whatever the join's
/// content stage did: the fetch's payload, read into the join's scratch, and what its one load
/// parsed it into are freed before `Join` is sent (D-VJ4AJBXXRDPTBKNA, cache DESIGN part 4).
#[test]
fn a_join_with_a_fetch_leaves_no_net_heap_on_the_client() {
    name_server_groups();
    let server = start_server_of(FETCHED, |content| content);
    let payload = i64::try_from(server.served.payload().len()).expect("a bounded payload");
    // A player who trusts the server already, so that the measured client's first join is one
    // connection, the fetch's, and not the one its question of trust leaves and the one after.
    let player = Player::new();
    {
        let mut pinning = ScriptedClient::start_as(&player, None);
        pinning.reach_content_stage(server.local_addr());
        pinning.disconnect();
        pinning.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    }
    let mut client = ScriptedClient::start_as(&player, None);
    // What each join's connection adds to the runtime's heap, from where the last one's had drained
    // away to where the stage waits for the client's answer: the content is in the cache then, and
    // no session's traffic moves the heap yet.
    let stage_growth = |client: &mut ScriptedClient| {
        let before = settled(Group::ClientNetwork);
        client.reach_content_stage(server.local_addr());
        let at_stage = group_live_bytes(Group::ClientNetwork);
        client.disconnect();
        client.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
        at_stage - before
    };
    let fetched = stage_growth(&mut client);
    assert_eq!(
        server.server.stats().content_sent,
        2,
        "the measured client's first join fetched, on a cache of its own"
    );
    let cached: Vec<i64> = (0..CACHED_JOINS).map(|_| stage_growth(&mut client)).collect();
    assert_eq!(server.server.stats().content_sent, 2, "the later joins found it in the cache");
    let largest = *cached.iter().max().expect("cached joins");
    client.enter(server.local_addr());
    assert_eq!(client.view().state, MorkConnState::Connected, "a join from the stage measured is welcomed");
    println!(
        "a join's connection grew the client's net runtime by {fetched} bytes to its content stage after a fetch \
         of {payload}, by {cached:?} with the content in the cache"
    );
    // A scratch kept at the payload's room, or what the load parsed it into, would hold the fetched
    // join's heap a payload or more above a join from the cache. The joins from the cache differ by
    // up to about two thousand bytes among themselves, as the transport's buffers fall, so the
    // fetched join is held to the largest of them, give or take a quarter payload: a kept payload
    // is past that even from the smallest.
    assert!(
        fetched - largest < payload / 4,
        "the fetch left {} bytes on the client's net runtime past the largest join from the cache ({cached:?})",
        fetched - largest
    );
}

/// The live bytes of `group` once they hold still for `SETTLED_FOR`: a closed connection's state
/// drains from the runtime a while after the close.
fn settled(group: Group) -> i64 {
    let started = Instant::now();
    let mut last = group_live_bytes(group);
    loop {
        std::thread::sleep(SETTLED_FOR);
        let now = group_live_bytes(group);
        if now == last {
            return now;
        }
        assert!(started.elapsed() < SETTLE_WITHIN, "the {group:?} heap never held still");
        last = now;
    }
}

/// Serving content is sending the payload from the server's block: the sim and the generation
/// threads allocate nothing while clients fetch it, and the network runtime's heap, which holds
/// each connection's buffers while it lasts, does not grow round after round of fetches.
#[test]
fn serving_content_allocates_nothing_on_the_sim_and_generation_threads_and_grows_no_network_heap() {
    name_server_groups();
    let server = start_server_of(FETCHED, |content| content);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime");
    let payload = server.served.payload().len();
    let mut ended = 0;
    let address = server.local_addr();
    // A round's fetches at once, each its own connection that asks and leaves, so that the round
    // waits out one connection's draining and not each in turn.
    let mut round = || {
        runtime.block_on(async {
            let mut fetches = tokio::task::JoinSet::new();
            for _ in 0..FETCHES_A_ROUND {
                let player = Player::new().key();
                fetches.spawn(async move {
                    let stage = want_content(address, &player, 1).await.expect("the content stage");
                    assert_eq!(stage.payloads, [payload]);
                    stage.leave().await;
                });
            }
            while let Some(fetched) = fetches.join_next().await {
                fetched.expect("a fetch did not panic");
            }
        });
        ended += FETCHES_A_ROUND as u64;
        wait_for("the round's sessions to end", || server.server.stats(), |stats| stats.sessions_ended_lost == ended);
        settled(Group::Network)
    };
    // The first rounds size what the runtime keeps for connections that come and go: its heap steps up
    // once, in the second, by a buffer reaching the size it then keeps.
    round();
    round();
    let before = owned_threads_allocations();
    let network_before = group_allocations(Group::Network);
    let floors: Vec<i64> = (0..FETCH_ROUNDS).map(|_| round()).collect();
    let after = owned_threads_allocations();
    let stats = server.server.stats();
    println!(
        "{} fetches of {payload} bytes: the sim made {} allocations, the generation threads {}; the network \
         runtime's live bytes, settled after each round, {floors:?}",
        stats.content_sent,
        after.0 - before.0,
        after.1 - before.1
    );
    assert_eq!(stats.content_sent, ((FETCH_ROUNDS + 2) * FETCHES_A_ROUND) as u64);
    assert!(group_allocations(Group::Network) > network_before, "the network group was never counted");
    assert_eq!(after, before, "a thread that owns the world allocated while content was served");
    // A copy of the payload kept per fetch would raise the settled heap by a payload a fetch.
    let grown = floors.last().expect("rounds") - floors.first().expect("rounds");
    assert!(
        grown < i64::try_from(payload / 2).expect("a bounded payload"),
        "the network runtime's settled heap grew by {grown} bytes over {} fetches: {floors:?}",
        (FETCH_ROUNDS - 1) * FETCHES_A_ROUND
    );
}
