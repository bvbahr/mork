//! Players walking the shared world: scripted clients against a real server over real QUIC on
//! loopback. The walls, ledges and falls of the step itself are the core's own tests, on worlds made
//! to measure; these hold that a join, a stamped input, the server's world and another client's view
//! of it add up to a player that walks.

use crate::support::Server;
use crate::support::{self, ScriptedClient, start_server, start_server_with, wait_for};
use mork_capi::state::MorkPlayer;
use mork_core::actors::position::MorkPosition;
use mork_core::content::DevtoolsGrant;
use mork_core::movement::{MOVEMENT_MODES, MorkModeAdmission, MorkMovementMode, MoveInput};
use mork_core::session::MorkSessionSpec;
use mork_core::world::VoxelPos;
use mork_core::world::coords::{CHUNK_EDGE_METRES, VOXEL_METRES};

const TICK_HZ: u32 = 30;
/// The wall's extent around the player's voxel: across, and from below the feet to above the head.
const WALL_X: std::ops::RangeInclusive<i32> = -3..=3;
const WALL_Y: std::ops::RangeInclusive<i32> = -2..=6;
const FORWARD: MoveInput = MoveInput { forward: 127, strafe: 0, yaw: 0, pitch: 0, jump: false, descend: false };
const STILL: MoveInput = MoveInput { forward: 0, ..FORWARD };
const SPEC: MorkSessionSpec =
    MorkSessionSpec { resident_chunks: 4, spare_slots: 2, actors: 4, columns: 9, mesh_pages: 64 };

fn metres(at: &MorkPosition) -> [f64; 3] {
    std::array::from_fn(|axis| f64::from(at.chunk[axis]) * f64::from(CHUNK_EDGE_METRES) + f64::from(at.offset[axis]))
}

/// A voxel's edge in metres.
fn voxel() -> f64 {
    f64::from(VOXEL_METRES)
}

/// The voxel a point of the world is in.
fn voxel_of(at: &MorkPosition) -> [i32; 3] {
    // A voxel index is a few thousand at most here.
    #[allow(clippy::cast_possible_truncation)]
    metres(at).map(|metres| (metres / voxel()).floor() as i32)
}

/// The voxels over flat ground a scenario clears for a player, a few more than it is tall.
fn headroom() -> i32 {
    // A player is a few voxels tall.
    #[allow(clippy::cast_possible_truncation)]
    let tall = (f64::from(support::player_habitus().height) / voxel()).ceil() as i32;
    tall + 2
}

fn join(server: &Server) -> ScriptedClient {
    let mut client = ScriptedClient::start(None);
    client.enter(server.local_addr());
    client
}

/// Sends `input` for each of the next `ticks` ticks, one a tick as a client plays.
fn hold(client: &mut ScriptedClient, input: MoveInput, ticks: u64) {
    for _ in 0..ticks {
        let heard = client.view().last_server_tick;
        client.pump_until("the next tick", |view| view.last_server_tick > heard);
        client.walk(input);
    }
}

#[test]
fn a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall() {
    let server = start_server(TICK_HZ, None);
    let mut client = join(&server);

    let spawned = {
        client.pump_until("the first word of the player", |view| view.player.tick > 0);
        client.player()
    };
    assert!(spawned.grounded != 0, "a player stands from the first word of it");
    let start = client.stepping();
    assert_eq!(metres(&start.position), metres(&spawned.position), "the player moved from where it spawned");
    assert!(start.grounded != 0 && start.velocity[1] == 0.0, "a player on the ground has no vertical speed");

    // A wall across the way ahead, a voxel thick, from below the feet to above the head, over
    // ground made flat up to it, so that the player meets its face rather than a slope past it.
    let radius = f64::from(support::player_habitus().radius);
    let [vx, vy, vz] = voxel_of(&start.position);
    let wall_z = vz + 8;
    support::level(&server, vx + WALL_X.start()..=vx + WALL_X.end(), vz - 1..=wall_z, vy - 1, headroom());
    let wall: Vec<VoxelPos> = WALL_X.flat_map(|x| WALL_Y.map(move |y| VoxelPos::new(vx + x, vy + y, wall_z))).collect();
    support::fill(&server, &wall, support::lamp());

    hold(&mut client, FORWARD, 75);
    let player = client.player();
    let (from, to) = (metres(&start.position), metres(&player.position));
    let front = f64::from(wall_z) * voxel();
    assert!(to[2] - from[2] > 2.0, "the player walked {} m toward the wall", to[2] - from[2]);
    assert!(to[2] <= front - radius + 1e-3, "the player is at z {} past the wall's face at {front}", to[2]);
    assert!(to[2] >= front - radius - 0.5, "the player stopped {} m short of the wall", front - radius - to[2]);
    assert!(player.grounded != 0, "a player at a wall stands on the ground");

    // It stands where it stopped once it stops asking to walk.
    hold(&mut client, STILL, 15);
    let rest = client.player();
    assert_eq!(metres(&rest.position), to, "the player moved with nothing asked of it");

    fly_under_a_ceiling_and_land(&server, &mut client, [vx, vy, vz], wall_z);
    server.stop();
}

