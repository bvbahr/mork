//! The server against the static-allocation decision (D-PSG42SGCEEZ762OS), judged per kind of
//! thread: the sim and the generation threads allocate nothing once the server has started, in
//! steady ticks and across a client leaving and another taking its seat. The network runtime lives
//! on tokio's and quinn's heap, whose frees no event orders, so its live bytes are printed as
//! figures (D-NQZOY45L24TQMRQ7). A single stalled connection also has a regression threshold for
//! its peak, not a hard heap quota. The allocations it still makes are not hidden: quinn's on every
//! datagram received and the copy of every datagram sent into a `Bytes` are what the control counts
//! (B-7YKVF46JR7RUJEPJ).

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Once;
use std::time::Duration;

use mork_capi::state::{MorkConnState, MorkResult};
use mork_core::actors::position::MorkPosition;
use mork_core::actors::stamp::STAMP_FILE;
use mork_core::build::Build;
use mork_core::content::ServerContent;
use mork_core::movement::MoveInput;
use mork_core::net::test_peers::{join_and_stall, join_and_want, want_content};
use mork_core::predict::REPLAY_RING;
use mork_core::session::MorkSessionSpec;
use mork_core::world::block::AIR;
use mork_core::world::perception::Verdict;
use mork_core::world::sky::UNTOUCHED;
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};
use mork_server::stats::{Carried, EditCause};
use mork_server::{ActorHandle, PerceptionState, SpawnMobError, threads};
use mork_test_support::wall::{HangGuard, report, rise};
use mork_test_support::{
    CountingAllocator, Group, GroupNames, Scratch, group_allocations, group_live_bytes, group_peak_bytes, name_groups,
    thread_allocations,
};
use support::Server;
use support::{Player, ScriptedClient, start_server, start_server_of, start_server_with, wait_for};

#[global_allocator]
static COUNTING: CountingAllocator = CountingAllocator;

const TICK_HZ: u32 = 30;
const SPEC: MorkSessionSpec = MorkSessionSpec {
    squares: 0,
    square_buildings: 0,
    square_doors: 0,
    resident_chunks: 64,
    spare_slots: 8,
    actors: 0,
    remote_actors: 0,
    columns: 46,
    mesh_pages: 256,
    predicted_builds: 0,
    predicted_slots: 0,
};
/// The walk asks for a column of chunks, two by two, at each of the first `SPANS + 2` places along
/// x, and in each span, for as long as it aims, for the chunk the player stands in and the ones above
/// and below it, wherever the walk took it: a column of its own and the ring of eight around it. It
/// also keeps the spawn chunk. Count both lighting rings in full, even if neither overlaps any
/// other want. The walk's rectangle gains one column on every side for its own lighting.
const _: () = assert!(
    (SPANS + 2) * 4 + 1 + 3 <= SPEC.resident_chunks && (SPANS + 4) * 4 + 9 + 9 <= SPEC.columns,
    "the walk's session holds what the walk asks for"
);
/// Server ticks long enough for the transport's buffers to reach the size steady play keeps them at.
const WARM_UP_TICKS: u64 = 120;
/// Control messages that take the control stream's queue of them through the blocks steady play
/// fills, which a walk's few wants would take spans to: tokio allocates a block of 32 slots
/// whenever the tail of the channel moves into a new one, and keeps up to three it is done with
/// for reuse.
const CONTROL_WARM_UP_MESSAGES: usize = 4 * 32;
/// Server ticks of each span of walking, after one span of play that is not counted: the first walk
/// into new columns grows the runtime's buffers to what walking keeps them at.
const SPAN_TICKS: u64 = 30;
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
const MESHED_SPEC: MorkSessionSpec = MorkSessionSpec {
    squares: 0,
    square_buildings: 0,
    square_doors: 0,
    resident_chunks: 27,
    spare_slots: 4,
    actors: 0,
    remote_actors: 0,
    columns: 25,
    mesh_pages: 256,
    predicted_builds: 32,
    predicted_slots: 16,
};
/// Pumps after the edited chunk is meshed again, ample for its neighbours to be too.
const REMESH_PUMPS: u32 = 100;
/// Inputs sent with no word of the player coming back: past the replay ring, which holds `REPLAY_RING`, twice over,
/// since a lost ring starts to fill again.
const OVERFILLING_INPUTS: usize = 2 * REPLAY_RING + 64;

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
fn hold_around_player(client: &mut ScriptedClient) -> Vec<ChunkPos> {
    let centre = client.player().position.chunk;
    hold_aim(client, centre)
}

fn hold_aim(client: &mut ScriptedClient, [x, y, z]: [i32; 3]) -> Vec<ChunkPos> {
    let held = client.view().world.chunks_resident;
    let asked: Vec<_> = [ChunkPos::new(x, y + 1, z), ChunkPos::new(x, y, z), ChunkPos::new(x, y - 1, z)]
        .into_iter()
        .filter(|&pos| client.held(pos).is_none())
        .collect();
    for &pos in &asked {
        client.want(pos);
    }
    let wanted = held + u32::try_from(asked.len()).expect("three chunks at most");
    client.pump_until("the chunks around the player", |view| view.world.chunks_resident == wanted);
    asked
}

/// Plays a tick as a client does: one input for each tick heard, walking ahead and turning, so that
/// the player crosses into chunks the sim has yet to hold. `step` counts the inputs the walk has
/// sent, and the turn follows it, not the tick's number: a host that overruns periods skips their
/// numbers (D-ACRGUUGY43XFEXGW), which would turn the same walk another way each run and take it
/// to columns the session was not sized for. Returns whether it sent an input.
fn keep_walking(client: &mut ScriptedClient, step: u64) -> bool {
    let yaw = u16::try_from(step * 400 % 65536).expect("wrapped to a turn");
    client.walk_once_a_tick(MoveInput {
        forward: 127,
        strafe: 0,
        yaw,
        pitch: 0,
        jump: false,
        descend: false,
        ..MoveInput::neutral()
    })
}

/// What a span of play showed: the least the network runtime held in it, and how far each player
/// walked across the ground, in metres.
struct Span {
    network_floor: i64,
    walked: Vec<f32>,
}

/// A span of steady play: both clients walk on to the column at `x`, which the generation threads
/// build and the sim sends, while the ticks go on. `steps` counts each player's walk across spans.
fn play_span(server: &Server, clients: &mut [ScriptedClient], steps: &mut [u64], x: i32) -> Span {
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
        let held = hold_around_player(client);
        let placing = LOOKING_DOWN.iter().find_map(|&look| client.aim(look)?.placing(support::rock()));
        if let Some(placing) = placing {
            build_applied(client, placing);
            build_applied(client, Build::Break { at: placing.at(), look: placing.look() });
        }
        // The chunks were for the aim alone. Kept, they and their columns would add up as far as the
        // walk wanders, which the session was not sized for.
        for pos in held {
            client.unwant(pos);
        }
    }
    let from: Vec<_> = clients.iter_mut().map(|client| client.player().position).collect();
    // A mob that hears, standing idle with no target and facing directly away (towards -x, behind them) from
    // the walkers when their steps begin, so sight cannot take it before hearing does: one kept from an earlier
    // span would have woken once and then hunted by sight or given up out of earshot, and whether a later span
    // heard anything would ride the host's speed. It stays until this span has heard a noise, whatever the speed.
    let [mx, _, mz] = from[0].voxel();
    let listener_kind = support::shared().actors().kind_number("mork.test:steerer").expect("steerer kind");
    let listener = server.spawn_mob(listener_kind, mx - 4, mz, -90.0).expect("listener spawns").handle;
    let heard_before = server.stats().noises_heard;
    let mut walk = |player: usize, client: &mut ScriptedClient| {
        steps[player] += u64::from(keep_walking(client, steps[player]));
        floor = floor.min(group_live_bytes(Group::Network));
    };
    pump_ticks(clients, SPAN_TICKS, &mut walk);
    // The span's ticks may pass before its steps do; the walk goes on until the listener has heard one.
    let guard = HangGuard::start();
    while server.stats().noises_heard == heard_before {
        guard.check("the listener to hear the walkers' steps");
        pump_ticks(clients, 1, &mut walk);
    }
    server.despawn_mob(listener).expect("listener despawns");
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

