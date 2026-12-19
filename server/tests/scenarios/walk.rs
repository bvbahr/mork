//! Players walking the shared world: scripted clients against a real server over real QUIC on
//! loopback. The walls, ledges and falls of the step itself are the core's own tests, on worlds made
//! to measure; these hold that a join, a stamped input, the server's world and another client's view
//! of it add up to a player that walks.

use crate::support::Server;
use crate::support::{self, ScriptedClient, start_server, start_server_with, wait_for};
use mork_capi::state::{MorkConnState, MorkPlayer, MorkWalkOutcome, MorkWalked};
use mork_core::actors::position::MorkPosition;
use mork_core::build::{Build, Denied};
use mork_core::content::DevtoolsGrant;
use mork_core::movement::{Action, MOVEMENT_MODES, MorkModeAdmission, MorkMovementMode, MoveInput};
use mork_core::net::LinkConditions;
use mork_core::predict::{MorkBuildCounts, MorkPredictionCounts};
use mork_core::replica::MorkViewDistance;
use mork_core::session::MorkSessionSpec;
use mork_core::world::block::{AIR, MorkBlockId};
use mork_core::world::coords::{CHUNK_EDGE_METRES, VOXEL_METRES};
use mork_core::world::{ChunkPos, VoxelPos};
use mork_test_support::wall::HangGuard;
use std::time::Duration;

const TICK_HZ: u32 = 30;
/// The wall's extent around the player's voxel: across, and from below the feet to above the head.
const WALL_X: std::ops::RangeInclusive<i32> = -3..=3;
const WALL_Y: std::ops::RangeInclusive<i32> = -2..=6;
const FORWARD: MoveInput =
    MoveInput { forward: 127, strafe: 0, yaw: 0, pitch: 0, jump: false, descend: false, ..MoveInput::neutral() };
const STILL: MoveInput = MoveInput { forward: 0, ..FORWARD };
const SPEC: MorkSessionSpec = MorkSessionSpec {
    resident_chunks: 4,
    spare_slots: 2,
    actors: 0,
    remote_actors: 4,
    columns: 9,
    mesh_pages: 64,
    predicted_builds: 0,
    predicted_slots: 0,
};
/// The session of a player that walks the wall's way ahead of the server's word: room for the chunks it walks in.
const WAY_SPEC: MorkSessionSpec = MorkSessionSpec {
    resident_chunks: 16,
    spare_slots: 4,
    actors: 0,
    remote_actors: 0,
    columns: 25,
    mesh_pages: 256,
    predicted_builds: 0,
    predicted_slots: 0,
};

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

/// How far a replay of the server's word may differ from what the server said next, in metres: the wire's position
/// quantum is the least a replay from a told pose cannot know of the server's own.
const AGREE_METRES: f32 = 0.01;

/// What the player was shown, and told, at the moment the core sent one of its inputs.
struct Played {
    walked: MorkWalked,
    player: MorkPlayer,
}

/// Asks the core to walk the player with `input` once for each of the next `ticks` ticks heard, as the C client's
/// frame does, over a world the client holds. What each walk was shown as, before the server could answer it, is
/// returned; each must have been sent, as one attempt a tick is what a clock gives it.
fn play(client: &mut ScriptedClient, input: MoveInput, ticks: u64) -> Vec<Played> {
    (0..ticks)
        .map(|_| {
            // The clock is what a walk claims on, and either datagram of the tick moves it.
            let heard = client.view().clock_tick;
            client.pump_until("the next tick", |view| view.clock_tick > heard);
            let walked = client.play(input);
            assert_eq!(walked.outcome, MorkWalkOutcome::Sent, "the walk for the tick after {heard} was not sent");
            Played { walked, player: client.core().view().player }
        })
        .collect()
}

/// How far, in metres along y, the pose shown was above the server's last word of it, at most.
fn most_ahead_up(played: &[Played]) -> f64 {
    played
        .iter()
        .map(|played| metres(&played.player.position)[1] - metres(&played.player.told_position)[1])
        .fold(f64::MIN, f64::max)
}

/// How far, in metres along z, the pose shown was ahead of the server's last word of it, at most.
fn most_ahead(played: &[Played]) -> f64 {
    played
        .iter()
        .map(|played| metres(&played.player.position)[2] - metres(&played.player.told_position)[2])
        .fold(f64::MIN, f64::max)
}

/// Pumps until the server has told the player's state of the tick the last of `played` was sent for, which says
/// what every input of them did: from then the pose shown is what the server reports, unless the shown is wrong.
fn settle(client: &mut ScriptedClient, played: &[Played]) -> MorkPlayer {
    let through = played.last().expect("a walk").walked.tick;
    client.pump_until("the server to tell the state after the last input", |view| view.player.tick >= through);
    client.player()
}

/// `play` and `settle`: the player once the server has told the state after the last of the walk.
fn play_and_settle(client: &mut ScriptedClient, input: MoveInput, ticks: u64) -> MorkPlayer {
    let played = play(client, input, ticks);
    settle(client, &played)
}

/// The flat way ahead of a player standing in `start`, a voxel, ending at a wall across it.
struct Way {
    start: [i32; 3],
    wall_z: i32,
}

impl Way {
    /// A wall across the way ahead, a voxel thick, from below the feet to above the head, over ground made flat up to
    /// it, so that the player meets its face rather than a slope past it.
    fn lay(server: &Server, standing: &MorkPosition) -> Self {
        let [vx, vy, vz] = voxel_of(standing);
        let wall_z = vz + 8;
        support::level(server, vx + WALL_X.start()..=vx + WALL_X.end(), vz - 1..=wall_z + 6, vy - 1, headroom());
        let way = Self { start: [vx, vy, vz], wall_z };
        support::fill(server, &way.wall(), support::lamp());
        way
    }

    /// Like `lay`, on a server started with `support::laying_desk` and an explicit cleared headroom.
    fn lay_on_laying_desk(server: &Server, standing: &MorkPosition, clear: i32) -> Self {
        let [vx, vy, vz] = voxel_of(standing);
        let wall_z = vz + 8;
        support::lay_level(server, vx + WALL_X.start()..=vx + WALL_X.end(), vz - 1..=wall_z + 6, vy - 1, clear);
        let way = Self { start: [vx, vy, vz], wall_z };
        support::lay(server, &way.wall(), support::lamp());
        way
    }

    /// Whether `(x, z)` is one of the columns `Way` levels.
    fn contains_column(&self, x: i32, z: i32) -> bool {
        let [vx, _, vz] = self.start;
        (vx + WALL_X.start()..=vx + WALL_X.end()).contains(&x) && (vz - 1..=self.wall_z + 6).contains(&z)
    }

    /// The voxels of the wall across the way.
    fn wall(&self) -> Vec<VoxelPos> {
        let [vx, vy, _] = self.start;
        WALL_X.flat_map(|x| WALL_Y.map(move |y| VoxelPos::new(vx + x, vy + y, self.wall_z))).collect()
    }

    /// The layer of the cleared room's top, over the way the player walks.
    fn ceiling_y(&self) -> i32 {
        self.start[1] + headroom() - 1
    }

    /// The voxels of a ceiling over the way up to the wall, in the room's top layer.
    fn ceiling(&self) -> Vec<VoxelPos> {
        let ([vx, _, vz], y) = (self.start, self.ceiling_y());
        WALL_X.flat_map(|x| (vz - 1..self.wall_z).map(move |z| VoxelPos::new(vx + x, y, z))).collect()
    }

    /// Where the wall's face is, in metres along z.
    fn front(&self) -> f64 {
        f64::from(self.wall_z) * voxel()
    }

    /// The chunks the player can walk, fly and fall in on the way, ceiling, wall and run-out included.
    fn chunks(&self) -> Vec<ChunkPos> {
        let [vx, vy, vz] = self.start;
        let low = VoxelPos::new(vx + WALL_X.start(), vy - 2, vz - 2).chunk();
        let high = VoxelPos::new(vx + WALL_X.end(), vy + headroom() + 1, self.wall_z + 6).chunk();
        (low.x..=high.x)
            .flat_map(|x| (low.y..=high.y).flat_map(move |y| (low.z..=high.z).map(move |z| ChunkPos::new(x, y, z))))
            .collect()
    }

    /// Has the client hold the chunks of the way, as the server has them now, which a walk is predicted over,
    /// with an explicit session spec (e.g. with actor or predicted-build slots).
    fn open_with(&self, server: &Server, client: &mut ScriptedClient, spec: &MorkSessionSpec) {
        client.begin_world(spec);
        for pos in self.chunks() {
            client.want(pos);
        }
        self.hold_as_the_server_has_them(server, client);
    }

    /// Pumps until the client holds every chunk of the way as the server holds it, edits so far included.
    fn hold_as_the_server_has_them(&self, server: &Server, client: &mut ScriptedClient) {
        let chunks = self.chunks();
        let truth = support::read_together(&chunks, |&pos| (pos, server.chunk_state(pos)));
        wait_for(
            "the client to hold the way as the server has it",
            || {
                client.view();
                truth.iter().all(|&(pos, state)| client.held(pos) == Some((state, state.hash)))
            },
            |&held| held,
        );
    }
}