/// The base grants the devtools' flight and the player's kind can fly: the player at the wall flies
/// up until a ceiling placed over it stops it, hangs there, flies back the way it came at that
/// height, and lands once it walks again. The flight itself is the core's tests'; this holds that the
/// mode asked for over the wire is the one the sim steps and the snapshot tells.
fn fly_under_a_ceiling_and_land(server: &Server, client: &mut ScriptedClient, [vx, vy, vz]: [i32; 3], wall_z: i32) {
    const RISE: MoveInput = MoveInput { jump: true, ..STILL };
    const BACK: MoveInput = MoveInput { forward: -127, ..STILL };
    let admitted = [MorkModeAdmission::Admitted; MOVEMENT_MODES];
    assert_eq!(client.view().mode_admissions, admitted, "the welcome admits every mode to the base's player");

    // The cleared room's top layer, over the way the player walked: some way above its head.
    let ceiling_y = vy + headroom() - 1;
    let ceiling: Vec<VoxelPos> =
        WALL_X.flat_map(|x| (vz - 1..wall_z).map(move |z| VoxelPos::new(vx + x, ceiling_y, z))).collect();
    support::fill(server, &ceiling, support::lamp());

    let ground = metres(&client.player().position);
    assert_eq!(
        client.choose_mode(MorkMovementMode::Fly).mode,
        MorkMovementMode::Fly,
        "the player flies once it asks to"
    );
    hold(client, RISE, 30);
    let hung = client.player();
    let height = f64::from(support::player_habitus().height);
    let under = f64::from(ceiling_y) * voxel() - height;
    let at = metres(&hung.position);
    assert_eq!(hung.mode, MorkMovementMode::Fly, "the player flies on with no mode asked for");
    assert!(at[1] - ground[1] > 0.3, "the player rose {} m", at[1] - ground[1]);
    assert!(
        at[1] <= under + 1e-3,
        "the player's head is at {} m, past the ceiling at {}",
        at[1] + height,
        under + height
    );
    assert!(at[1] >= under - 0.05, "the player stopped {} m under the ceiling", under - at[1]);
    assert!(hung.grounded == 0, "a flier under a ceiling is not on the ground");

    // Few enough ticks that it stops short of where the ground was levelled from, then until it hangs.
    hold(client, BACK, 6);
    hold(client, STILL, 15);
    let across = metres(&client.player().position);
    assert!(at[2] - across[2] > 0.5, "the player flew {} m back", at[2] - across[2]);
    assert!((across[1] - at[1]).abs() < 1e-3, "a flier moving across fell or rose {} m", across[1] - at[1]);

    assert_eq!(
        client.choose_mode(MorkMovementMode::Walk).mode,
        MorkMovementMode::Walk,
        "the player walks once it asks to"
    );
    hold(client, STILL, 30);
    let landed = client.player();
    assert!(landed.grounded != 0, "a walker falls to the ground");
    let down = metres(&landed.position);
    assert!(
        (down[1] - ground[1]).abs() < 1e-3,
        "the player landed at {down:?}, off the floor it rose from at {ground:?}"
    );
}