/// Pumps the clients until each has heard `ticks` more of the server's ticks, doing `each` to every
/// client, by its place among them, before each of its pumps.
fn pump_ticks(clients: &mut [ScriptedClient], ticks: u64, mut each: impl FnMut(usize, &mut ScriptedClient)) {
    let until: Vec<u64> = clients.iter_mut().map(|client| client.view().last_server_tick + ticks).collect();
    let mut guard = HangGuard::start();
    loop {
        let mut heard = 0;
        for (player, (client, &until)) in clients.iter_mut().zip(&until).enumerate() {
            each(player, client);
            let view = client.view();
            assert_eq!(view.state, MorkConnState::Connected);
            heard += u64::from(view.last_server_tick >= until);
        }
        if heard == until.len() as u64 {
            return;
        }
        guard.saw((heard, until.len() as u64));
        guard.check(format_args!("the clients to hear {ticks} ticks"));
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

/// Walks `walker` along `yaw` until `reached` holds on its position, pumping `other` too.
fn walk_until_pos(
    walker: &mut ScriptedClient,
    other: &mut ScriptedClient,
    yaw: u16,
    what: &str,
    reached: impl Fn(&MorkPosition) -> bool,
) -> u64 {
    let guard = HangGuard::start();
    loop {
        let _ = other.view();
        if reached(&walker.player().position) {
            return walker.player().tick;
        }
        walker.walk_once_a_tick(MoveInput { forward: 127, yaw, ..MoveInput::default() });
        guard.check(what);
        std::thread::sleep(PUMP_INTERVAL); // wall: pace
    }
}

/// Waits until `client` holds an actors frame at or after `min_tick` containing `id`.
fn fresh_actor_pos(
    client: &mut ScriptedClient,
    other: &mut ScriptedClient,
    id: u16,
    min_tick: u64,
    what: &str,
) -> (u64, MorkPosition) {
    let (tick, wire) = wait_for(
        what,
        || {
            let _ = other.view();
            client.told_actor(id).filter(|&(tick, _)| tick >= min_tick)
        },
        Option::is_some,
    )
    .expect("actor in fresh frame");
    (tick, wire.state.position)
}

/// Waits for a perception verdict of a look strictly after `barrier_tick`, and returns the look's tick.
fn wait_perception(
    server: &Server,
    mob: ActorHandle,
    target: ActorHandle,
    barrier_tick: u64,
    what: &str,
    accept: impl Fn(PerceptionState) -> bool,
) -> u64 {
    let looked = |state| match state {
        PerceptionState::Evaluated { look, .. } => Some(look),
        _ => None,
    };
    let reply = wait_for(
        what,
        || server.perception(mob, target),
        |reply| looked(reply.state).is_some_and(|look| look > barrier_tick) && accept(reply.state),
    );
    looked(reply.state).expect("an evaluated look was waited for")
}

/// Horizontal (XZ) distance in metres between two positions.
fn horiz_dist(a: &MorkPosition, b: &MorkPosition) -> f32 {
    let d = a.to(b);
    d[0].hypot(d[2])
}

/// Records the latest actors frame from `c0` into `frames` when it carries both `p0_id` and
/// `hunter_id`, pumping `c1` too.
fn record_pair_frame(
    c0: &mut ScriptedClient,
    c1: &mut ScriptedClient,
    p0_id: u16,
    hunter_id: u16,
    frames: &mut BTreeMap<u64, (MorkPosition, MorkPosition)>,
) {
    let _ = c1.view();
    let (_, actors) = c0.told_actors();
    let word = |id| actors.iter().find(|(_, actor)| actor.id == id).map(|(tick, actor)| (*tick, actor.state.position));
    // The pair is judged where both were told at the one tick.
    if let (Some((tick, p0_pos)), Some((hunter_tick, hunter_pos))) = (word(p0_id), word(hunter_id))
        && tick == hunter_tick
    {
        frames.insert(tick, (p0_pos, hunter_pos));
    }
}

/// New characters start at their seats, not where the walkers stopped. Put the first seat and
/// the hunter on the same raised pad above the terrain, within the first player's sim reach.
fn prepare_hunt_pad(server: &Server, clients: &mut [ScriptedClient]) -> [i32; 3] {
    for client in &mut *clients {
        client.disconnect();
        client.pump_until("the walker to leave", |view| view.state == MorkConnState::Closed);
    }
    wait_for("the walkers' seats to be free", || server.stats(), |stats| stats.seats_taken == 0);
    let players = support::server_content().players;
    let [px, floor_y, pz] = [players.spawn_x, ABOVE_GROUND, players.spawn_z];

    let pad_floor: Vec<VoxelPos> = ((px - 4)..=(px + 12))
        .flat_map(|x| ((pz - 4)..=(pz + 10)).map(move |z| VoxelPos::new(x, floor_y - 1, z)))
        .collect();
    let pad_air: Vec<VoxelPos> = ((px - 4)..=(px + 12))
        .flat_map(|x| {
            ((pz - 4)..=(pz + 10)).flat_map(move |z| (floor_y..=(floor_y + 5)).map(move |y| VoxelPos::new(x, y, z)))
        })
        .collect();
    let corner_wall: Vec<VoxelPos> = ((pz + 2)..=(pz + 10))
        .flat_map(|z| (floor_y..=(floor_y + 5)).map(move |y| VoxelPos::new(px + 2, y, z)))
        .collect();
    support::lay(server, &pad_floor, support::rock());
    support::lay(server, &pad_air, AIR);
    // A player walks on by its last input while the host holds the test up: here it is stopped before it falls.
    let end_wall: Vec<VoxelPos> = ((px - 4)..=(px + 1))
        .flat_map(|x| (floor_y..=(floor_y + 5)).map(move |y| VoxelPos::new(x, y, pz + 10)))
        .collect();
    support::lay(server, &corner_wall, support::rock());
    support::lay(server, &end_wall, support::rock());
    for client in clients {
        *client = ScriptedClient::start(None);
        client.enter(server.local_addr());
        client.stepping();
        // The told set lives in the session's block: a client that is asked what the server told holds one.
        client.begin_world(&SPEC);
        stand_still(server, client);
    }
    [px, floor_y, pz]
}

/// How the hunter lost sight of `c0`. Its ticks without sight are those it steps, from 1 at the look that fails.
struct LossSnapshot {
    t_lost: u64,
    last_seen: MorkPosition,
    /// From the hunter to `last_seen` at the loss, in metres.
    dist: f32,
    /// The tick without sight by which its way was clear.
    cleared: u64,
    /// `mobs_hunting` at a moment before the loss when the hunter held its target, and the ticks from then to the
    /// loss, at the most and at the least.
    hunting_before: u64,
    counted_before: [u64; 2],
}

/// The server's count of the ticks its mobs held a target, read at a tick from `after` to `by`.
struct HuntingCount {
    after: u64,
    hunting: u64,
    by: u64,
}

impl HuntingCount {
    fn read(server: &Server) -> Self {
        Self { after: last_tick(server), hunting: server.stats().mobs_hunting, by: last_tick(server) }
    }
}

/// The latest tick the server has completed.
fn last_tick(server: &Server) -> u64 {
    server.perception(ActorHandle::NONE, ActorHandle::NONE).tick
}

/// Why a hunt showed nothing: the host held the test up, and the server went on without it.
struct HeldUp(String);

/// The ticks from one look of a mob at a player to the next.
fn look_every() -> u64 {
    u64::from(support::server_content().world.look_every_ticks)
}

/// Walks `c0` north behind the corner screen wall while sampling perception and actors frames
/// every tick, capturing `c0`'s position on the tick of the last `Seen` look and the hunter's position
/// on or after the tick of the immediately following `Hidden` look, then seals the corridor north of
/// `last_seen`. `HeldUp` where the test missed the ticks it judges by, or hid `c0` too late.
fn hide_behind_corner(
    server: &Server,
    c0: &mut ScriptedClient,
    c1: &mut ScriptedClient,
    [hunter, p0_handle]: [ActorHandle; 2],
    [px, floor_y, pz]: [i32; 3],
    hunter_reach: f32,
    count: &HuntingCount,
) -> Result<LossSnapshot, HeldUp> {
    const YAW_NORTH: u16 = 0;
    /// How far north of its first place `c0` walks before the pad is sealed behind it, in metres.
    const SEAL_LINE_M: f32 = 3.5;
    let p0_origin = c0.player().position;
    let mut frames: BTreeMap<u64, (MorkPosition, MorkPosition)> = BTreeMap::new();
    let mut last_seen_tick: Option<u64> = None;
    let guard = HangGuard::start();
    let t_lost = loop {
        c0.walk_once_a_tick(MoveInput { forward: 64, yaw: YAW_NORTH, ..MoveInput::default() });
        record_pair_frame(c0, c1, p0_handle.id, hunter.id, &mut frames);
        let reply = server.perception(hunter, p0_handle);
        while frames.keys().next_back().is_none_or(|&t| t < reply.tick) {
            record_pair_frame(c0, c1, p0_handle.id, hunter.id, &mut frames);
            guard.check("allocation hunt: frame for perception tick");
            std::thread::sleep(PUMP_INTERVAL); // wall: pace
        }
        match reply.state {
            PerceptionState::Evaluated { look, verdict: Verdict::Seen, lit_voxels, .. } if lit_voxels > 0 => {
                last_seen_tick = Some(look);
            }
            PerceptionState::Evaluated { look, verdict: Verdict::Hidden, .. } => break look,
            PerceptionState::NoSuchMob | PerceptionState::NoSuchTarget => {
                panic!("allocation hunt: unexpected perception state {:?}", reply.state);
            }
            _ => {}
        }
        // At the player's heels it goes round the corner with it and never loses it.
        if let Some((_, (p0_pos, hunter_pos))) = frames.last_key_value()
            && horiz_dist(p0_pos, hunter_pos) <= hunter_reach
        {
            return Err(HeldUp("the hunter had reached c0 before the corner hid it".to_owned()));
        }
        // Capture the running tick's frame before the next perception call blocks. Its number
        // can jump by more than one if the sim overran a period.
        while frames.keys().next_back().is_none_or(|&t| t <= reply.tick) {
            record_pair_frame(c0, c1, p0_handle.id, hunter.id, &mut frames);
            guard.check("allocation hunt: frame for next perception tick");
            std::thread::sleep(PUMP_INTERVAL); // wall: pace
        }
        guard.check("allocation hunt: c0 hides behind corner");
    };
    let Some(t_last_seen) = last_seen_tick else {
        return Err(HeldUp("c0 was hidden before the test heard of a Seen look".to_owned()));
    };
    if server.ticks_issued(t_last_seen, t_lost) != Some(look_every()) {
        return Err(HeldUp(format!("missed a look between the Seen look {t_last_seen} and the Hidden look {t_lost}")));
    }
    let issued = |after, tick| {
        server.ticks_issued(after, tick).ok_or_else(|| HeldUp(format!("the server no longer knows tick {after}")))
    };
    let counted_before = [issued(count.after, t_lost)?, issued(count.by, t_lost)?];
    if counted_before[0] - counted_before[1] >= look_every() {
        return Err(HeldUp("the count of the hunter's ticks was held up".to_owned()));
    }
    let Some(&(last_seen, _)) = frames.get(&t_last_seen) else {
        return Err(HeldUp(format!("missed the actors frame of the last Seen look {t_last_seen}")));
    };
    if p0_origin.to(&last_seen)[2] >= SEAL_LINE_M {
        return Err(HeldUp("c0 was lost only past the line the pad is sealed at".to_owned()));
    }
    let (_, &(_, h_lost)) = frames.range(t_lost..).next().expect("allocation hunt: frame at or after loss tick");
    let dist = horiz_dist(&h_lost, &last_seen);
    if dist <= hunter_reach {
        return Err(HeldUp(format!("the hunter was {dist:.2} m off as c0 hid, within reach")));
    }

    // Finish moving c0 north behind the corner, seal the pad at z = pz + 6 (+3 m, well north of
    // last_seen) so c0 stays Hidden, then clear the southern half of the corner screen wall so the
    // hunter's straight-line steer to `last_seen` cannot snag on the corner's east face.
    walk_until_pos(c0, c1, YAW_NORTH, "allocation hunt: c0 clears seal line", |pos| {
        p0_origin.to(pos)[2] >= SEAL_LINE_M
    });
    c0.walk_once_a_tick(MoveInput::default());
    let seal_wall: Vec<VoxelPos> = ((px - 3)..=(px + 11))
        .flat_map(|x| (floor_y..=(floor_y + 4)).map(move |y| VoxelPos::new(x, y, pz + 6)))
        .collect();
    let clear_corner: Vec<VoxelPos> = ((pz + 2)..=(pz + 5))
        .flat_map(|z| (floor_y..=(floor_y + 5)).map(move |y| VoxelPos::new(px + 2, y, z)))
        .collect();
    support::lay(server, &seal_wall, support::rock());
    support::lay(server, &clear_corner, AIR);
    let cleared = issued(t_lost, last_tick(server))? + 1;
    stand_still(server, c0);
    Ok(LossSnapshot { t_lost, last_seen, dist, cleared, hunting_before: count.hunting, counted_before })
}

/// What the test was told of the hunter at one tick after the loss.
struct Told {
    tick: u64,
    position: MorkPosition,
    /// From `last_seen`, in metres.
    off: f32,
}

/// Follows the hunter from the loss until the server has completed 45 ticks beyond a word that its chase is over.
/// Gives all it was told of the hunter on the way, and the tick of that word. `None` once `renewed` says of a hunter
/// that still chases that it must have seen `c0` again.
fn follow_chase(
    server: &Server,
    c0: &mut ScriptedClient,
    c1: &mut ScriptedClient,
    hunter_id: u16,
    loss: &LossSnapshot,
    renewed: impl Fn() -> bool,
) -> Option<(Vec<Told>, u64)> {
    let (mut told, mut over): (Vec<Told>, Option<(u64, u64)>) = (Vec::new(), None);
    let mut until = None;
    let guard = HangGuard::start();
    loop {
        let _ = c1.view();
        if let Some((tick, hunter)) = c0.told_actor(hunter_id)
            && tick > told.last().map_or(loss.t_lost, |last| last.tick)
        {
            let position = hunter.state.position;
            told.push(Told { tick, position, off: horiz_dist(&position, &loss.last_seen) });
            if !hunter.chasing {
                over = over.or_else(|| Some((tick, server.stats().ticks)));
            } else if renewed() {
                return None;
            }
        }
        if let Some((over, completed)) = over {
            // Completed ticks: a server that skips periods numbers its next tick far on.
            if until.is_none() && server.stats().ticks >= completed + 45 {
                until = Some(last_tick(server));
            }
            if until.is_some_and(|until| told.last().is_some_and(|last| last.tick >= until)) {
                return Some((told, over));
            }
        }
        guard.check("allocation hunt: the hunter's chase is over");
        std::thread::sleep(PUMP_INTERVAL); // wall: pace
    }
}

/// Proves the hunter walks to within its `arrive_m` of `loss.last_seen` before it gives up, then stands still there
/// through the give-up and beyond without following hidden `c0`. No other mob may hunt.
///
/// The hunter goes on while the test seals `c0` off and clears the way, and neither may come late: it would see `c0`
/// again round the corner and rightly follow, or stand at the corner until it gives up. So nothing here is judged by
/// when the test came to look. The server counts the ticks the hunter holds its target, which gives the tick its chase
/// ended on at any time after. Before the give-up, it forgot `c0` too soon. A new sight comes a look after the loss at
/// the earliest and puts the end off by as much: a hunt that ended so late is `HeldUp`. Any other is judged by each
/// place the hunter was told at, few or many.
fn assert_last_seen_arrival_and_stand(
    server: &Server,
    c0: &mut ScriptedClient,
    c1: &mut ScriptedClient,
    hunter_id: u16,
    loss: &LossSnapshot,
    support::Hunt { arrive_m, give_up_ticks, walk_speed, .. }: support::Hunt,
) -> Result<(), HeldUp> {
    /// The ticks a hunter may take to stand still, and those its walk may take beyond its length at full speed.
    const SETTLE_TICKS: u64 = 4;
    // The tick that gives the target up comes after the last that holds it, and is counted from 1 at the loss.
    let end_of_chase = || {
        let held = server.stats().mobs_hunting - loss.hunting_before;
        loss.counted_before.map(|before| held + 2 - before)
    };
    let renewed = || end_of_chase()[0] >= give_up_ticks + look_every();
    let Some((told, over)) = follow_chase(server, c0, c1, hunter_id, loss, renewed) else {
        return Err(HeldUp(format!("still chasing past the give-up at {give_up_ticks}: it saw c0 again")));
    };
    let [earliest, latest] = end_of_chase();
    assert!(
        latest >= give_up_ticks,
        "allocation hunt: hunter forgot c0 after {earliest} to {latest} ticks, not {give_up_ticks}"
    );
    if latest >= give_up_ticks + look_every() {
        return Err(HeldUp(format!("its chase ended after {earliest} to {latest} ticks: it saw c0 again")));
    }

    // The server answers this at a tick of its own, so it is asked only of the ticks that decide something. Of a tick
    // it no longer knows it tells nothing, and then only what was told after the chase is judged.
    let at_least = |after, tick, ticks| server.ticks_issued(after, tick).is_some_and(|issued| issued >= ticks);
    let deadline = give_up_ticks - SETTLE_TICKS;
    let due = |told: &&Told| {
        told.tick >= over || (told.tick - loss.t_lost + 1 >= deadline && at_least(loss.t_lost, told.tick, deadline - 1))
    };
    if let Some(late) = told.iter().filter(|told| told.off > arrive_m).find(due) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
        // A few metres' ticks.
        let walk_ticks = (loss.dist / walk_speed * TICK_HZ as f32).ceil() as u64 + SETTLE_TICKS;
        assert!(
            loss.cleared + walk_ticks >= deadline,
            "allocation hunt: hunter is {:.2} m from last_seen at tick {}, {deadline} ticks or more after the loss at \
             {}, its way clear after {} and {walk_ticks} long",
            late.off,
            late.tick,
            loss.t_lost,
            loss.cleared
        );
        return Err(HeldUp(format!("the way was clear only after {} ticks of {give_up_ticks}", loss.cleared)));
    }

    let arrived = told.iter().find(|told| told.off <= arrive_m).expect("the hunter is in place when due").tick;
    let settled = told
        .iter()
        .filter(|told| told.tick >= arrived + SETTLE_TICKS)
        .find(|told| at_least(arrived, told.tick, SETTLE_TICKS))
        .or(told.last())
        .expect("the hunter was told of after its chase");
    for told in told.iter().filter(|told| told.tick >= settled.tick) {
        let drift = horiz_dist(&settled.position, &told.position);
        assert!(
            told.off <= arrive_m && drift < 0.05,
            "allocation hunt: hunter stands {:.2} m from last_seen ({arrive_m} m at most) at tick {}, {drift:.3} m \
             from where it settled at {}",
            told.off,
            told.tick,
            settled.tick
        );
    }
    assert!(
        horiz_dist(&settled.position, &c0.player().position) >= 1.5,
        "allocation hunt: hunter reached hidden c0 instead of stopping at last_seen"
    );
    Ok(())
}

/// Raises a crowd beside the players, whose others the tick of actors cannot hold in one datagram, and has the
/// clients hear a span of ticks told in parts, inside the counted allocation window: the sender's plan and its parts
/// allocate nothing over many parts either.
fn exercise_a_crowd_told_in_parts(server: &Server, clients: &mut [ScriptedClient]) {
    const CROWD: usize = 40;
    const PLACES: i32 = 64;
    let held_ticks = u64::from(
        support::server_content().world.told.expiry_ticks(TICK_HZ).expect("the content's trace holds at this rate"),
    );
    let [mx, _, mz] = clients[0].player().position.voxel();
    let (kind, mut retries, mut crowd) = (support::navigating_kind(), 0, Vec::new());
    let raised_at = server.stats().nav.tick;
    for place in 0..PLACES {
        // A voxel apart, half a metre: within the push of their kind, so that the pack has neighbours to read. They
        // face west, to the players, as a kind that sees ahead only needs to pursue them.
        let (x, z) = (mx + 3 + place % 8, mz - 4 + place / 8);
        let spawned = support::world::spawn_through_the_hold(
            held_ticks,
            &mut retries,
            || server.spawn_mob(kind, x, z, -90.0),
            || pump_ticks(clients, 1, |_, client| _ = client.walk_once_a_tick(MoveInput::default())),
        );
        match spawned {
            Ok(spawned) => crowd.push(spawned.handle),
            Err(SpawnMobError::NoPlace(_)) => {}
            Err(refused) => panic!("a crowd of {CROWD} was refused at {} of them: {refused:?}", crowd.len()),
        }
        if crowd.len() == CROWD {
            break;
        }
    }
    assert!(crowd.len() >= CROWD * 3 / 4, "only {} of {CROWD} mobs found ground beside the players", crowd.len());
    // The crowd's own routes are held before the window: the hunters before it are gone, so a route held now
    // and no older than the crowd, by the navigation's own tick numbers, is a crowd mob's. The snapshot that
    // says so is the window's start.
    let before = wait_for(
        "the crowd to hold a route of its own",
        || {
            pump_ticks(clients, 1, |_, client| _ = client.walk_once_a_tick(MoveInput::default()));
            server.stats()
        },
        |stats| {
            let nav = stats.nav;
            nav.slots_in_use > 0 && nav.oldest_route_ticks > 0 && nav.oldest_route_ticks <= nav.tick - raised_at
        },
    );
    pump_ticks(clients, SPAN_TICKS, |_, client| _ = client.walk_once_a_tick(MoveInput::default()));
    let after = server.stats();
    let (client_ticks, parts) =
        (after.actors_client_ticks - before.actors_client_ticks, after.actors_parts - before.actors_parts);
    assert!(
        client_ticks > 0 && parts > client_ticks,
        "{client_ticks} client ticks of actors took {parts} parts, none of them several: {} mobs, {} within interest and {} told",
        crowd.len(),
        after.actors_in_interest - before.actors_in_interest,
        after.actors_told - before.actors_told
    );
    // The crowd is of the navigating kind: a route to a complete field was held before the window and is held
    // across it, none of which allocates. A route held throughout is as much older as the navigation's tick
    // numbers have advanced between the two snapshots, missed periods counted as the ages count them; a route
    // that was replaced is younger than the window, and the oldest then has aged less. (The builds and adoptions
    // in the window are the hunt's, above.)
    let elapsed = after.nav.tick - before.nav.tick;
    assert!(
        elapsed > 0
            && after.nav.slots_in_use > 0
            && after.nav.oldest_route_ticks >= before.nav.oldest_route_ticks + elapsed,
        "the crowd's oldest route was not held across the window of {elapsed} ticks: {:?} then {:?}",
        before.nav,
        after.nav
    );
    // The crowd is a pack: its pursuers join the separation grid every tick of the counted window, and read at
    // most the content's candidates each, and some, as they stand half a metre from one another. (How many they
    // read is `sim::pack`'s course; here only that the reads happen, under the allocator, and stay bounded.)
    let candidates = support::shared()
        .actors()
        .kinds
        .values()
        .filter_map(|kind| kind.spacing.as_ref())
        .map(|spacing| u64::from(spacing.separation_candidates))
        .max()
        .expect("a spaced kind");
    let read = after.spacing.candidates - before.spacing.candidates;
    let bound = crowd.len() as u64 * candidates * elapsed;
    assert!(
        (1..=bound).contains(&read),
        "the crowd read {read} candidates over {elapsed} ticks, at least one and at most {bound}"
    );
    assert!(after.mobs_hunting > before.mobs_hunting, "the crowd was not pursuing across the window");
    for mob in crowd {
        server.despawn_mob(mob).expect("a crowd mob despawns");
    }
}

/// Spawns a navigator beside the pad's hunter-to-be, round the same wall, and has the sim replan it across an edit,
/// inside the counted window: its first route is adopted (a cold start, which only the hang guard bounds), the
/// operator's desk changes a voxel of the pad's own stone to another solid block, and the navigator's field is
/// rebuilt and adopted again, the columns it asks for built again. Solid for solid, so the rebuild settles the cells
/// the first build did and asks for no column that build had not. The navigator is turned to face the player (towards -x), as it
/// sees ahead only. The counters are read before it exists, so that no build it starts is missed; they are returned
/// with it. Its tick bound is the Arena course's (`server/src/sim/replan.rs`): the live counters' tick numbers
/// count skipped periods and are sampled apart from the sim's, so no ceiling is asserted on them here.
fn establish_a_navigator_and_replan_it(
    server: &Server,
    clients: &mut [ScriptedClient],
    [px, floor_y, pz]: [i32; 3],
) -> (ActorHandle, mork_server::stats::NavStats) {
    let nav_before = server.stats().nav;
    let navigator =
        server.spawn_mob(support::navigating_kind(), px + 9, pz + 1, -90.0).expect("navigator spawns").handle;
    let mut hold_still = || pump_ticks(clients, 1, |_, client| _ = client.walk_once_a_tick(MoveInput::default()));
    wait_for(
        "the navigator's first route",
        || {
            hold_still();
            server.stats().nav
        },
        |nav| nav.routes_adopted > nav_before.routes_adopted,
    );

    // A voxel of the pad's floor at least two voxels from every chunk face, to another solid block of the content.
    let voxel = VoxelPos::new(px + 4, floor_y - 1, pz + 4);
    assert!(
        [voxel.x, voxel.y, voxel.z].iter().all(|axis| (2..=13).contains(&(axis & 15))),
        "the voxel is two or more from a chunk face"
    );
    let worldgen = support::shared().worldgen();
    let other = [worldgen.subsoil, worldgen.slab, worldgen.surface, worldgen.walls[0]]
        .into_iter()
        .find(|&block| block != support::rock() && support::shared().table().solid(block))
        .expect("the content has a solid block other than the rock the pad is laid with");
    let before_edit = server.stats().nav;
    let changed = server.edit(voxel, other).expect("the edit is allowed");
    assert!(changed.is_some(), "the desk changed the voxel");
    wait_for(
        "the navigator's field to be rebuilt and adopted",
        || {
            hold_still();
            server.stats().nav
        },
        |nav| {
            nav.columns_built > before_edit.columns_built
                && nav.builds_completed > before_edit.builds_completed
                && nav.routes_adopted > before_edit.routes_adopted
        },
    );
    (navigator, nav_before)
}

/// Exercises the full hunting-mob lifecycle inside the counted allocation window: establishes a
/// `Seen` verdict on `clients[0]`, observes the hunter closing in, deliberately breaks line of
/// sight around a corner wall (`Hidden`), records the tick-qualified last-seen and loss positions,
/// and verifies the hunter walks from its loss position to within its kind's `arrive_m` of that
/// last-seen point and stands still there through give-up. A hunt the host held up is begun anew, a few times at most.
fn exercise_hunt_lifecycle(server: &Server, clients: &mut [ScriptedClient]) {
    const HUNTS: usize = 4;
    let mut held_up = Vec::new();
    while held_up.len() < HUNTS {
        let Err(HeldUp(why)) = hunt_once(server, clients) else { return };
        println!("allocation hunt {} was held up: {why}", held_up.len() + 1);
        held_up.push(why);
    }
    panic!("allocation hunt: each of {HUNTS} hunts was held up: {held_up:?}");
}

/// One hunt of `exercise_hunt_lifecycle`, on a pad laid anew.
fn hunt_once(server: &Server, clients: &mut [ScriptedClient]) -> Result<(), HeldUp> {
    let pad = prepare_hunt_pad(server, clients);
    let [px, floor_y, pz] = pad;
    let stood = |stats: mork_server::stats::ServerStats| (stats.mobs_waiting, stats.mobs_unwanted);
    let before = stood(server.stats());
    let (navigator, nav_before) = establish_a_navigator_and_replan_it(server, clients, pad);
    let [c0, c1] = clients else { panic!("expected two clients") };
    let p0_origin = c0.player().position;
    assert_eq!(p0_origin.voxel(), [px, floor_y, pz]);
    let edit_barrier = server.perception(ActorHandle::NONE, ActorHandle::NONE).tick;

    let p0_id = u16::try_from(c0.view().player_actor).expect("player id");
    let p0_inc = wait_for("p0 in actors frame", || c0.told_actor(p0_id), Option::is_some).expect("p0").1.incarnation;
    let p0_handle = server.occupant(p0_id, p0_inc).expect("p0's actor is in the world");

    let hunt = support::test_hunter(TICK_HZ);

    // The hunter starts only once the navigator has had its route built, adopted and replanned across an edit,
    // as the hunter would close in on the player in the ticks that takes.
    let spawned = server.spawn_mob(hunt.kind, px + 9, pz, 0.0).expect("hunter spawns");
    let hunter = spawned.handle;

    // 1. Establish a Seen target.
    let t_seen = wait_perception(
        server,
        hunter,
        p0_handle,
        edit_barrier,
        "allocation hunt: hunter sees c0",
        |s| matches!(s, PerceptionState::Evaluated { verdict: Verdict::Seen, lit_voxels, .. } if lit_voxels > 0),
    );
    let (t_h0, h_seen) = fresh_actor_pos(c0, c1, hunter.id, t_seen, "allocation hunt: hunter at seen");
    assert_eq!(h_seen.voxel()[1], floor_y, "the hunter must stand on the pad");

    // The ticks the hunter holds its target are counted from here, and the navigator hunts too. Not from the loss: a
    // test held up there could read the count when the chase is over, and it would not tell when that was. Nor just
    // before c0 hides, where the ticks this takes would bring the hunter nearer.
    server.despawn_mob(navigator).expect("navigator despawns");
    let count = HuntingCount::read(server);

    // 2. Observe the hunter closing in on c0, stopping well beyond reach so the loss leaves an
    // open walk longer than reach to the last-seen point. The way is told from where it was spawned: a test held up
    // here may first see it when it has no such way left to go.
    let _ = wait_for(
        "allocation hunt: hunter closes in on c0",
        || {
            let _ = c1.view();
            c0.told_actor(hunter.id).filter(|&(t, _)| t > t_h0).map(|(t, w)| (t, w.state.position))
        },
        |opt| opt.is_some_and(|(_, pos)| spawned.position.to(&pos)[0] <= -1.5),
    )
    .expect("hunter closed in");

    // 3. Deliberately lose the target around the corner wall, farther from it than its reach.
    // 4. Prove movement after loss, arrival within the kind's `arrive_m` before give-up, and standing.
    let lost = hide_behind_corner(server, c0, c1, [hunter, p0_handle], pad, hunt.reach, &count);
    let shown = lost.and_then(|loss| assert_last_seen_arrival_and_stand(server, c0, c1, hunter.id, &loss, hunt));

    let nav = server.stats().nav;
    assert!(
        nav.builds_started > nav_before.builds_started
            && nav.builds_completed > nav_before.builds_completed
            && nav.routes_adopted > nav_before.routes_adopted,
        "the navigator's routes were built and adopted inside the window: {nav_before:?} then {nav:?}"
    );
    server.despawn_mob(hunter).expect("hunter despawns");
    assert_eq!(stood(server.stats()), before, "the hunter's pad stayed wanted and resident throughout");
    shown
}

/// What the sim and the generation threads have allocated so far.
fn owned_threads_allocations() -> (u64, u64) {
    (group_allocations(Group::Sim), group_allocations(Group::Generation))
}

#[test]
fn steady_ticks_allocate_nothing_on_the_sim_and_generation_threads() {
    name_server_groups();
    registers(Group::Sim, threads::SIM);
    registers(Group::Generation, threads::GENERATION);
    // The desk that lays, as the hunt's pad and walls are laid in the counted spans: a desk of twice
    // the capacity, under which the zero-allocation rule holds all the same.
    let server = start_server_that_bashes(|mut content| {
        // The second seat stays beyond the hunter's sight even at its easternmost point.
        content.players.spawn_spacing_voxels = 40;
        // Room for the crowd the counted spans tell in parts: 29 others fill part 0 and the rest wait for the next.
        content.capacity.actors += 64;
        content.world.told.others_every_tick = 29;
        content.world.told.bytes_per_tick = 2000;
        content.capacity.outbox = content.capacity.outbox.max(16);
        support::laying_desk(content)
    });
    let mut clients = vec![join(&server), join(&server)];
    clients.iter_mut().for_each(warm_up_control);
    // Spawn a hunting mob beside the first player so the counted spans also cover mob perception
    // and stepping under the zero-allocation rule (D-PSG42SGCEEZ762OS).
    let [mx, _, mz] = clients[0].player().position.voxel();
    let hunter = server.spawn_mob(support::test_hunter(TICK_HZ).kind, mx + 4, mz, 0.0).expect("hunter spawns").handle;
    // Sending inputs, so that the input stream, its buffers and the reader's frame on the server
    // among them, is opened and sized before the counting starts, as it is in steady play.
    pump_ticks(&mut clients, WARM_UP_TICKS, |_, client| {
        client.walk_once_a_tick(MoveInput::default());
    });
    let mut steps = vec![0_u64; clients.len()];
    let warmed_up = play_span(&server, &mut clients, &mut steps, 1);

    let stats_before = server.stats();
    let before = owned_threads_allocations();
    let network_before = group_allocations(Group::Network);
    let spans: Vec<_> = (2..=i32::try_from(SPANS).expect("a few spans") + 1)
        .map(|x| play_span(&server, &mut clients, &mut steps, x))
        .collect();
    server.despawn_mob(hunter).expect("warm-up hunter despawns");
    // The capacity sum assumes the aim ring overlaps neither the walk nor spawn; only a disjoint ring proves it.
    let aim = hold_aim(&mut clients[0], [-4, 0, -6]);
    assert_eq!(aim.len(), 3);
    for pos in aim {
        clients[0].unwant(pos);
    }
    a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads(&server, &mut clients);
    exercise_hunt_lifecycle(&server, &mut clients);
    exercise_a_crowd_told_in_parts(&server, &mut clients);
    exercise_a_siege(&server, &mut clients);
    let (sim, generation) = {
        let after = owned_threads_allocations();
        (after.0 - before.0, after.1 - before.1)
    };
    let stats = server.stats();
    let hunt = stats.hunt.since(stats_before.hunt);
    let ticks = stats.ticks - stats_before.ticks;
    let network_floors: Vec<_> = spans.iter().map(|span| span.network_floor).collect();
    println!(
        "steady play: {ticks} ticks with two clients walking and a hunting mob ({} hunt ticks, {} lights); the sim \
         made {sim} allocations, the generation threads {generation}; the network runtime's live bytes held at \
         {network_floors:?}, after {} in the first span",
        hunt.hunt_ticks, hunt.perception_lights, warmed_up.network_floor
    );
    assert!(ticks > 0, "the server did not tick");
    assert!(hunt.hunt_ticks > 0 && hunt.perception_lights > 0, "the hunting mob ran perception in the counted spans");
    assert!(
        stats.noises_made > stats_before.noises_made && stats.noises_heard > stats_before.noises_heard,
        "the walking players made noises a mob heard in the counted spans"
    );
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
    // How far the network runtime's floor rose over the counted spans is a figure: no event orders
    // quinn's frees, so a floor read at a moment follows the host's timing (D-NQZOY45L24TQMRQ7).
    let risen = network_floors.last().expect("spans") - network_floors.first().expect("spans");
    report("allocation.steady.network_floor_rise", rise(risen), "bytes");
}

/// Hunters close to a player and past those told every tick have their words repeated between their turns, from a
/// list sized with the sender: ticks that repeat them allocate nothing. One other is told every tick here, so that
/// of three hunters two are past it, which the crowd the other counted spans raise does not give: few of it hunt.
#[test]
fn steady_ticks_that_repeat_the_words_of_close_hunters_allocate_nothing_on_the_sim_and_generation_threads() {
    name_server_groups();
    registers(Group::Sim, threads::SIM);
    registers(Group::Generation, threads::GENERATION);
    let server = start_server_with(TICK_HZ, None, |mut content| {
        content.world.told.others_every_tick = 1;
        content
    });
    let mut clients = vec![join(&server)];
    clients.iter_mut().for_each(warm_up_control);
    let [mx, _, mz] = clients[0].player().position.voxel();
    // Facing west, to the player, as a kind that sees ahead only needs to.
    let hunters: Vec<_> = [-2, 0, 2]
        .into_iter()
        .map(|aside| {
            server.spawn_mob(support::navigating_kind(), mx + 4, mz + aside, -90.0).expect("a hunter spawns").handle
        })
        .collect();
    let mut stand =
        |ticks| pump_ticks(&mut clients, ticks, |_, client| _ = client.walk_once_a_tick(MoveInput::default()));
    let spawned = server.stats().actors_repeated;
    wait_for(
        "a close hunter's word to be repeated",
        || {
            stand(1);
            server.stats().actors_repeated
        },
        |&repeated| repeated > spawned,
    );
    stand(WARM_UP_TICKS);
    let (stats_before, before) = (server.stats(), owned_threads_allocations());
    stand(SPAN_TICKS);
    let (after, stats) = (owned_threads_allocations(), server.stats());
    assert!(stats.actors_repeated > stats_before.actors_repeated, "no word was repeated in the window");
    assert_eq!((after.0 - before.0, after.1 - before.1), (0, 0), "a thread that owns the world allocated");
    for hunter in hunters {
        server.despawn_mob(hunter).expect("a hunter despawns");
    }
}

/// The kind of the test set that the steady scenario makes bash: one none of its other spans spawns.
const BASHER: &str = "mork.test:spaced_steerer";

/// A server of the test set as compiled, but that its `BASHER` bashes, so that the steady scenario holds what
/// bashing allocates and can lay siege.
fn start_server_that_bashes(change: impl FnOnce(ServerContent) -> ServerContent) -> Server {
    let folder = Scratch::new("bashing-set");
    let compiled = mork_test_support::content::compiled("test");
    for entry in std::fs::read_dir(&compiled).expect("the test set is compiled") {
        let entry = entry.expect("an entry");
        if entry.file_type().expect("a type").is_file() {
            std::fs::copy(entry.path(), folder.path().join(entry.file_name())).expect("copied");
        }
    }
    let actors = folder.path().join("actors.json");
    let mut json: serde_json::Value = serde_json::from_slice(&std::fs::read(&actors).expect("read")).expect("JSON");
    json["kinds"][BASHER]["bash"] = serde_json::json!({ "strength": 5, "interval_s": 0.2, "windup_s": 0.1 });
    std::fs::write(&actors, json.to_string()).expect("written");
    support::start_server_in(folder.path(), |content| change(ServerContent { tick_hz: TICK_HZ, ..content })).server
}

/// Hunters hit a wall of glass across their way to a player and break it, inside the counted allocation window:
/// the hits, the damage table and the breaks allocate nothing.
fn exercise_a_siege(server: &Server, clients: &mut [ScriptedClient]) {
    let [mx, my, mz] = clients[0].player().position.voxel();
    let kind = support::shared().actors().kind_number(BASHER).expect("a test kind");
    let glass = support::shared().blocks().id("mork.test:glass").expect("the test set has glass");
    // The hunt's corner wall comes down, and a wall of glass goes up: two voxels thick and higher than a head.
    // Laid many to a tick (`support::lay`): no mob is left while they go up, so a tick that only waited for the next
    // voxel held nothing the siege claims.
    let wall = |x: i32| (mz - 4..=mz + 8).flat_map(move |z| (my..=my + 5).map(move |y| VoxelPos::new(x, y, z)));
    support::lay(server, &wall(mx + 2).collect::<Vec<_>>(), AIR);
    support::lay(server, &wall(mx + 4).chain(wall(mx + 5)).collect::<Vec<_>>(), glass);
    // The player holds the chunks of the glass, so that it is told of the cracks in it.
    let glazed: BTreeSet<[i32; 3]> = [mx + 4, mx + 5]
        .into_iter()
        .flat_map(|x| [my, my + 5].into_iter().flat_map(move |y| (mz - 4..=mz + 8).map(move |z| (x, y, z))))
        .map(|(x, y, z)| VoxelPos::new(x, y, z).chunk())
        .map(|chunk| [chunk.x, chunk.y, chunk.z])
        .collect();
    let asked: Vec<ChunkPos> = glazed
        .into_iter()
        .map(|[x, y, z]| ChunkPos::new(x, y, z))
        .filter(|&chunk| clients[0].held(chunk).is_none())
        .collect();
    for &chunk in &asked {
        clients[0].want(chunk);
    }
    let held = u32::try_from(asked.len()).expect("a few chunks") + clients[0].view().world.chunks_resident;
    clients[0].pump_until("the chunks of the glass", |view| view.world.chunks_resident == held);
    let mut stand = |ticks| pump_ticks(clients, ticks, |_, client| _ = client.walk_once_a_tick(MoveInput::default()));
    let before = server.stats();
    // Facing west, to the player, whom each sees through the glass and walks at until it stops them.
    let hunters: Vec<_> = [0, 2, 4]
        .into_iter()
        .map(|aside| server.spawn_mob(kind, mx + 9, mz + aside, -90.0).expect("a hunter spawns").handle)
        .collect();
    let bash = EditCause::Bash as usize;
    let cracks = || -> u64 {
        server.datagram_bytes_by_player().iter().map(|(_, carried)| carried[Carried::Cracks as usize]).sum()
    };
    let cracks_before = cracks();
    wait_for(
        "the hunters to hit the glass and break some of it",
        || {
            stand(1);
            server.stats()
        },
        |stats| stats.bash_hits > before.bash_hits && stats.edits_by_cause[bash] > before.edits_by_cause[bash],
    );
    assert!(cracks() > cracks_before, "and the cracks of the glass to be told, on the ticks measured");
    for hunter in hunters {
        server.despawn_mob(hunter).expect("a hunter despawns");
    }
    for chunk in asked {
        clients[0].unwant(chunk);
    }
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

/// Runs predicted builds (place then break) on `client`, measuring API-thread allocations across
/// every `pump`, `aim`, and `walk` call.
fn pump_predicted_builds(client: &mut ScriptedClient, pumped: &mut usize) -> u64 {
    let mut allocations = 0u64;
    let measure_pump = |client: &mut ScriptedClient, allocations: &mut u64, pumped: &mut usize| {
        let before = thread_allocations();
        client.core().pump();
        *allocations += thread_allocations() - before;
        *pumped += 1;
        std::thread::sleep(PUMP_INTERVAL); // wall: pace
    };
    client.stepping();
    let [sx, sy, sz] = client.core().view().player.position.chunk;
    let spawn_chunk = ChunkPos::new(sx, sy, sz);
    client.look_from(spawn_chunk, mork_core::replica::MorkViewDistance::cube(1));
    let mut guard = HangGuard::start();
    loop {
        let world = client.core().view().world;
        if world.view_distance_chunks > 0 && world.chunks_resident == world.view_distance_chunks {
            break;
        }
        guard.saw((u64::from(world.chunks_resident), u64::from(world.view_distance_chunks)));
        guard.check("the chunks around the player to load for predicted builds");
        measure_pump(client, &mut allocations, pumped);
    }
    let seed_tick = client.core().view().player.tick;
    let guard = HangGuard::start();
    while client.core().view().player.tick == seed_tick {
        guard.check("a word after stepping to seed prediction");
        measure_pump(client, &mut allocations, pumped);
    }
    let placed = support::placed_block();
    let target_aim = (0u16..16)
        .find_map(|step| {
            let angle = f32::from(step) * std::f32::consts::TAU / 16.0;
            let before = thread_allocations();
            let aim = client.core().aim([angle.cos(), -0.65, angle.sin()]).expect("session held and player placed");
            allocations += thread_allocations() - before;
            let aim = aim?;
            Some((aim.before?, aim.look))
        })
        .expect("a placeable voxel within reach");
    let builds = [
        mork_core::build::Build::Place { at: target_aim.0, block: placed, look: target_aim.1 },
        mork_core::build::Build::Break { at: target_aim.0, look: target_aim.1 },
    ];
    for build in builds {
        let mut guard = HangGuard::start();
        loop {
            let before = thread_allocations();
            let walked = client
                .core()
                .walk(mork_capi::state::Controls {
                    input: MoveInput::default(),
                    hand: None,
                    build: Some(build),
                    mode: None,
                })
                .expect("player placed");
            allocations += thread_allocations() - before;
            if walked.outcome == mork_capi::state::MorkWalkOutcome::Sent {
                break;
            }
            let (clock_tick, pumps) = {
                let view = client.core().view();
                (view.clock_tick, view.pumps)
            };
            guard.saw((clock_tick, pumps));
            guard.check("a schedule tick for a predicted build");
            measure_pump(client, &mut allocations, pumped);
        }
    }
    let mut guard = HangGuard::start();
    loop {
        let pending = client.core().view().prediction.pending_builds;
        let shown_in_use = client.drawn_checks().map_or(0, |c| c.shown_slots_in_use);
        if pending == 0 && shown_in_use == 0 {
            break;
        }
        guard.saw((u64::from(pending), u64::from(shown_in_use)));
        guard.check("predicted builds and shown slots to settle");
        measure_pump(client, &mut allocations, pumped);
    }
    let build_counts = client.core().view().prediction.builds;
    assert!(build_counts.judged_landed >= 1, "at least one predicted build landed: {build_counts:?}");
    assert!(build_counts.shown_slots_high_water >= 1, "at least one shown slot was used: {build_counts:?}");
    allocations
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
    allocations += pump_predicted_builds(&mut client, &mut pumped);

    // The walk's replay ring, filled and overfilled while no word of the player comes back (the actors are lost),
    // sends and pumps among it: what the ring does at its bound, fencing the replay, takes nothing the session
    // did not size with it.
    client.ignore_actors(true);
    let told = client.view().player.tick;
    let overflows = client.view().prediction.counts.ring_overflows;
    let first = client.view().last_server_tick + 1;
    for tick in (first..).take(OVERFILLING_INPUTS) {
        let before = thread_allocations();
        while client.core().send_input(tick, MoveInput::default(), None, None, None) == Err(MorkResult::QueueFull) {
            client.core().pump();
        }
        client.view();
        allocations += thread_allocations() - before;
    }
    let counts = client.view().prediction.counts;
    assert_eq!(client.view().player.tick, told, "the server's word of the player came while the actors were lost");
    assert!(counts.ring_overflows > overflows, "the ring never overflowed: {counts:?}");
    println!(
        "the client meshed {} chunks and an edit over {pumped} pumps, and sent {OVERFILLING_INPUTS} inputs \
         ({} ring overflows) with no word back, which made {allocations} allocations",
        held.len(),
        counts.ring_overflows - overflows
    );
    assert_eq!(allocations, 0, "the client's pumps allocated");
}

/// A leave and a join that reuse a seat allocate nothing on the sim and generation threads; runs as a phase of
/// `steady_ticks_allocate_nothing_on_the_sim_and_generation_threads` after its 120-tick warm-up.
fn a_leave_and_a_join_that_reuse_a_seat_allocate_nothing_on_the_sim_and_generation_threads(
    server: &Server,
    clients: &mut Vec<ScriptedClient>,
) {
    let before = owned_threads_allocations();
    let mut leaves = clients.pop().expect("two clients");
    leaves.disconnect();
    leaves.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    wait_for("the seat to be free", || server.stats(), |stats| stats.seats_taken == 1);
    // The returning client is seated, holds its ground and steps onto more, so the sim has seated
    // it and served it, and plays on with both.
    let mut returns = join(server);
    wait_for("the seat to be taken again", || server.stats(), |stats| stats.seats_taken == 2);
    walk_to(&mut returns, 1);
    pump_ticks(clients, SPAN_TICKS, |_, _| {});
    let after = owned_threads_allocations();
    clients.push(returns);

    println!(
        "a leave and a join: the sim made {} allocations, the generation threads {}",
        after.0 - before.0,
        after.1 - before.1
    );
    assert_eq!(after, before, "a seat's leave or join allocated on a thread that owns the world");
    assert_eq!(server.stats().connections.len(), 2);
}

/// A player of the new ground who joins and steps once, so the sim has stood and stepped them.
fn join_new_ground(server: &Server, player: &Player) -> ScriptedClient {
    let mut client = ScriptedClient::start_as(player, None);
    client.enter(server.local_addr());
    client.begin_world(&SPEC);
    client.stepping();
    client
}

/// Leaves, once the server has freed the seat.
fn leave_new_ground(server: &Server, mut client: ScriptedClient) {
    client.disconnect();
    client.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    wait_for("the seat to be free", || server.stats(), |stats| stats.seats_taken == 0);
}

/// On new ground each placement the server makes: a player who is new, one who comes back to where they left,
/// one who comes back to find a block there (and is looked a place for near it), and a mob the desk places.
fn place_on_new_ground(server: &Server) {
    let player = Player::new();
    let mut client = join_new_ground(server, &player);
    let [x, y, z] = client.player().position.voxel();
    leave_new_ground(server, client);
    client = join_new_ground(server, &player);
    leave_new_ground(server, client);
    let at = VoxelPos::new(x, y, z);
    server.edit(at, support::rock()).expect("the edit is allowed").expect("the voxel changes");
    client = join_new_ground(server, &player);
    assert_ne!(client.player().position.voxel(), [x, y, z], "the player comes back beside the block");
    let zombie = support::shared().actors().kind_number("mork.bestiary:zombie_1").expect("a kind");
    let mob = server.spawn_mob(zombie, x + 8, z, 0.0).expect("a mob is placed").handle;
    server.despawn_mob(mob).expect("it despawns");
    leave_new_ground(server, client);
    server.edit(at, AIR).expect("the edit is allowed");
}

#[test]
fn placing_a_player_and_a_mob_on_new_ground_allocates_nothing_on_the_sim_and_generation_threads() {
    name_server_groups();
    support::choose_content("new-ground");
    let server = start_server_with(TICK_HZ, None, |mut content| {
        // `new-ground` has no mobs, the road's zombies being `play-new-ground`'s: none is to walk up and hit who is
        // placed.
        content.world.mobs.clear();
        content
    });
    // The first round makes the squares and sizes what the sessions and the desk take once.
    place_on_new_ground(&server);
    let before = owned_threads_allocations();
    place_on_new_ground(&server);
    let after = owned_threads_allocations();
    assert_eq!(after, before, "a placement allocated on a thread that owns the world");

    // The old generator panics when a faceted world asks it, in every build: a server of the new ground that has
    // taken a player, sent the chunk they stand in and stopped has nowhere asked it. `--release` runs this too.
    let mut client = join_new_ground(&server, &Player::new());
    let [x, y, z] = client.player().position.chunk;
    client.look_from(ChunkPos::new(x, y, z), mork_core::replica::MorkViewDistance::cube(1));
    client.pump_until("the chunks about the player", |view| {
        view.world.view_distance_chunks > 0 && view.world.chunks_resident == view.world.view_distance_chunks
    });
    leave_new_ground(&server, client);
    // A thread that panics aborts the process, so a server that stops had none that did.
    server.stop();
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
        // The blocked answer then proves every generation thread has started.
        content.world.generation_threads = 1;
        content
    });
    let address = server.local_addr();
    let runtime = tokio::runtime::Runtime::new().expect("a runtime for the raw clients");
    let wants = || (0..4).map(|x| ChunkPos::new(x, 0, 0));
    let capacity = support::server_content().capacity;
    let idle = group_live_bytes(Group::Network);
    let stalled = runtime.block_on(join_and_stall(address, &Player::new().key(), STALLED_WINDOW, wants()));
    let mut stalled = stalled.expect("joined");
    wait_for("the server to be blocked", || stalled.blocks_the_server(), |blocked| *blocked);
    // Starting the server spawns the workers but does not wait for them to start. Count
    // their allocations across the credit exercise, not across thread initialization.
    let owned = owned_threads_allocations();
    let before_credit = server.stats();
    runtime.block_on(stalled.check_credit(capacity.datagram_receive_bytes)).expect("the input stream");
    let received = before_credit.link.bytes_received + u64::from(capacity.datagram_receive_bytes);
    let running = wait_for(
        "the queue's worth of traffic and another tick",
        || server.stats(),
        |stats| stats.link.bytes_received > received && stats.ticks > before_credit.ticks,
    );
    assert_eq!(running.seats_taken, 1);
    assert_eq!(owned_threads_allocations(), owned, "the sim or generation allocated under backpressure");
    runtime.block_on(stalled.breach_the_input_stream()).expect("breached");
    wait_for(
        "the seat to be free",
        || server.stats(),
        |stats| stats.sessions_ended_lost == 1 && stats.seats_taken == 0,
    );

    // Nextest gives this scenario a process. Include handshake, blocked answers and teardown;
    // the client runs on separate, uncounted workers. A free is charged where it happens.
    let peak = group_peak_bytes(Group::Network) - idle;
    report("allocation.stalled.network_peak_rise", rise(peak), "bytes");
    assert!(peak > 0 && peak < i64::from(capacity.network_peak_bytes), "network peak rise {peak}");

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

/// A join fetches the content it does not hold once, and the joins after it take it from the cache;
/// a join from the content stage it measured is welcomed. That the fetch's payload and what its one
/// load parsed it into are freed before `Join` is sent (D-VJ4AJBXXRDPTBKNA, cache DESIGN part 4) is
/// held on the thread that frees them (core's `net::client::load_fetched`); what each join's
/// connection adds to the client's net runtime is printed, as no event orders quinn's frees
/// (D-NQZOY45L24TQMRQ7).
#[test]
fn a_join_fetches_the_content_once_and_the_joins_after_take_it_from_the_cache() {
    name_server_groups();
    let server = start_server_of(FETCHED, |content| content);
    let payload = server.served.payload().len();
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
    // What each join's connection adds to the runtime's heap, from the close of the last one to where
    // the stage waits for the client's answer: the content is in the cache then, and no session's
    // traffic moves the heap yet.
    let stage_growth = |client: &mut ScriptedClient| {
        let before = group_live_bytes(Group::ClientNetwork);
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
    report("allocation.fetch.client_network_past_cached", rise(fetched - largest), "bytes");
}

/// Serving content is sending the payload from the server's block: the sim and the generation
/// threads allocate nothing while clients fetch it. How far the network runtime's heap, which holds
/// each connection's buffers while it lasts, moves round after round of fetches is printed, as no
/// event orders quinn's frees (D-NQZOY45L24TQMRQ7), and is not asserted: the payload's sharing is the
/// `Bytes` clone the session sends, not a reading of quinn's heap (B-K3VH2Z3E2VTYQODK).
#[test]
fn serving_content_allocates_nothing_on_the_sim_and_generation_threads() {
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
        group_live_bytes(Group::Network)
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
         runtime's live bytes, as each round's sessions ended, {floors:?}",
        stats.content_sent,
        after.0 - before.0,
        after.1 - before.1
    );
    assert_eq!(stats.content_sent, ((FETCH_ROUNDS + 2) * FETCHES_A_ROUND) as u64);
    assert!(group_allocations(Group::Network) > network_before, "the network group was never counted");
    assert_eq!(after, before, "a thread that owns the world allocated while content was served");
    let risen = floors.last().expect("rounds") - floors.first().expect("rounds");
    report("allocation.serving.network_rise", rise(risen), "bytes");
}