#[test]
#[ignore = "see ope_0401"]
fn a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall() {
    let server = start_server(TICK_HZ, None);
    let mut client = join(&server);
    client.load_actors();
    let mut watcher = join(&server);
    watcher.load_actors();
    watcher.begin_world(&SPEC);
    watcher.stepping();

    let spawned = {
        client.pump_until("the first word of the player", |view| view.player.tick > 0);
        client.player()
    };
    assert!(spawned.grounded != 0, "a player stands from the first word of it");
    let start = client.stepping();
    assert_eq!(metres(&start.position), metres(&spawned.position), "the player moved from where it spawned");
    assert!(start.grounded != 0 && start.velocity[1] == 0.0, "a player on the ground has no vertical speed");
    assert_ne!(client.view().player_actor, watcher.view().player_actor, "two players are one actor");

    let radius = f64::from(support::player_habitus().radius);
    let way = Way::lay(&server, &start.position);
    way.open_with(&server, &mut client, &MorkSessionSpec { remote_actors: 4, ..WAY_SPEC });
    let seen = wait_for(
        "each to see the other",
        || (other_offset(&mut client), other_offset(&mut watcher)),
        |(by_walker, by_watcher)| by_walker.is_some() && by_watcher.is_some(),
    );
    let watched_before = seen.1.expect("seen");

    // It walks ahead of the server's word of each step, and no pose it is shown is past the wall.
    let played = play(&mut client, FORWARD, 75);
    let front = way.front();
    let ahead = most_ahead(&played);
    assert!(ahead > 0.05, "the player was shown {ahead} m ahead of the server's word at most, before any answer");
    for played in &played {
        let at = metres(&played.player.position)[2];
        assert!(at <= front - radius + 1e-3, "the player was shown at z {at} past the wall's face at {front}");
    }
    let stopped = settle(&mut client, &played);
    let (from, to) = (metres(&start.position), metres(&stopped.position));
    assert!(to[2] - from[2] > 2.0, "the player walked {} m toward the wall", to[2] - from[2]);
    assert!(to[2] >= front - radius - 0.5, "the player stopped {} m short of the wall", front - radius - to[2]);
    assert!(stopped.grounded != 0, "a player at a wall stands on the ground");
    assert_eq!(metres(&stopped.position), metres(&stopped.told_position), "what is shown is what the server says");
    assert!(to[2] <= front - radius + 1e-3, "the server has the player at z {} past the wall's face", to[2]);
    let counts = client.view().prediction.counts;
    println!("prediction after the wall: {counts:?}");
    assert!(counts.comparable > 0, "no replay was compared with what was shown: {counts:?}");
    assert!(counts.distance_max < AGREE_METRES, "a replay of the server's word differed by {} m", counts.distance_max);
    assert_eq!((counts.stalls, counts.fallback_jumps), (0, 0), "the world held was not enough to predict: {counts:?}");

    // It stands where it stopped once it stops asking to walk, and the watcher sees it where it stopped.
    let played = play(&mut client, STILL, 15);
    let rest = settle(&mut client, &played);
    assert_eq!(metres(&rest.position), to, "the player moved with nothing asked of it");
    assert_eq!(metres(&rest.position), metres(&rest.told_position), "what is shown is what the server says");
    let truth = |walker: &MorkPlayer, watcher: &MorkPlayer| {
        let [wx, wy, wz] = metres(&walker.position);
        let [vx, vy, vz] = metres(&watcher.position);
        [wx - vx, wy - vy, wz - vz]
    };
    wait_for(
        "the watcher to see the walker where it stopped",
        || {
            let drawn = other_offset(&mut watcher).expect("the walker is still there");
            let (walker, watcher) = (client.player(), watcher.player());
            let truth = truth(&walker, &watcher);
            (0..3).map(|axis| (f64::from(drawn[axis]) - truth[axis]).abs()).fold(0.0, f64::max)
        },
        |&error| error < 0.1,
    );
    let watched_after = other_offset(&mut watcher).expect("seen");
    assert!(
        watched_after[2] - watched_before[2] > 2.0,
        "the walker was seen to move {} m",
        watched_after[2] - watched_before[2]
    );

    fly_under_a_ceiling_and_land(&server, &mut client, &way);
    fly_through_the_wall_and_leave_inside_it(&mut client, &way);
    rejoin_inside_the_wall_and_stand_on_its_column(&server, &mut client, &way);
    lose_each_stream_of_the_tick(&mut client, &server, "whole link");
    walk_through_a_wall_taken_down_while_replaying(&mut client, &server, &way, "whole link", true);
    end_world_returns_shown_pose_to_authority(&mut client);
    a_player_walks_up_a_ledge_of_a_voxel_and_stands_on_it(&server, &mut client);
    a_late_input_is_applied_and_counted_and_one_too_far_ahead_is_refused(&server, &mut client);

    // Dropping the walker removes it from the watcher's world and frees its seat cleanly.
    drop(client);
    wait_for("the walker to be gone from the watcher's world", || other_offset(&mut watcher), Option::is_none);
    let stats = wait_for("the server to free the seat", || server.stats(), |stats| stats.seats_taken == 1);
    assert_eq!(stats.sessions_ended_lost, 0);
    server.stop();
}

/// The base grants the devtools' flight and the player's kind can fly: the player at the wall flies
/// up until a ceiling placed over it stops it, hangs there, flies back the way it came at that
/// height, and lands once it walks again. The flight itself is the core's tests'; this holds that the
/// mode asked for over the wire is the one the sim steps and the snapshot tells.
fn fly_under_a_ceiling_and_land(server: &Server, client: &mut ScriptedClient, way: &Way) {
    const RISE: MoveInput = MoveInput { jump: true, ..STILL };
    const BACK: MoveInput = MoveInput { forward: -127, ..STILL };
    let mut admitted = [MorkModeAdmission::Admitted; MOVEMENT_MODES];
    admitted[MorkMovementMode::Climb as usize] = MorkModeAdmission::ByMovement;
    assert_eq!(client.view().mode_admissions, admitted, "the welcome admits every mode but the one movement enters");
    let denied_before = server.stats().modes_denied;
    assert_eq!(client.choose_mode(MorkMovementMode::Climb).mode, MorkMovementMode::Walk, "no ask enters a climb");
    assert_eq!(server.stats().modes_denied, denied_before + 1, "and it is counted");

    // The cleared room's top layer, over the way the player walked: some way above its head. The client holds it
    // before it flies, as it holds the ground, for the flight it shows ahead of the server's word.
    let ceiling_y = way.ceiling_y();
    support::fill(server, &way.ceiling(), support::lamp());
    way.hold_as_the_server_has_them(server, client);

    let before = client.view().prediction.counts;
    let ground = metres(&client.player().position);
    assert_eq!(
        client.choose_mode(MorkMovementMode::Fly).mode,
        MorkMovementMode::Fly,
        "the player flies once it asks to"
    );
    let risen = play(client, RISE, 30);
    let ahead_up = most_ahead_up(&risen);
    assert!(ahead_up > 0.05, "flight was shown {ahead_up} m above the server's word at most");
    let hung = settle(client, &risen);
    assert_eq!(client.view().prediction.counts.stalls, before.stalls, "flight stalled on held chunks");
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
    play(client, BACK, 6);
    let across = metres(&play_and_settle(client, STILL, 15).position);
    assert!(at[2] - across[2] > 0.5, "the player flew {} m back", at[2] - across[2]);
    assert!((across[1] - at[1]).abs() < 1e-3, "a flier moving across fell or rose {} m", across[1] - at[1]);

    assert_eq!(
        client.choose_mode(MorkMovementMode::Walk).mode,
        MorkMovementMode::Walk,
        "the player walks once it asks to"
    );
    let landed = play_and_settle(client, STILL, 30);
    assert!(landed.grounded != 0, "a walker falls to the ground");
    let down = metres(&landed.position);
    assert!(
        (down[1] - ground[1]).abs() < 1e-3,
        "the player landed at {down:?}, off the floor it rose from at {ground:?}"
    );
}

/// The most ticks the noclip phase may take, from the ask to the player standing again.
const NOCLIP_TICKS: u64 = 100;