#[test]
fn a_player_walks_up_a_ledge_of_a_voxel_and_stands_on_it() {
    /// How far the ledge reaches ahead of its face, in voxels, and how many each side of the player's column it spans.
    const LEDGE_DEPTH: i32 = 16;
    const LEDGE_SIDE: i32 = 1;
    /// Ticks enough to reach the face and climb on, and not to walk off the far end.
    const WALKING_TICKS: u64 = 45;
    let server = start_server(TICK_HZ, None);
    let mut client = join(&server);
    let start = client.stepping();

    // One voxel, half a metre, which is under the content's step height: a slab from its face on,
    // at the layer the player's feet are in, over ground made flat where the player stands, so that
    // the step up is the slab's alone.
    let [vx, vy, vz] = voxel_of(&start.position);
    let face = vz + 8;
    support::level(
        &server,
        vx - LEDGE_SIDE - 1..=vx + LEDGE_SIDE + 1,
        vz - 1..=face + LEDGE_DEPTH + 1,
        vy - 1,
        headroom(),
    );
    let ledge: Vec<VoxelPos> = (vx - LEDGE_SIDE..=vx + LEDGE_SIDE)
        .flat_map(|x| (face..face + LEDGE_DEPTH).map(move |z| VoxelPos::new(x, vy, z)))
        .collect();
    support::fill(&server, &ledge, support::lamp());

    hold(&mut client, FORWARD, WALKING_TICKS);
    let player = client.player();
    let (from, to) = (metres(&start.position), metres(&player.position));
    let (face, far_end) = (f64::from(face) * voxel(), f64::from(face + LEDGE_DEPTH) * voxel());
    assert!(
        to[2] > face + f64::from(support::player_habitus().radius),
        "the player is at z {} short of the ledge",
        to[2]
    );
    assert!(to[2] < far_end, "the player walked off the ledge's far end, at z {}", to[2]);
    assert!(
        (to[1] - from[1] - voxel()).abs() < 1e-3,
        "the player rose {} m, not the ledge's one voxel",
        to[1] - from[1]
    );
    assert!(player.grounded != 0, "a player on a ledge stands on it");
    server.stop();
}

#[test]
fn an_input_that_comes_late_is_applied_at_the_next_tick_and_one_too_far_ahead_is_refused() {
    let server = start_server(TICK_HZ, None);
    let mut client = join(&server);
    let welcome = client.view().player_actor;
    let lead = u64::from(client.view().input_lead_ticks);
    assert!(lead > 0 && welcome < 16, "the welcome says which actor is the player's and how far ahead inputs may go");
    client.stepping();

    let heard = client.view().last_server_tick;
    let late = client.send_input(1, FORWARD);
    client.pump_until("the late input to be applied", |view| view.player.applied_seq == late);
    let player = client.player();
    // The first boundary the sim reached after the input came: the client cannot know which tick
    // that was, but it is after the last it had heard and no later than the one that told of it.
    let told_at = client.view().last_server_tick;
    assert!(
        (heard + 1..=told_at).contains(&player.applied_tick),
        "an input stamped for tick 1 was applied at {}, after tick {heard} was heard and told at {told_at}",
        player.applied_tick
    );
    assert!(server.stats().inputs_late >= 1, "the server did not count the late input");

    let heard = client.view().last_server_tick;
    let too_far = client.send_input(heard + lead + 100, FORWARD);
    client.pump_until("the refusal", |view| view.player.refused_seq == too_far);
    assert!(server.stats().inputs_refused >= 1, "the server did not count the refused input");
    assert_ne!(client.player().applied_seq, too_far, "an input past the lead window was applied");
    server.stop();
}

/// Where the other player is, in metres from this one, once the actors' view has eased onto it.
fn other_offset(client: &mut ScriptedClient) -> Option<[f32; 3]> {
    match client.others()[..] {
        [] => None,
        [offset] => Some(offset),
        ref more => panic!("one other player, not {}", more.len()),
    }
}

