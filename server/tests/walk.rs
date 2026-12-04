//! Players walking the shared world: scripted clients against a real server over real QUIC on
//! loopback. The walls, ledges and falls of the step itself are the core's own tests, on worlds made
//! to measure; these hold that a join, a stamped input, the server's world and another client's view
//! of it add up to a player that walks.

mod support;

use std::time::Duration;

use mork_capi::state::{MorkConnState, MorkPlayer};
use mork_core::actors::position::MorkPosition;
use mork_core::movement::MoveInput;
use mork_core::session::MorkSessionSpec;
use mork_core::world::VoxelPos;
use mork_core::world::block::LAMP;
use mork_server::Server;
use support::{ScriptedClient, start_server, wait_for};

const TICK_HZ: u32 = 30;
/// A voxel's edge in metres, and a chunk's in voxels.
const VOXEL: f64 = 0.5;
const CHUNK_VOXELS: i32 = 16;
/// The player's body, as `content/movement.json` has it.
const RADIUS: f64 = 0.3;
const FORWARD: MoveInput = MoveInput { forward: 127, strafe: 0, yaw: 0, jump: false };
const STILL: MoveInput = MoveInput { forward: 0, strafe: 0, yaw: 0, jump: false };
const SPEC: MorkSessionSpec = MorkSessionSpec { resident_chunks: 4, spare_slots: 2, actors: 4 };

fn metres(at: &MorkPosition) -> [f64; 3] {
    std::array::from_fn(|axis| f64::from(at.chunk[axis]) * f64::from(CHUNK_VOXELS) * VOXEL + f64::from(at.offset[axis]))
}

/// The voxel a point of the world is in.
fn voxel_of(at: &MorkPosition) -> [i32; 3] {
    // A voxel index is a few thousand at most here.
    #[allow(clippy::cast_possible_truncation)]
    metres(at).map(|metres| (metres / VOXEL).floor() as i32)
}

fn join(server: &Server) -> ScriptedClient {
    let mut client = ScriptedClient::start(None);
    client.connect(server.local_addr());
    client.pump_until("the welcome", |view| view.state == MorkConnState::Connected);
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

fn landed(client: &mut ScriptedClient) -> MorkPlayer {
    client.pump_until("the player to land", |view| view.player.tick > 0 && view.player.grounded);
    client.player()
}

#[test]
fn a_player_falls_to_the_ground_walks_and_is_stopped_by_a_wall() {
    let server = start_server(TICK_HZ, None);
    let mut client = join(&server);

    let spawn_height = {
        client.pump_until("the first word of the player", |view| view.player.tick > 0);
        metres(&client.player().position)[1]
    };
    let start = landed(&mut client);
    assert!(metres(&start.position)[1] < spawn_height - 1.0, "the player did not fall from {spawn_height} m");
    assert_eq!(start.velocity[1], 0.0, "a player on the ground has no vertical speed");

    // A wall across the way ahead, a metre thick of a voxel, from below the feet to above the head.
    let [vx, vy, vz] = voxel_of(&start.position);
    let wall_z = vz + 8;
    for x in vx - 3..=vx + 3 {
        for y in vy - 2..=vy + 6 {
            let _ = server.edit(VoxelPos::new(x, y, wall_z), LAMP).expect("the edit is allowed");
        }
    }
    wait_for("the wall to be built", || server.stats().edits_applied, |&edits| edits >= 7 * 9 / 2);

    hold(&mut client, FORWARD, 75);
    let player = client.player();
    let (from, to) = (metres(&start.position), metres(&player.position));
    let front = f64::from(wall_z) * VOXEL;
    assert!(to[2] - from[2] > 2.0, "the player walked {} m toward the wall", to[2] - from[2]);
    assert!(to[2] <= front - RADIUS + 1e-3, "the player is at z {} past the wall's face at {front}", to[2]);
    assert!(to[2] >= front - RADIUS - 0.5, "the player stopped {} m short of the wall", front - RADIUS - to[2]);
    assert!(player.grounded, "a player at a wall stands on the ground");

    // It stands where it stopped once it stops asking to walk.
    hold(&mut client, STILL, 15);
    let rest = client.player();
    assert_eq!(metres(&rest.position), to, "the player moved with nothing asked of it");
    server.stop();
}

#[test]
fn an_input_that_comes_late_is_applied_at_the_next_tick_and_one_too_far_ahead_is_refused() {
    let server = start_server(TICK_HZ, None);
    let mut client = join(&server);
    let welcome = client.view().player_actor;
    let lead = u64::from(client.view().input_lead_ticks);
    assert!(lead > 0 && welcome < 16, "the welcome says which actor is the player's and how far ahead inputs may go");
    landed(&mut client);

    let late = client.send_input(1, FORWARD);
    let acknowledged = client.pump_until("the late input to be applied", |view| view.player.applied_seq == late);
    let player = client.player();
    assert!(player.applied_tick > 1, "an input stamped for tick 1 was applied at {}", player.applied_tick);
    assert!(acknowledged < Duration::from_secs(5));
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
    landed(&mut walker);
    landed(&mut watcher);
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
    let stats = wait_for("the server to free the seat", || server.stats(), |stats| stats.seats_held == 1);
    assert_eq!(stats.sessions_ended_lost, 0);
    server.stop();
}