/// The base grants the devtools' noclip and the player's kind can pass through blocks: the player flies through the
/// wall to its far side, comes back into it slowly, asks to walk while inside and is held in `fly_through`, still, as
/// it asks nothing; then it moves out and is told walking only once its box is clear, and stands on the near floor.
/// What passing through blocks does is the core's tests'; this holds the mode the server steps against the ask it
/// keeps, over the wire.
fn fly_through_the_wall_and_leave_inside_it(client: &mut ScriptedClient, way: &Way) {
    // Part speed, so that the player stops within the run-out past the wall, and never the full input.
    const THROUGH: MoveInput = MoveInput { forward: 40, ..STILL };
    const SLOWLY_BACK: MoveInput = MoveInput { forward: -16, ..STILL };
    const OUT: MoveInput = MoveInput { forward: -64, ..STILL };
    const OUT_STRIDES: u64 = 15;
    const STRIDE_TICKS: u64 = 3;
    let radius = f64::from(support::player_habitus().radius);
    let (front, back) = (way.front(), way.front() + voxel());
    let run_out = f64::from(way.wall_z + 6) * voxel();
    let overlaps_wall = |at: &MorkPosition| {
        let z = metres(at)[2];
        z + radius > front && z - radius < back
    };

    let begun = client.view().clock_tick;
    let floor = client.player();
    assert!(floor.grounded != 0 && !overlaps_wall(&floor.position), "the phase begins standing before the wall");
    let floor_y = metres(&floor.position)[1];
    assert_eq!(
        client.choose_mode(MorkMovementMode::FlyThrough).mode,
        MorkMovementMode::FlyThrough,
        "the player passes through blocks once it asks to"
    );

    // Plays `input` a tick at a time until the pose shown is `done`, and none of them is past the run-out.
    let fly_until = |client: &mut ScriptedClient, input: MoveInput, done: &dyn Fn(&MorkPosition) -> bool| {
        for _ in 0..NOCLIP_TICKS {
            let shown = play(client, input, 1).remove(0).player;
            assert!(metres(&shown.position)[2] <= run_out, "the player was shown past the wall's run-out");
            if done(&shown.position) {
                return;
            }
        }
        panic!("the player did not get where it was flying to");
    };
    fly_until(client, THROUGH, &|at| metres(at)[2] - radius > back + 0.05);
    let far = play_and_settle(client, STILL, 4);
    assert!(metres(&far.position)[2] - radius > back, "the player is not past the wall: {:?}", far.position);
    assert_eq!(far.mode, MorkMovementMode::FlyThrough, "the player passes through with no mode asked for");

    fly_until(client, SLOWLY_BACK, &|at| metres(at)[2] - radius < back - 0.05);
    let inside = play_and_settle(client, STILL, 4);
    assert!(overlaps_wall(&inside.position), "the player's box is not in the wall at {:?}", inside.position);

    // Asking to walk in the wall changes nothing the server tells while the player asks to move nowhere.
    let asked = client.choose_mode(MorkMovementMode::Walk);
    assert_eq!(asked.mode, MorkMovementMode::FlyThrough, "walking inside blocks waits for a clear box");
    let held = play_and_settle(client, STILL, 5);
    assert_eq!(held.mode, MorkMovementMode::FlyThrough, "the player is told fly_through while its box is in blocks");
    assert_eq!(metres(&held.position), metres(&inside.position), "the player moved with nothing asked of it");

    // Out of the wall it walks, and not before its box is clear.
    let mut walking = None;
    for _ in 0..OUT_STRIDES {
        let played = play(client, OUT, STRIDE_TICKS);
        let told = settle(client, &played);
        if overlaps_wall(&told.position) {
            assert_eq!(told.mode, MorkMovementMode::FlyThrough, "the player walks with its box in the wall");
        }
        if told.mode == MorkMovementMode::Walk {
            walking = Some(told);
            break;
        }
    }
    let walking = walking.expect("the player was told walking once out of the wall");
    assert!(!overlaps_wall(&walking.position), "the player walks in the wall at {:?}", walking.position);
    let stood = play_and_settle(client, STILL, 8);
    assert_eq!(stood.mode, MorkMovementMode::Walk, "the player walks on once out");
    assert!(stood.grounded != 0, "a walker falls to the ground");
    let y = metres(&stood.position)[1];
    assert!((y - floor_y).abs() < 1e-3, "the player stands at y {y}, off the near floor at {floor_y}");
    assert!(metres(&stood.position)[2] + radius <= front + 1e-3, "the player stands on the near side of the wall");

    let ticks = client.view().clock_tick - begun;
    println!("noclip phase: {ticks} ticks");
    assert!(ticks < NOCLIP_TICKS, "the phase took {ticks} ticks");
}

/// The player flies into the wall and leaves with its box in it, in noclip; it joins again and is seen walking, stood
/// on top of the wall's column with its box clear, where the walk would have held it fast in the wall; and it walks
/// off the wall to the near floor. The placement is the server's join; the stand itself is the core's.
fn rejoin_inside_the_wall_and_stand_on_its_column(server: &Server, client: &mut ScriptedClient, way: &Way) {
    const THROUGH: MoveInput = MoveInput { forward: 40, ..STILL };
    const OFF: MoveInput = MoveInput { forward: -64, ..STILL };
    let radius = f64::from(support::player_habitus().radius);
    let (front, back) = (way.front(), way.front() + voxel());
    let floor_y = metres(&client.player().position)[1];

    // The ceiling the flight phase left over the way comes down, so that the player can fall to the near floor.
    support::fill(server, &way.ceiling(), AIR);
    way.hold_as_the_server_has_them(server, client);

    assert_eq!(client.choose_mode(MorkMovementMode::FlyThrough).mode, MorkMovementMode::FlyThrough);
    let mut flown_in = false;
    for _ in 0..NOCLIP_TICKS {
        let shown = play(client, THROUGH, 1).remove(0).player;
        if metres(&shown.position)[2] > front + 0.05 {
            flown_in = true;
            break;
        }
    }
    assert!(flown_in, "the player flew into the wall");
    let left = play_and_settle(client, STILL, 4);
    let at = metres(&left.told_position);
    assert!(at[2] + radius > front && at[2] - radius < back, "the player is not in the wall at {at:?}");
    assert_eq!(left.mode, MorkMovementMode::FlyThrough, "the player is left in noclip");
    let column = voxel_of(&left.told_position);

    client.end_world();
    client.disconnect();
    client.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    wait_for("the seat to be free", || server.stats(), |stats| stats.seats_taken == 1);
    client.enter(server.local_addr());
    way.open_with(server, client, &WAY_SPEC);
    let stood = client.stepping();

    let top = f64::from(way.start[1] + WALL_Y.end() + 1) * voxel();
    let [x, y, z] = metres(&stood.position);
    let [stood_x, _, stood_z] = voxel_of(&stood.position);
    assert_eq!((stood_x, stood_z), (column[0], column[2]), "the player is stood on its column");
    assert!(
        (y - top).abs() < 0.01 && z + radius > front && z - radius < back,
        "the player is at {:?}, not on the wall's top at {top}",
        (x, y, z)
    );
    assert_eq!(stood.mode, MorkMovementMode::Walk, "the player re-enters walking, whatever it was left in");
    assert!(stood.grounded != 0, "the player stands on the wall");
    let rested = play_and_settle(client, STILL, 8);
    assert_eq!(metres(&rested.position), metres(&stood.position), "the player on the wall's top moved or fell");

    // It walks off the wall, and falls to the near floor.
    for _ in 0..NOCLIP_TICKS {
        let shown = play(client, OFF, 3).remove(2).player;
        if metres(&shown.position)[2] + radius < front {
            break;
        }
    }
    let landed = play_and_settle(client, STILL, 30);
    let y = metres(&landed.position)[1];
    assert!(
        landed.grounded != 0 && (y - floor_y).abs() < 1e-3,
        "the player is at y {y}, off the near floor at {floor_y}"
    );
}

/// Ticks of each walk while a stream of the server's is lost: a second's worth or less at the scenarios' rate.
const LOST_TICKS: u64 = 12;

/// The server's tick reaches the client in two datagrams, a `Tick` and the actors frame, which also carries the
/// server's word of the player: the walk goes on when either is lost, shows ahead of the word when only the actors
/// are lost and meets it again when they return, and claims nothing while both are lost, since no tick is heard.
/// The player starts at rest, ends at rest, and what is shown is then what the server says. Each loss is the
/// test hook's, on top of whatever the link loses of its own.
fn lose_each_stream_of_the_tick(client: &mut ScriptedClient, server: &Server, name: &str) {
    const BACK: MoveInput = MoveInput { forward: -127, ..STILL };
    let counts = |client: &mut ScriptedClient| client.view().prediction.counts;
    let before = counts(client);

    // No `Tick`: the actors frames carry the clock, and the walk is as on a whole link.
    client.ignore_ticks(true);
    let heard = client.view().ticks_received;
    let played = play(client, BACK, LOST_TICKS);
    let (first, last) = (metres(&played[0].player.position)[2], metres(&played[played.len() - 1].player.position)[2]);
    assert!(first - last > 0.3, "{name}: shown {} m back with no Tick", first - last);
    let back = settle(client, &played);
    assert_eq!(client.view().ticks_received, heard, "{name}: a Tick was heard while they were lost");
    assert_eq!(metres(&back.position), metres(&back.told_position), "{name}: shown is told with no Tick");
    client.ignore_ticks(false);

    // No actors: let the server's word overtake the last walked stamp so the horizon is stale, then lose actors;
    // the clock goes on and the walk is shown ahead of a word that does not come.
    let last_stamp = played.last().expect("played").walked.tick;
    client.pump_until("the server's word to pass the last walked stamp", |view| view.player.tick > last_stamp);
    client.ignore_actors(true);
    let told = client.view().player.tick;
    let played = play(client, FORWARD, LOST_TICKS);
    // Ahead in whichever way the replay of the keys goes: over a slow link the first of them is the held `BACK` still.
    let apart = played
        .iter()
        .map(|played| (metres(&played.player.position)[2] - metres(&played.player.told_position)[2]).abs())
        .fold(0.0, f64::max);
    assert!(apart > 0.05, "{name}: shown {apart} m from a word that did not come");
    assert_eq!(client.view().player.tick, told, "{name}: the server's word of the player came while actors were lost");
    client.ignore_actors(false);
    let forth = settle(client, &played);
    assert_eq!(metres(&forth.position), metres(&forth.told_position), "{name}: shown is told once actors return");

    // Neither: no tick is heard, so no input is claimed, however long the server goes on.
    client.ignore_ticks(true);
    client.ignore_actors(true);
    let frozen = client.view().clock_tick;
    // The tick last heard is claimed, so that what follows is not the attempt it gives.
    client.play(STILL);
    let ticked = server.stats().ticks;
    wait_for("the server to tick on", || server.stats().ticks, |&ticks| ticks >= ticked + LOST_TICKS);
    assert_eq!(client.view().clock_tick, frozen, "{name}: the clock moved with no tick heard");
    for _ in 0..3 {
        assert_eq!(client.play(BACK).outcome, MorkWalkOutcome::Skipped, "{name}: an input went with no tick heard");
        client.view();
    }
    client.ignore_ticks(false);
    client.ignore_actors(false);
    let played = play(client, STILL, LOST_TICKS);
    let rest = settle(client, &played);
    assert_eq!(metres(&rest.position), metres(&rest.told_position), "{name}: shown is told once both return");

    // A word that was late or lost is no hole in what was sent, and no stall of the replay: nothing was given up.
    let after = counts(client);
    let given_up = |counts: &MorkPredictionCounts| (counts.stalls, counts.holes, counts.fenced, counts.ring_overflows);
    assert_eq!(given_up(&after), given_up(&before), "{name}: {after:?}");
}

