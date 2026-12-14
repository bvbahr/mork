//! Players walking the shared world: scripted clients against a real server over real QUIC on
//! loopback. The walls, ledges and falls of the step itself are the core's own tests, on worlds made
//! to measure; these hold that a join, a stamped input, the server's world and another client's view
//! of it add up to a player that walks.

use crate::support::Server;
use crate::support::{self, ScriptedClient, start_server, start_server_with, wait_for};
use mork_capi::state::{MorkPlayer, MorkWalkOutcome, MorkWalked};
use mork_core::actors::position::MorkPosition;
use mork_core::content::DevtoolsGrant;
use mork_core::movement::{MOVEMENT_MODES, MorkModeAdmission, MorkMovementMode, MoveInput};
use mork_core::net::LinkConditions;
use mork_core::predict::MorkPredictionCounts;
use mork_core::session::MorkSessionSpec;
use mork_core::world::block::AIR;
use mork_core::world::coords::{CHUNK_EDGE_METRES, VOXEL_METRES};
use mork_core::world::{ChunkPos, VoxelPos};
use std::time::Duration;

const TICK_HZ: u32 = 30;
/// The wall's extent around the player's voxel: across, and from below the feet to above the head.
const WALL_X: std::ops::RangeInclusive<i32> = -3..=3;
const WALL_Y: std::ops::RangeInclusive<i32> = -2..=6;
const FORWARD: MoveInput = MoveInput { forward: 127, strafe: 0, yaw: 0, pitch: 0, jump: false, descend: false };
const STILL: MoveInput = MoveInput { forward: 0, ..FORWARD };
const SPEC: MorkSessionSpec =
    MorkSessionSpec { resident_chunks: 4, spare_slots: 2, actors: 4, columns: 9, mesh_pages: 64, predicted_builds: 0 };
/// The session of a player that walks the wall's way ahead of the server's word: room for the chunks it walks in.
const WAY_SPEC: MorkSessionSpec = MorkSessionSpec {
    resident_chunks: 16,
    spare_slots: 4,
    actors: 0,
    columns: 25,
    mesh_pages: 256,
    predicted_builds: 0,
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

    /// The voxels of the wall across the way.
    fn wall(&self) -> Vec<VoxelPos> {
        let [vx, vy, _] = self.start;
        WALL_X.flat_map(|x| WALL_Y.map(move |y| VoxelPos::new(vx + x, vy + y, self.wall_z))).collect()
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

    /// Has the client hold the chunks of the way, as the server has them now, which a walk is predicted over.
    fn open(&self, server: &Server, client: &mut ScriptedClient) {
        self.open_with(server, client, &WAY_SPEC);
    }

    /// Like `open`, with an explicit session spec (e.g. with actor slots when actors are loaded).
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
    way.open_with(&server, &mut client, &MorkSessionSpec { actors: 4, ..WAY_SPEC });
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
    lose_each_stream_of_the_tick(&mut client, &server, "whole link");
    walk_through_a_wall_taken_down_while_replaying(&mut client, &server, &way, "whole link", true);
    end_world_returns_shown_pose_to_authority(&mut client);
    a_player_walks_up_a_ledge_of_a_voxel_and_stands_on_it(&server, &mut client);
    an_input_that_comes_late_is_applied_at_the_next_tick_and_one_too_far_ahead_is_refused(&server, &mut client);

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
    let admitted = [MorkModeAdmission::Admitted; MOVEMENT_MODES];
    assert_eq!(client.view().mode_admissions, admitted, "the welcome admits every mode to the base's player");

    // The cleared room's top layer, over the way the player walked: some way above its head. The client holds it
    // before it flies, as it holds the ground, for the flight it shows ahead of the server's word.
    let ([vx, vy, vz], wall_z) = (way.start, way.wall_z);
    let ceiling_y = vy + headroom() - 1;
    let ceiling: Vec<VoxelPos> =
        WALL_X.flat_map(|x| (vz - 1..wall_z).map(move |z| VoxelPos::new(vx + x, ceiling_y, z))).collect();
    support::fill(server, &ceiling, support::lamp());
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

/// Ticks of each walk while a stream of the server's is lost: a second's worth or less at the scenarios' rate.
const LOST_TICKS: u64 = 12;

/// Starts ignoring `Actors` datagrams only once the predictor holds a live replay cursor. A preceding `settle` stops
/// sending inputs; if the `Actors` frame for that walk's last tick is lost on a lossy link, `settle` ends on a later
/// tick (`Why::Overtaken`), which clears the cursor so `extend` has nothing to step from while actors are ignored.
/// Balanced fallback counts mean a live cursor only while the session's first publication was predicted, so the
/// helper is for walks before any placement reset or `end_world`.
fn ignore_actors_with_cursor(client: &mut ScriptedClient, name: &str) -> u64 {
    wait_for(
        &format!("{name}: a live replay cursor before actors are ignored"),
        || {
            let stamp = play(client, STILL, 1)[0].walked.tick;
            let before_tick = client.core().view().player.tick;
            client.pump_until("an actors frame to rebase onto", |view| view.player.tick > before_tick);
            client.ignore_actors(true);
            let view = client.view();
            let counts = view.prediction.counts;
            let ready = view.player.tick <= stamp && counts.fallbacks_entered == counts.fallbacks_exited;
            if !ready {
                client.ignore_actors(false);
            }
            ready
        },
        |&seeded| seeded,
    );
    client.core().view().player.tick
}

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

    // No actors: the clock goes on and the walk is shown ahead of a word that does not come.
    let told = ignore_actors_with_cursor(client, name);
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
    let _ = ignore_actors_with_cursor(client, "whole link");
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
fn a_player_predicted_over_an_impaired_link_walks_to_the_wall_and_settles_where_the_server_says() {
    let name = IMPAIRED_NAME;
    let link = |seed| LinkConditions::new(Duration::from_millis(IMPAIRED_ADDED_MS), IMPAIRED_LOSS, seed);
    let server = start_server(TICK_HZ, link(1));
    let mut client = ScriptedClient::start(link(2));
    client.enter(server.local_addr());
    let start = client.stepping();
    let way = Way::lay(&server, &start.position);
    way.open(&server, &mut client);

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
    server.stop();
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

fn an_input_that_comes_late_is_applied_at_the_next_tick_and_one_too_far_ahead_is_refused(
    server: &Server,
    client: &mut ScriptedClient,
) {
    let welcome = client.view().player_actor;
    let lead = u64::from(client.view().input_lead_ticks);
    assert!(lead > 0 && welcome < 16, "the welcome says which actor is the player's and how far ahead inputs may go");

    let late_before = server.stats().inputs_late;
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
    server.stop();
}