#[test]
fn two_clients_see_each_other_move_and_leave() {
    let server = start_server(TICK_HZ, None);
    let mut walker = join(&server);
    let mut watcher = join(&server);
    for client in [&mut walker, &mut watcher] {
        client.load_actors();
        client.begin_world(&SPEC);
    }
    walker.stepping();
    watcher.stepping();
    assert_ne!(walker.view().player_actor, watcher.view().player_actor, "two players are one actor");
    let seen = wait_for(
        "each to see the other",
        || (other_offset(&mut walker), other_offset(&mut watcher)),
        |(by_walker, by_watcher)| by_walker.is_some() && by_watcher.is_some(),
    );
    let before = seen.1.expect("seen");

    hold(&mut walker, FORWARD, 30);
    hold(&mut walker, STILL, 30);
    // The watcher's picture of the walker catches up with where the server has it.
    let truth = |walker: &MorkPlayer, watcher: &MorkPlayer| {
        let [wx, wy, wz] = metres(&walker.position);
        let [vx, vy, vz] = metres(&watcher.position);
        [wx - vx, wy - vy, wz - vz]
    };
    wait_for(
        "the watcher to see the walker where it stopped",
        || {
            let drawn = other_offset(&mut watcher).expect("the walker is still there");
            let (walker, watcher) = (walker.player(), watcher.player());
            let truth = truth(&walker, &watcher);
            (0..3).map(|axis| (f64::from(drawn[axis]) - truth[axis]).abs()).fold(0.0, f64::max)
        },
        |&error| error < 0.1,
    );
    let after = other_offset(&mut watcher).expect("seen");
    assert!(after[2] - before[2] > 2.0, "the walker was seen to move {} m", after[2] - before[2]);

    drop(walker);
    wait_for("the walker to be gone from the watcher's world", || other_offset(&mut watcher), Option::is_none);
    let stats = wait_for("the server to free the seat", || server.stats(), |stats| stats.seats_taken == 1);
    assert_eq!(stats.sessions_ended_lost, 0);
    server.stop();
}

/// How many players walk the same walk in the determinism scenario: enough seats that the order of
/// the tick, which starts a seat later each tick, begins at each of them more than once.
const WALKERS: usize = 3;
const WALK_TICKS: u64 = 20;
const REST_TICKS: u64 = 15;
/// How far ahead of the last tick heard an input is stamped: past a tick of loopback, inside the lead.
const AHEAD_TICKS: u64 = 4;

#[test]
fn the_same_inputs_take_every_seat_to_the_same_place() {
    // Seats that spawn apart walk on different ground, so these spawn together; a server that grants
    // nobody the devtools denies each the flight it asks for, and each walks on with the others.
    let server = start_server_with(TICK_HZ, None, |mut content| {
        content.players.spawn_spacing_voxels = 0;
        content.devtools.grant = DevtoolsGrant::Nobody;
        content
    });
    let mut clients: Vec<ScriptedClient> = (0..WALKERS).map(|_| join(&server)).collect();
    for client in &mut clients {
        client.stepping();
        let fly = MorkMovementMode::Fly as usize;
        assert_eq!(client.view().mode_admissions[fly], MorkModeAdmission::NotGranted, "the welcome says why not");
        let denied = client.choose_mode(MorkMovementMode::Fly);
        assert_eq!(denied.mode, MorkMovementMode::Walk, "a seat denied flight walks on");
    }
    let walkers = u64::try_from(WALKERS).expect("a few");
    assert_eq!(server.stats().modes_denied, walkers, "each seat's ask to fly was denied once");
    let start = metres(&clients[0].player().position)[2];
    // Stamped by one schedule, so that no seat's input is earlier or later than another's.
    let first = clients.iter_mut().map(|client| client.view().last_server_tick).max().expect("walkers") + AHEAD_TICKS;
    let end = first + WALK_TICKS + REST_TICKS;
    for tick in first..end {
        let input = if tick < first + WALK_TICKS { FORWARD } else { STILL };
        for client in &mut clients {
            // Each input goes as its tick draws near, inside the window the server takes them in.
            client.pump_until("the tick to draw near", |view| view.last_server_tick + AHEAD_TICKS >= tick);
            client.send_input(tick, input);
        }
    }
    let rests: Vec<MorkPlayer> = clients
        .iter_mut()
        .map(|client| {
            client.pump_until("the walk to be over", |view| view.player.tick >= end);
            client.player()
        })
        .collect();
    let stats = server.stats();
    assert_eq!((stats.inputs_late, stats.inputs_refused), (0, 0), "an input missed its tick or was sent too early");
    let walked = metres(&rests[0].position)[2] - start;
    assert!(walked > 2.0, "the players walked {walked} m");
    for rest in &rests[1..] {
        assert_eq!(rest.position, rests[0].position, "a seat ended elsewhere than the first");
    }
    assert!(rests.iter().all(|rest| rest.mode == MorkMovementMode::Walk), "a seat denied flight flew");
    server.stop();
}