/// The mode asked for goes over the link as an input does, and the server's grant is the word the player is shown
/// in: it flies when granted, predicted ahead of the server's word, and walks down when it asks to walk.
fn fly_and_land_over_the_link(client: &mut ScriptedClient, name: &str) {
    const RISE: MoveInput = MoveInput { jump: true, ..STILL };
    let ground_y = metres(&client.player().position)[1];
    assert_eq!(client.choose_mode(MorkMovementMode::Fly).mode, MorkMovementMode::Fly, "{name}: the grant was not told");
    let played = play(client, RISE, LOST_TICKS);
    let ahead_up = most_ahead_up(&played);
    assert!(ahead_up > 0.05, "{name}: flight was shown {ahead_up} m above the server's word at most");
    let flown = settle(client, &played);
    assert!(flown.mode == MorkMovementMode::Fly && flown.grounded == 0, "{name}: the flier is {flown:?}");
    let climbed = metres(&flown.position)[1] - ground_y;
    assert!(climbed > 0.3, "{name}: the flier rose only {climbed} m");
    assert_eq!(metres(&flown.position), metres(&flown.told_position), "{name}: shown is told in flight");
    assert_eq!(client.choose_mode(MorkMovementMode::Walk).mode, MorkMovementMode::Walk, "{name}: walking was not told");
    let landed = play_and_settle(client, STILL, 4 * LOST_TICKS);
    assert!(landed.mode == MorkMovementMode::Walk && landed.grounded != 0, "{name}: the walker is {landed:?}");
    assert_eq!(metres(&landed.position), metres(&landed.told_position), "{name}: shown is told on landing");
}

/// The wall is taken down by the server while the player stands at it: on a lossless link the bulk of the wall is
/// cleared and held while a blocking pillar remains, then the pillar's two voxels are removed live so contiguous
/// `Edit` datagrams stay within the replica's edit queue and reach the replay with no stall; on a lossy link edits are
/// held before walking so dropped edit datagrams do not mask prediction. Both prove predicted movement ahead of the
/// server's word past the breached wall face, and exact settlement once the server's word covers the last input.
fn walk_through_a_wall_taken_down_while_replaying(
    client: &mut ScriptedClient,
    server: &Server,
    way: &Way,
    name: &str,
    lossless: bool,
) {
    let radius = f64::from(support::player_habitus().radius);
    let held = play(client, FORWARD, 5 * LOST_TICKS);
    let stopped = settle(client, &held);
    let at_the_wall = metres(&stopped.position)[2];
    assert!(at_the_wall <= way.front() - radius + 1e-3, "{name}: the wall did not stop the walk at z {at_the_wall}");
    assert!(at_the_wall >= way.front() - radius - 0.5, "{name}: stopped short of the wall at z {at_the_wall}");

    let (before, through) = if lossless {
        let [vx, vy, _] = way.start;
        // Two voxels tall (1.0 m > step_height) in one chunk: still blocks the player, and removing it fits
        // the replica's edit queue without triggering a burst refetch.
        let pillar = [VoxelPos::new(vx, vy, way.wall_z), VoxelPos::new(vx, vy + 1, way.wall_z)];
        let rest_of_wall: Vec<VoxelPos> = way.wall().into_iter().filter(|at| !pillar.contains(at)).collect();
        support::fill(server, &rest_of_wall, AIR);
        way.hold_as_the_server_has_them(server, client);
        let pushed = play(client, FORWARD, 2);
        let against = metres(&pushed.last().expect("pushed").player.position)[2];
        assert!(against <= way.front() - radius + 1e-3, "{name}: the pillar did not hold the player at z {against}");
        let before = client.view().prediction.counts;
        support::fill(server, &pillar, AIR);
        (before, play(client, FORWARD, LOST_TICKS))
    } else {
        let before = client.view().prediction.counts;
        let flush = 2 * u64::from(client.view().prediction.lead_ticks) + 10;
        play_and_settle(client, STILL, flush);
        support::fill(server, &way.wall(), AIR);
        way.hold_as_the_server_has_them(server, client);
        (before, play(client, FORWARD, LOST_TICKS))
    };
    let ahead_past = through
        .iter()
        .filter(|played| metres(&played.player.position)[2] > way.front())
        .map(|played| metres(&played.player.position)[2] - metres(&played.player.told_position)[2])
        .fold(f64::MIN, f64::max);
    assert!(
        ahead_past > 0.05,
        "{name}: shown {ahead_past} m ahead of the server's word past the removed wall at {}",
        way.front()
    );
    let rest = settle(client, &through);
    if lossless {
        assert_eq!(
            client.view().prediction.counts.stalls,
            before.stalls,
            "{name}: live pillar edits within the edit queue stalled replay"
        );
    }
    assert_eq!(metres(&rest.position), metres(&rest.told_position), "{name}: shown is told after the edit");
    let at = metres(&rest.position)[2];
    assert!(at > way.front(), "{name}: the player stayed at z {at}, short of the gap in the wall at {}", way.front());
}

/// Ending a world session while the shown pose is predicted ahead of authority returns `view.player.position` to
/// `told_position` even when no `Actors` frame arrives before the session reaches `Absent`.
fn end_world_returns_shown_pose_to_authority(client: &mut ScriptedClient) {
    const BACK: MoveInput = MoveInput { forward: -127, ..STILL };
    client.ignore_actors(true);
    let _ = play(client, BACK, 4);
    let ahead = client.core().view().player;
    assert!(
        (metres(&ahead.position)[2] - metres(&ahead.told_position)[2]).abs() > 0.05,
        "the walk was not shown ahead of authority before ending the world: {ahead:?}"
    );
    client.end_world();
    let ended = client.core().view().player;
    assert_eq!(
        ended.position, ended.told_position,
        "ending a world without a new actors frame must return the shown pose to authority"
    );
    client.ignore_actors(false);
}

/// The owner's `prediction-latency: rtt-100` impairment, as what each sending endpoint adds: 50 ms each way
/// (100 ms round trip) and 2% loss each way.
const IMPAIRED_NAME: &str = "rtt-100";
const IMPAIRED_ADDED_MS: u64 = 50;
const IMPAIRED_LOSS: f64 = 0.02;

#[test]
#[ignore = "see ope_0401"]
fn a_player_predicted_over_an_impaired_link_walks_to_the_wall_and_settles_where_the_server_says() {
    let name = IMPAIRED_NAME;
    let link = |seed| LinkConditions::new(Duration::from_millis(IMPAIRED_ADDED_MS), IMPAIRED_LOSS, seed);
    let server = start_server_with(TICK_HZ, link(1), |content| {
        let mut content = support::laying_desk(content);
        content.players.spawn_spacing_voxels = 4;
        content
    });
    let mut client = ScriptedClient::start(link(2));
    client.enter(server.local_addr());
    let start = client.stepping();
    let way = Way::lay_on_laying_desk(&server, &start.position, headroom() + 18);
    way.open_with(&server, &mut client, &IMPAIRED_BUILD_SPEC);

    let radius = f64::from(support::player_habitus().radius);
    let played = play(&mut client, FORWARD, 75);
    for played in &played {
        let at = metres(&played.player.position)[2];
        assert!(at <= way.front() - radius + 1e-3, "{name}: shown at z {at} past the wall's face");
    }
    let lead = most_ahead(&played);
    // Standing on, whatever was lost on the way, until the server's word covers the last input.
    let flush = 2 * u64::from(client.view().prediction.lead_ticks) + 15;
    let rest = play_and_settle(&mut client, STILL, flush);
    let walked = metres(&rest.position)[2] - metres(&start.position)[2];
    assert!(walked > 2.0, "{name}: the player walked {walked} m toward the wall");
    assert_eq!(metres(&rest.position), metres(&rest.told_position), "{name}: what is shown is what the server says");
    assert!(metres(&rest.position)[2] <= way.front() - radius + 1e-3, "{name}: the server has it past the wall");
    let view = client.view();
    let (stamps, counts) = (view.prediction, view.prediction.counts);
    println!(
        "{name}: rtt {} ms, lead {} ticks (clipped {}), shown up to {lead:.2} m ahead; {} comparable, {} corrected \
         (largest {} m, {} on the wire), {} fallbacks entered, {} jumps, {} holes, {} fenced; {counts:?}",
        stamps.rtt_ns / 1_000_000,
        stamps.lead_ticks,
        stamps.clipped,
        counts.comparable,
        counts.corrections,
        counts.distance_max,
        counts.corrections_on_wire,
        counts.fallbacks_entered,
        counts.fallback_jumps,
        counts.holes,
        counts.fenced,
    );
    assert!(lead > 0.05, "{name}: the player was shown {lead} m ahead of the server's word at most");
    assert!(stamps.lead_ticks > 1, "{name}: inputs were stamped for the next tick over a slow link");
    lose_each_stream_of_the_tick(&mut client, &server, name);
    fly_and_land_over_the_link(&mut client, name);
    walk_through_a_wall_taken_down_while_replaying(&mut client, &server, &way, name, false);
    two_players_build_over_impaired_link(&server, &mut client, &way, link, name);
    server.stop();
}

/// Session spec for the two-player predicted-building phase on the impaired server.
const IMPAIRED_BUILD_SPEC: MorkSessionSpec = MorkSessionSpec {
    resident_chunks: 27,
    spare_slots: 8,
    actors: 0,
    remote_actors: 0,
    columns: 25,
    mesh_pages: 1024,
    predicted_builds: 32,
    predicted_slots: 16,
};

fn check_drawn_impaired(client: &mut ScriptedClient, phase: &str) {
    if let Some(checks) = client.drawn_checks() {
        assert_eq!(checks.resident_source_while_writing, 0, "{phase}: meshed writing chunk from resident: {checks:?}");
        assert_eq!(checks.resident_drawn_below_landed, 0, "{phase}: drew resident below landed version: {checks:?}");
    }
}

/// Pumps until both clients reach a fresh clock tick.
fn wait_fresh_tick_pair(client1: &mut ScriptedClient, client2: &mut ScriptedClient, what: &str) {
    let (c1_clock, c2_clock) = (client1.view().clock_tick, client2.view().clock_tick);
    let guard = HangGuard::start();
    while client1.view().clock_tick <= c1_clock || client2.view().clock_tick <= c2_clock {
        guard.check(what);
        std::thread::sleep(Duration::from_millis(2)); // wall: pace
    }
}

/// Pumps until both clients reach a fresh clock tick, then sends one `STILL` build on each and asserts `Sent`.
fn play_build_pair(
    client1: &mut ScriptedClient,
    client2: &mut ScriptedClient,
    build1: Build,
    build2: Build,
    phase: &str,
) {
    wait_fresh_tick_pair(client1, client2, phase);
    check_drawn_impaired(client1, phase);
    check_drawn_impaired(client2, phase);
    let w1 = client1.play_build(STILL, build1);
    let w2 = client2.play_build(STILL, build2);
    check_drawn_impaired(client1, phase);
    check_drawn_impaired(client2, phase);
    assert_eq!((w1.outcome, w2.outcome), (MorkWalkOutcome::Sent, MorkWalkOutcome::Sent), "{phase}: not sent");
}

/// Sends `STILL` ticks until the server reports the player grounded and at rest after the first
/// `STILL` tick is applied, then settles through the last tick.
fn stop_and_settle(client: &mut ScriptedClient) -> MorkPlayer {
    let guard = HangGuard::start();
    let mut first_seq = None;
    loop {
        let heard = client.view().clock_tick;
        client.pump_until("next clock tick to stop", |v| v.clock_tick > heard);
        let walked = client.play(STILL);
        assert_eq!(walked.outcome, MorkWalkOutcome::Sent, "stop tick was not sent");
        let first = *first_seq.get_or_insert(walked.seq);
        let player = client.player();
        if player.applied_seq >= first && player.grounded != 0 && player.velocity.iter().all(|v| v.abs() < 1e-3) {
            return settle(client, &[Played { walked, player }]);
        }
        guard.check("player to stop and settle");
    }
}
/// Aims from `client`'s eye at a face of `against` to produce a `Build::Place` at `at`.
fn aim_place(client: &mut ScriptedClient, at: VoxelPos, against: VoxelPos, block: MorkBlockId) -> Option<Build> {
    let habitus = support::player_habitus();
    let feet = client.core().view().player.position;
    let eye = feet.moved([0.0, habitus.eye_height, 0.0]).expect("eye in world");
    // Aim 1 mm inside the shared face between `against` and `at`.
    let dir_face = [
        f32::from((at.x - against.x).signum() as i8) * 0.249,
        f32::from((at.y - against.y).signum() as i8) * 0.249,
        f32::from((at.z - against.z).signum() as i8) * 0.249,
    ];
    let target_pt =
        MorkPosition::of_voxel_centre([against.x, against.y, against.z]).moved(dir_face).expect("face point in world");
    let aim = client.aim(eye.to(&target_pt))?;
    if aim.before == Some(at) { Some(Build::Place { at, block, look: aim.look }) } else { None }
}

/// Aims from `client`'s eye at the top face of `at` to produce a `Build::Break` at `at`.
fn aim_break(client: &mut ScriptedClient, at: VoxelPos) -> Option<Build> {
    let habitus = support::player_habitus();
    let feet = client.core().view().player.position;
    let eye = feet.moved([0.0, habitus.eye_height, 0.0]).expect("eye in world");
    // Aim 1 mm below the 0.5 m voxel's +y top face (+0.25 m) so rays from eye height enter `at` through its top face.
    let target_pt = MorkPosition::of_voxel_centre([at.x, at.y, at.z]).moved([0.0, 0.249, 0.0]).expect("in world");
    let aim = client.aim(eye.to(&target_pt))?;
    if aim.hit == at { Some(Build::Break { at, look: aim.look }) } else { None }
}

fn settle_impaired_chunks(
    server: &Server,
    c1: &mut ScriptedClient,
    c2: &mut ScriptedClient,
    chunks: &[ChunkPos],
    what: &str,
) {
    let guard = HangGuard::start();
    loop {
        let mut ready = true;
        for c in [&mut *c1, &mut *c2] {
            let view = c.view();
            let settled = view.settled != 0 && view.prediction.pending_builds == 0;
            check_drawn_impaired(c, what);
            if !settled || !chunks.iter().all(|&pos| c.held(pos).is_some() && c.mesh_version(pos).is_some()) {
                ready = false;
            }
        }
        if ready {
            let truth = support::read_together(chunks, |&pos| (pos, server.chunk_state(pos)));
            let mut all_ok = true;
            for c in [&mut *c1, &mut *c2] {
                let view = c.view();
                let settled = view.settled != 0 && view.prediction.pending_builds == 0;
                check_drawn_impaired(c, what);
                let chunks_match = truth.iter().all(|&(pos, state)| {
                    c.held(pos) == Some((state, state.hash)) && c.mesh_version(pos) == Some(state.version)
                });
                if !settled || !chunks_match {
                    all_ok = false;
                }
            }
            if all_ok {
                break;
            }
        }
        guard.check(what);
        std::thread::sleep(Duration::from_millis(2)); // wall: pace
    }
}

/// Sends `build` now, without pumping, and says how the client judged it: the counters it moved, or `None` when it
/// abstained. On a lossy link a part of the told window may be missing, and a build sent then is rightly left
/// unjudged for that cause alone (`unjudged_full_frame`, the set incomplete at the send). It abstains exactly then:
/// any other abstention, an abstention with a complete set, or a judgement with an incomplete one is a failure.
fn send_build(client: &mut ScriptedClient, build: Build, what: &str) -> Option<MorkBuildCounts> {
    let complete = client.told_complete();
    let before = client.core().view().prediction.builds;
    let walked = client.play_build(STILL, build);
    check_drawn_impaired(client, what);
    assert_eq!(walked.outcome, MorkWalkOutcome::Sent, "{what}: the build was not sent");
    let moved = client.core().view().prediction.builds.since(&before);
    let others = moved.unjudged() - moved.unjudged_full_frame;
    assert_eq!(others, 0, "{what}: a build went unjudged for a cause other than a missing part: {moved:?}");
    // Both ways: a build is left unjudged for a missing part exactly when the told set was incomplete at the send.
    assert_eq!(
        moved.unjudged_full_frame,
        u64::from(!complete),
        "{what}: the build's judgement must abstain exactly when the told set is incomplete (complete: {complete}): \
         {moved:?}"
    );
    complete.then_some(moved)
}

/// Sends `build` of the client's own box, a place the server denies, on fresh ticks of a complete told set until the
/// client judges one. Returns the builds sent.
fn place_until_judged(client: &mut ScriptedClient, build: Build) -> u64 {
    const ATTEMPTS: u64 = 8;
    for sent in 1..=ATTEMPTS {
        client.pump_until_told_complete();
        let heard = client.view().clock_tick;
        client.pump_until("next clock tick for impaired build", |v| v.clock_tick > heard);
        if send_build(client, build, "own-box place").is_some() {
            return sent;
        }
    }
    ATTEMPTS
}

/// Pillar jump on `client`: own-box `Denied(Occupied)` check while standing, then jump until clear,
/// place under oneself (`Judgement::Landed`), and chain-place on top of the predicted pillar block.
/// Returns the number of builds sent (retrying if takeoff packet loss rolls back the pillar block).
fn impaired_pillar_jump(client: &mut ScriptedClient, placed: MorkBlockId, name: &str) -> u64 {
    const MAX_ATTEMPTS: usize = 6;
    let [vx, vy, vz] = voxel_of(&client.player().told_position);
    let floor_voxel = VoxelPos::new(vx, vy - 1, vz);
    let feet_voxel = VoxelPos::new(vx, vy, vz);
    let mut sent = 0u64;

    let before_occ = client.view().prediction.builds.judged_denied[Denied::Occupied.index()];
    let down_aim = client.aim([0.0, -1.0, 0.0]).expect("aims straight down at floor under own feet");
    assert_eq!(down_aim.hit, floor_voxel, "{name}: straight-down aim hits floor under feet");
    assert_eq!(down_aim.before, None, "{name}: aim_from filters own-box voxel while standing");
    sent += place_until_judged(client, Build::Place { at: feet_voxel, block: placed, look: down_aim.look });
    let after_builds = client.view().prediction.builds;
    assert_eq!(
        after_builds.judged_denied[Denied::Occupied.index()],
        before_occ + 1,
        "{name}: placing inside own box must be predicted Denied(Occupied); builds={after_builds:?}"
    );

    let mut chained = false;
    for _attempt in 0..MAX_ATTEMPTS {
        chained = pillar_attempt(client, placed, name, &mut sent);
        if chained {
            break;
        }
        // A jump the link spoiled: settle where the server says, and jump again from there.
        stop_and_settle(client);
    }
    assert!(chained, "{name}: pillar jump + chain place did not succeed within {MAX_ATTEMPTS} attempts");
    sent
}

/// One jump of a pillar from where `client` stands: place under oneself, then chain-place on the predicted block.
/// True if both were judged `Landed`; false if the link spoiled the jump, by a takeoff loss that rolled the pillar
/// block back or by a part of the told window missing at a send, where prediction must abstain. Adds the builds
/// sent to `sent`.
fn pillar_attempt(client: &mut ScriptedClient, placed: MorkBlockId, name: &str, sent: &mut u64) -> bool {
    let [vx, vy, vz] = voxel_of(&client.player().told_position);
    let floor_voxel = VoxelPos::new(vx, vy - 1, vz);
    let feet_voxel = VoxelPos::new(vx, vy, vz);
    let chain_voxel = VoxelPos::new(vx, vy + 1, vz);
    let clear_y = f64::from(vy + 1) * voxel() + 0.05;
    let chain_clear_y = f64::from(vy + 2) * voxel() + 0.05;
    let jump_in = MoveInput { jump: true, ..STILL };
    // An earlier build still awaiting its answer could later pass for the base build's: start with none pending.
    client.pump_until("no build pending before a pillar attempt", |v| v.prediction.pending_builds == 0);
    // Wait for each fresh clock tick before inspecting predicted height and placing, so no
    // server rebase can arrive between the height check and `play_build`'s pre-step judgement.
    let mut placed_base = false;
    let mut base_before = MorkBuildCounts::default();
    for _ in 0..20 {
        let heard = client.view().clock_tick;
        client.pump_until("pillar jump tick", |v| v.clock_tick > heard);
        check_drawn_impaired(client, "pillar jump");
        if metres(&client.core().view().player.position)[1] >= clear_y {
            let air_aim = client.aim([0.0, -1.0, 0.0]).expect("aims straight down at floor while airborne");
            assert_eq!(air_aim.before, Some(feet_voxel), "{name}: airborne straight-down aim hits floor under feet");
            *sent += 1;
            base_before = client.core().view().prediction.builds;
            let Some(judged) =
                send_build(client, Build::Place { at: feet_voxel, block: placed, look: air_aim.look }, "pillar place")
            else {
                return false;
            };
            assert_eq!(judged.judged_landed, 1, "{name}: airborne pillar place under oneself must be predicted Landed");
            placed_base = true;
            break;
        }
        let _ = client.play(jump_in);
        check_drawn_impaired(client, "pillar jump");
    }
    assert!(placed_base, "{name}: pillar jump never cleared own feet voxel");

    for _ in 0..30 {
        let heard = client.view().clock_tick;
        client.pump_until("pillar chain jump tick", |v| v.clock_tick > heard);
        check_drawn_impaired(client, "pillar chain jump");
        if metres(&client.core().view().player.position)[1] >= chain_clear_y {
            let down = client.aim([0.0, -1.0, 0.0]).expect("aims straight down while airborne");
            if down.hit != feet_voxel {
                // Takeoff packet loss rolled `feet_voxel` back to AIR during the jump: the base build, judged
                // `Landed`, must have been answered as not landed (denied, unstored, dropped or refused) or
                // rolled back since, or a vanished pillar is a prediction defect.
                let since = client.core().view().prediction.builds.since(&base_before);
                let answered_not_landed = since.outcomes_denied_total()
                    + since.outcomes_unstored
                    + since.outcomes_dropped
                    + since.outcomes_refused;
                assert!(
                    since.rollbacks > 0 || answered_not_landed > 0,
                    "{name}: the predicted pillar vanished with the base build neither answered as not landed nor \
                     rolled back: {since:?}"
                );
                assert_eq!(
                    down.hit, floor_voxel,
                    "{name}: expected takeoff-loss rollback to expose floor {floor_voxel:?}, got {:?}",
                    down.hit
                );
                return false;
            }
            let chain_place = aim_place(client, chain_voxel, feet_voxel, placed)
                .expect("airborne chain aim hits predicted pillar block's visible +y face");
            *sent += 1;
            let Some(judged) = send_build(client, chain_place, "pillar chain place") else { return false };
            assert_eq!(judged.judged_landed, 1, "{name}: chain place on predicted pillar must be predicted Landed");
            return true;
        }
        let _ = client.play(jump_in);
        check_drawn_impaired(client, "pillar chain jump");
    }
    panic!("{name}: pillar jump never cleared chain voxel above feet");
}

/// Both clients contest one shared voxel outside each other's grown box, then settle all chunks.
fn impaired_contested_place(
    server: &Server,
    client1: &mut ScriptedClient,
    client2: &mut ScriptedClient,
    chunks: &[ChunkPos],
    placed: MorkBlockId,
    name: &str,
) {
    // Cover rtt-100's prediction lead, RTT, and a lost Actors datagram so neither client goes Unjudged(Crowded).
    let max_lead = client1.view().prediction.lead_ticks.max(client2.view().prediction.lead_ticks);
    let stale_ticks = f32::from(u16::try_from(max_lead).expect("lead ticks fit u16")) + 7.0;
    let player_habitus = *support::shared().actors().habitus_table().player();
    let tick_hz = client1.view().server_tick_hz;
    let margin = player_habitus.highest_speed() * stale_ticks * mork_core::movement::step_seconds(tick_hz);
    let p1 = client1.player().told_position;
    let p2 = client2.player().told_position;
    let [bx1, by1, bz1] = voxel_of(&p1);
    let [bx2, by2, bz2] = voxel_of(&p2);
    let (bx, by, bz) = (i32::midpoint(bx1, bx2), by1.min(by2), i32::midpoint(bz1, bz2));
    let mut contested: Option<(Build, Build)> = None;
    'search: for dz in -10..=10_i32 {
        for dx in -10..=10_i32 {
            for dy in -2..=2_i32 {
                let at = VoxelPos::new(bx + dx, by + dy, bz + dz);
                if mork_core::build::stands_within(&player_habitus, &p1, at, margin)
                    || mork_core::build::stands_within(&player_habitus, &p2, at, margin)
                {
                    continue;
                }
                let against = VoxelPos::new(at.x, at.y - 1, at.z);
                if let (Some(b1), Some(b2)) =
                    (aim_place(client1, at, against, placed), aim_place(client2, at, against, placed))
                {
                    contested = Some((b1, b2));
                    break 'search;
                }
            }
        }
    }
    let (b1, b2) = contested.expect("found shared contested voxel outside both grown boxes");
    // A part of the told window lost on the link leaves a build unjudged until the window is past it: wait, guarded,
    // for fresh ticks of both with both sets complete, as the last pump left them.
    let guard = HangGuard::start();
    loop {
        wait_fresh_tick_pair(client1, client2, "both impaired clients to reach a fresh clock tick for contested place");
        if client1.told_complete() && client2.told_complete() {
            break;
        }
        guard.check("both impaired clients to hold a complete told set for contested place");
        std::thread::sleep(Duration::from_millis(2)); // wall: pace
    }
    // Nothing pumps from here to the sends: the counters are read from the core as the sends leave them.
    let before_contested = server.stats();
    let b1_before = client1.core().view().prediction.builds;
    let b2_before = client2.core().view().prediction.builds;
    let w1 = client1.play_build(STILL, b1);
    let w2 = client2.play_build(STILL, b2);
    assert_eq!((w1.outcome, w2.outcome), (MorkWalkOutcome::Sent, MorkWalkOutcome::Sent));
    let d1 = client1.core().view().prediction.builds.since(&b1_before);
    let d2 = client2.core().view().prediction.builds.since(&b2_before);
    assert_eq!(
        (d1.judged_landed, d2.judged_landed),
        (1, 1),
        "{name}: both clients must predict Landed on the contested voxel; c1={d1:?}, c2={d2:?}"
    );

    settle_impaired_chunks(
        server,
        client1,
        client2,
        chunks,
        "both impaired clients settle after building and contested place",
    );

    let after_contested = server.stats();
    let contested_applied = after_contested.edits_applied - before_contested.edits_applied;
    let contested_taken =
        after_contested.builds_denied[Denied::Taken.index()] - before_contested.builds_denied[Denied::Taken.index()];
    assert!(contested_applied <= 1, "{name}: at most one contested place can land, got {contested_applied}");
    if contested_applied + (after_contested.builds_ignored() - before_contested.builds_ignored()) == 2 {
        assert_eq!((contested_applied, contested_taken), (1, 1), "{name}: both reached server -> 1 landed, 1 Taken");
    }
}

/// Second client joins the same impaired server for a predicted-building phase: both clients break
/// and place, make a pillar jump (own-box Occupied check, jump + place under oneself, chain resting
/// on the predicted pillar), and contest one shared voxel; both then settle to the server's chunks
/// with zero pending entries and zero shown slots left.
fn two_players_build_over_impaired_link(
    server: &Server,
    client1: &mut ScriptedClient,
    way: &Way,
    link: impl Fn(u64) -> Option<LinkConditions>,
    name: &str,
) {
    let placed = support::placed_block();
    let p1_rest = stop_and_settle(client1);
    let [x1, y1, z1] = voxel_of(&p1_rest.told_position);
    let floor_y = y1 - 1;
    // Restore the floor strip cleared when `way.wall()` (WALL_Y = -2..=6) was taken down, and
    // level only the unedited columns outside `way` on the laying desk.
    let [way_x, _, _] = way.start;
    let wall_floor: Vec<VoxelPos> = WALL_X.map(|dx| VoxelPos::new(way_x + dx, floor_y, way.wall_z)).collect();
    support::lay(server, &wall_floor, support::rock());
    let unedited: Vec<(i32, i32)> = (x1 - 12..=x1 + 12)
        .flat_map(|x| (z1 - 18..=z1 + 12).map(move |z| (x, z)))
        .filter(|&(x, z)| !way.contains_column(x, z))
        .collect();
    support::lay_level_columns(server, &unedited, floor_y, headroom() + 18);

    let mut client2 = ScriptedClient::start(link(3));
    client2.enter(server.local_addr());
    let _p2_start = client2.stepping();

    let mid = VoxelPos::new(x1, floor_y + 1, z1).chunk();
    let chunks: Vec<ChunkPos> = (-1..=1)
        .flat_map(|dx| {
            (-1..=1).flat_map(move |dy| (-1..=1).map(move |dz| ChunkPos::new(mid.x + dx, mid.y + dy, mid.z + dz)))
        })
        .collect();
    client1.look_from(mid, MorkViewDistance::cube(1));
    client2.begin_world(&IMPAIRED_BUILD_SPEC);
    client2.look_from(mid, MorkViewDistance::cube(1));
    settle_impaired_chunks(
        server,
        client1,
        &mut client2,
        &chunks,
        "both impaired clients hold and mesh the building arena",
    );

    let z1_m = metres(&client1.player().told_position)[2];
    let guard = HangGuard::start();
    while z1_m - metres(&client2.player().position)[2] > 3.2 {
        let heard = client2.view().clock_tick;
        client2.pump_until("client2 approach tick", |v| v.clock_tick > heard);
        let _ = client2.play(FORWARD);
        guard.check("client2 to walk near client1");
    }
    stop_and_settle(&mut client2);

    let start_stats = server.stats();
    let before1 = client1.view().prediction.builds;
    let before2 = client2.view().prediction.builds;

    let mut breaks_sent = [0u64; 2];
    let mut expected_sent = [0u64; 2];
    let seats = [(voxel_of(&client1.player().told_position), -3), (voxel_of(&client2.player().told_position), 3)];
    let brk1 = aim_break(client1, VoxelPos::new(seats[0].0[0] + seats[0].1, seats[0].0[1] - 1, seats[0].0[2] + 2))
        .expect("impaired building seat 0 aims at floor voxel top face for Break");
    let brk2 = aim_break(&mut client2, VoxelPos::new(seats[1].0[0] + seats[1].1, seats[1].0[1] - 1, seats[1].0[2] + 2))
        .expect("impaired building seat 1 aims at floor voxel top face for Break");
    play_build_pair(client1, &mut client2, brk1, brk2, "paired standing break");
    breaks_sent[0] += 1;
    breaks_sent[1] += 1;
    expected_sent[0] += 1;
    expected_sent[1] += 1;
    // Place back-to-front on paired ticks so the closer predicted block never occludes the farther floor face.
    for dz in [4, 3] {
        let base1 = VoxelPos::new(seats[0].0[0] + seats[0].1, seats[0].0[1] - 1, seats[0].0[2] + dz);
        let plc1 = aim_place(client1, VoxelPos::new(base1.x, seats[0].0[1], base1.z), base1, placed)
            .expect("impaired building seat 0 aims at floor voxel top face for Place");
        let base2 = VoxelPos::new(seats[1].0[0] + seats[1].1, seats[1].0[1] - 1, seats[1].0[2] + dz);
        let plc2 = aim_place(&mut client2, VoxelPos::new(base2.x, seats[1].0[1], base2.z), base2, placed)
            .expect("impaired building seat 1 aims at floor voxel top face for Place");
        play_build_pair(client1, &mut client2, plc1, plc2, "paired standing place");
        expected_sent[0] += 1;
        expected_sent[1] += 1;
    }

    settle_impaired_chunks(
        server,
        client1,
        &mut client2,
        &chunks,
        "settle standing break and place builds before contested place",
    );
    impaired_contested_place(server, client1, &mut client2, &chunks, placed, name);
    expected_sent[0] += 1;
    expected_sent[1] += 1;
    expected_sent[0] += impaired_pillar_jump(client1, placed, name);
    settle_impaired_chunks(
        server,
        client1,
        &mut client2,
        &chunks,
        "both impaired clients settle after pillar jump and chain place",
    );

    verify_impaired_builds(
        &start_stats,
        &server.stats(),
        [client1, &mut client2],
        [&before1, &before2],
        breaks_sent,
        expected_sent,
        name,
    );
}

fn verify_impaired_builds(
    start_stats: &mork_server::stats::ServerStats,
    end_stats: &mork_server::stats::ServerStats,
    clients: [&mut ScriptedClient; 2],
    before: [&mork_core::predict::MorkBuildCounts; 2],
    breaks_sent: [u64; 2],
    expected_sent: [u64; 2],
    name: &str,
) {
    let server_applied = end_stats.edits_applied - start_stats.edits_applied;
    let server_ignored = end_stats.builds_ignored() - start_stats.builds_ignored();
    let (mut total_landed_heard, mut total_rollbacks) = (0u64, 0u64);
    for (seat, (client, before)) in clients.into_iter().zip(before).enumerate() {
        let view = client.view();
        assert_eq!(view.prediction.pending_builds, 0, "{name} seat {seat}: no pending build left");
        let delta = view.prediction.builds.since(before);
        assert_eq!(delta.outcomes_heard() + delta.missed, delta.sent, "{name} seat {seat}: {delta:?}");
        assert_eq!(
            delta.sent, expected_sent[seat],
            "{name} seat {seat}: expected {} builds sent (breaks {}); {delta:?}",
            expected_sent[seat], breaks_sent[seat]
        );
        assert!(breaks_sent[seat] >= 1, "{name} seat {seat}: must send at least one Break");
        assert!(delta.judged_landed >= 1, "{name} seat {seat}: {delta:?}");
        let mispredicted_denied: u64 = delta.mispredicted_denied.iter().sum();
        assert!(
            delta.rollbacks >= mispredicted_denied,
            "{name} seat {seat}: rollbacks ({}) < mispredicted_denied ({mispredicted_denied}): {delta:?}",
            delta.rollbacks
        );
        let non_landed_outcomes = delta.outcomes_denied.iter().sum::<u64>()
            + delta.outcomes_unstored
            + delta.outcomes_dropped
            + delta.outcomes_refused;
        assert!(
            delta.rollbacks <= delta.judged_landed && delta.rollbacks <= non_landed_outcomes,
            "{name} seat {seat}: rollbacks ({}) exceed judged_landed ({}) or non-landed ({non_landed_outcomes}): {delta:?}",
            delta.rollbacks,
            delta.judged_landed
        );
        total_landed_heard += delta.outcomes_landed;
        total_rollbacks += delta.rollbacks;
        check_drawn_impaired(client, "impaired build end");
        let checks = client.drawn_checks().expect("session open");
        assert_eq!(checks.shown_slots_in_use, 0, "{name} seat {seat}: no shown slot left: {checks:?}");
        assert!(checks.shown_slots_high_water >= 1, "{name} seat {seat}: used at least one shown slot: {checks:?}");
        println!(
            "{name} build seat {seat}: sent {} (breaks {}), judged_landed {}, outcomes_landed {}, rollbacks {}, \
             missed {}, overlays {}, remeshes {}, slots_peak {}, waits {} (max {} us)",
            delta.sent,
            breaks_sent[seat],
            delta.judged_landed,
            delta.outcomes_landed,
            delta.rollbacks,
            delta.missed,
            delta.overlay_jobs,
            delta.shown_remeshes,
            delta.shown_slots_high_water,
            delta.shown_slot_waits,
            delta.shown_slot_wait_ns_max / 1_000,
        );
    }
    assert!(total_landed_heard <= server_applied, "{name}: heard landed <= server applied");
    assert!(total_rollbacks <= server_ignored, "{name}: rollbacks <= server ignored");
}

/// One voxel, half a metre, which is under the content's step height: a slab laid just ahead on flat ground,
/// climbed by walking without jumping, as a phase of `a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall`.
fn a_player_walks_up_a_ledge_of_a_voxel_and_stands_on_it(server: &Server, client: &mut ScriptedClient) {
    /// How far the ledge reaches ahead of its face, in voxels, and how many each side of the player's column it spans.
    const LEDGE_DEPTH: i32 = 10;
    const LEDGE_SIDE: i32 = 1;
    /// Ticks enough to reach the face and climb on, and not to walk off the far end.
    const WALKING_TICKS: u64 = 24;
    let stop = client.walk(STILL);
    client.pump_until("walker at rest before ledge", |view| {
        view.player.applied_seq >= stop
            && view.player.grounded != 0
            && view.player.velocity.iter().all(|s| s.abs() < 1e-3)
    });
    let start = client.player();

    let [vx, vy, vz] = voxel_of(&start.position);
    let face = vz + 2;
    support::level(
        server,
        vx - LEDGE_SIDE - 1..=vx + LEDGE_SIDE + 1,
        vz - 1..=face + LEDGE_DEPTH + 1,
        vy - 1,
        headroom(),
    );
    let ledge: Vec<VoxelPos> = (vx - LEDGE_SIDE..=vx + LEDGE_SIDE)
        .flat_map(|x| (face..face + LEDGE_DEPTH).map(move |z| VoxelPos::new(x, vy, z)))
        .collect();
    support::fill(server, &ledge, support::lamp());

    hold(client, FORWARD, WALKING_TICKS);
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
}

/// Over the wire, a late input is applied at a server tick past the one last heard and counted, and
/// one past the lead window is refused and counted; the exact next-tick boundary is guarded in
/// `server/src/sim.rs#a_late_input_applies_at_the_next_tick_and_one_too_far_ahead_is_refused`.
fn a_late_input_is_applied_and_counted_and_one_too_far_ahead_is_refused(server: &Server, client: &mut ScriptedClient) {
    let welcome = client.view().player_actor;
    let lead = u64::from(client.view().input_lead_ticks);
    assert!(lead > 0 && welcome < 16, "the welcome says which actor is the player's and how far ahead inputs may go");

    let late_before = server.stats().inputs_late;
    let heard = client.view().last_server_tick;
    let late = client.send_input(1, FORWARD);
    client.pump_until("the late input to be applied", |view| view.player.applied_seq == late);
    let player = client.player();
    assert!(
        player.applied_tick > heard,
        "an input stamped for tick 1 was applied at {}, not after tick {heard}",
        player.applied_tick
    );
    assert!(server.stats().inputs_late > late_before, "the server did not count the late input");

    let refused_before = server.stats().inputs_refused;
    let heard = client.view().last_server_tick;
    let too_far = client.send_input(heard + lead + 100, FORWARD);
    client.pump_until("the refusal", |view| view.player.refused_seq == too_far);
    assert!(server.stats().inputs_refused > refused_before, "the server did not count the refused input");
    assert_ne!(client.player().applied_seq, too_far, "an input past the lead window was applied");
}

/// Where the other player is, in metres from this one, once the actors' view has eased onto it.
fn other_offset(client: &mut ScriptedClient) -> Option<[f32; 3]> {
    match client.others()[..] {
        [] => None,
        [offset] => Some(offset),
        ref more => panic!("one other player, not {}", more.len()),
    }
}

/// A phase of the determinism scenario, whose server grants no devtools: a ladder laid against a wall by server
/// edits, which a player walks up to, grabs by an input that carries the grab, climbs by holding forward, and lets
/// go of by an input that carries the let-go: the actions travel the wire as part of the inputs, and the server
/// steps them as the core does.
fn a_player_climbs_a_laid_ladder_over_the_wire_with_its_actions_sent_as_inputs(
    server: &Server,
    client: &mut ScriptedClient,
) {
    /// How far the wall is ahead of the player's voxel, in voxels; the run stands in the voxel before it.
    const WALL_AHEAD: i32 = 3;
    const RUN_HEIGHT: i32 = 6;
    const GRAB: MoveInput = MoveInput { action: Action::Grab, grabbing: true, ..STILL };
    const CLIMB: MoveInput = MoveInput { forward: 127, grabbing: true, ..STILL };
    const LET_GO: MoveInput = MoveInput { action: Action::LetGo, ..STILL };
    let stop = client.stepping();
    let [vx, vy, vz] = voxel_of(&stop.position);
    let wall_z = vz + WALL_AHEAD;
    support::level(server, vx - 3..=vx + 3, vz - 1..=wall_z + 3, vy - 1, headroom() + RUN_HEIGHT);
    let wall: Vec<VoxelPos> =
        (vx - 2..=vx + 2).flat_map(|x| (vy..vy + RUN_HEIGHT + 2).map(move |y| VoxelPos::new(x, y, wall_z))).collect();
    support::fill(server, &wall, support::lamp());
    let run: Vec<VoxelPos> = (vy..vy + RUN_HEIGHT).map(|y| VoxelPos::new(vx, y, wall_z - 1)).collect();
    support::fill(server, &run, support::ladder());

    // Walks into the wall, which stops it at the foot of the run, then takes hold.
    let at_the_wall = play_and_settle_over_the_wire(client, FORWARD, 24);
    let foot = metres(&at_the_wall.position)[1];
    let grabbed = client.walk(GRAB);
    client.pump_until("the grab to be applied", |view| view.player.applied_seq >= grabbed);
    assert_eq!(client.player().mode, MorkMovementMode::Climb, "the grab the input carried took the ladder");

    hold(client, CLIMB, 20);
    let climbed = client.player();
    assert_eq!(climbed.mode, MorkMovementMode::Climb);
    let risen = metres(&climbed.position)[1] - foot;
    assert!(risen > 1.0, "the player climbed {risen} m");

    let let_go = client.walk(LET_GO);
    client.pump_until("the let-go to be applied", |view| view.player.applied_seq >= let_go);
    assert_eq!(client.player().mode, MorkMovementMode::Walk, "the let-go the input carried released the ladder");
    hold(client, STILL, 30);
    let landed = client.player();
    assert!(landed.grounded != 0 && metres(&landed.position)[1] < foot + risen, "the player fell back down");
    assert_eq!(server.stats().inputs_refused, 0);
}

/// Sends `input` for each of the next `ticks` ticks, then waits for the server to have applied them all; the
/// player after.
fn play_and_settle_over_the_wire(client: &mut ScriptedClient, input: MoveInput, ticks: u64) -> MorkPlayer {
    let mut last = 0;
    for _ in 0..ticks {
        let heard = client.view().last_server_tick;
        client.pump_until("the next tick", |view| view.last_server_tick > heard);
        last = client.walk(input);
    }
    client.pump_until("the walk to be applied", |view| view.player.applied_seq >= last);
    client.player()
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
    // These clients hold no world: nothing is predicted over, so the inputs they stamped themselves wait in no ring.
    for client in &mut clients {
        assert_eq!(client.view().prediction.pending, 0, "an input sent with no world held waits for a replay");
    }
    let stats = server.stats();
    assert_eq!((stats.inputs_late, stats.inputs_refused), (0, 0), "an input missed its tick or was sent too early");
    let walked = metres(&rests[0].position)[2] - start;
    assert!(walked > 2.0, "the players walked {walked} m");
    for rest in &rests[1..] {
        assert_eq!(rest.position, rests[0].position, "a seat ended elsewhere than the first");
    }
    assert!(rests.iter().all(|rest| rest.mode == MorkMovementMode::Walk), "a seat denied flight flew");
    a_player_climbs_a_laid_ladder_over_the_wire_with_its_actions_sent_as_inputs(&server, &mut clients[0]);
    server.stop();
}
