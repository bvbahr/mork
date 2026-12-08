//! A player drawn as the doll, watched by a second client: a scripted walker stands, walks, runs, jumps,
//! strafes and backs away against a real server, and the watcher's core derives the walker's doll from the
//! snapshots it hears, as the C client draws it. Its own binary, because every scenario here runs on the
//! test set with its player drawn as the doll (content/sets/test-doll.jsonnet), and a process runs on one
//! content set.

mod support;

use std::f64::consts::{PI, TAU};

use mork_core::actors::compose::{ActorInput, DollInput, FigureInput};
use mork_core::actors::motion::Support;
use mork_core::movement::MoveInput;
use mork_core::session::MorkSessionSpec;
use mork_core::world::VoxelPos;
use mork_core::world::coords::VOXEL_METRES;
use mork_server::Server;
use support::{ScriptedClient, start_server, wait_for};

const TICK_HZ: u32 = 30;
const SPEC: MorkSessionSpec =
    MorkSessionSpec { resident_chunks: 4, spare_slots: 2, actors: 4, columns: 9, mesh_pages: 64 };
const STILL: MoveInput = MoveInput { forward: 0, strafe: 0, yaw: 0, jump: false };
/// A walk: under a third of the habitus's 5 m/s, about the doll's walk gait's 1.5 m/s.
const WALK: MoveInput = MoveInput { forward: 38, ..STILL };
const RUN: MoveInput = MoveInput { forward: 127, ..STILL };
const JUMP: MoveInput = MoveInput { jump: true, ..WALK };
const STRAFE: MoveInput = MoveInput { strafe: 38, ..STILL };
const BACK: MoveInput = MoveInput { forward: -38, ..STILL };

fn join(server: &Server) -> ScriptedClient {
    let mut client = ScriptedClient::start(None);
    client.enter(server.local_addr());
    client.load_actors();
    client.begin_world(&SPEC);
    client.pump_until("the player to land", |view| view.player.tick > 0 && view.player.grounded != 0);
    client
}

/// The walker's figure as the watcher composes it, one frame of the watcher's actors on.
fn watched(watcher: &mut ScriptedClient) -> Option<(ActorInput, DollInput)> {
    match &watcher.others_inputs()[..] {
        [] => None,
        [input] => match &input.figure {
            FigureInput::Doll(doll) => Some((input.clone(), doll.clone())),
            FigureInput::Mob(_) => panic!("the walker is drawn as the doll"),
        },
        more => panic!("one other player, not {}", more.len()),
    }
}

/// The walker sends `input` for each of the next `ticks` ticks, and the watcher draws a frame after each.
fn drive(
    walker: &mut ScriptedClient,
    watcher: &mut ScriptedClient,
    input: MoveInput,
    ticks: u64,
) -> Vec<(ActorInput, DollInput)> {
    (0..ticks)
        .map(|_| {
            let heard = walker.view().last_server_tick;
            walker.pump_until("the next tick", |view| view.last_server_tick > heard);
            walker.walk(input);
            watcher.pump_until("the watcher to hear the tick", |view| view.last_server_tick > heard);
            watched(watcher).expect("the walker is in view")
        })
        .collect()
}

/// The walker's speed as `input` drives it on flat ground, in metres a second.
fn speed_of(input: MoveInput) -> f64 {
    let habitus = support::player_habitus();
    f64::from(habitus.walk_speed) * f64::from(input.forward).hypot(f64::from(input.strafe)) / 127.0
}

/// The last half of `seen`, where the walker has reached its speed and the watcher's picture caught up.
fn settled(seen: &[(ActorInput, DollInput)]) -> &[(ActorInput, DollInput)] {
    &seen[seen.len() / 2..]
}

/// A floor under the walker's feet along its way, so that it walks, runs and lands on level ground: across from
/// `ACROSS` voxels of its own column, and ahead `AHEAD`. The test world's terrain falls away ahead of the seat,
/// and a doll stepping down a slope would be off the ground as often as on it.
const ACROSS: std::ops::RangeInclusive<i32> = -2..=5;
const AHEAD: std::ops::RangeInclusive<i32> = -6..=28;
/// Edits in flight at once: the desk takes many a tick, and one caller waits a tick for each.
const EDITORS: usize = 8;

fn lay_floor(server: &Server, walker: &mut ScriptedClient) {
    let feet = walker.player().position.moved([0.0, -VOXEL_METRES / 2.0, 0.0]).expect("a short move");
    let [x, y, z] = feet.voxel();
    let floor: Vec<VoxelPos> =
        ACROSS.flat_map(|across| AHEAD.map(move |ahead| VoxelPos::new(x + across, y, z + ahead))).collect();
    std::thread::scope(|scope| {
        for part in floor.chunks(floor.len().div_ceil(EDITORS)) {
            scope.spawn(move || {
                for &at in part {
                    let _ = server.edit(at, support::rock()).expect("the edit is allowed");
                }
            });
        }
    });
}

#[test]
#[allow(clippy::float_cmp)] // a held phase and a full fade are exact, not near
fn a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_and_back() {
    support::choose_content("test-doll");
    let server = start_server(TICK_HZ, None);
    let mut walker = join(&server);
    let mut watcher = join(&server);
    lay_floor(&server, &mut walker);
    wait_for("the watcher to see the walker", || watched(&mut watcher), Option::is_some);

    // Idle: standing, its phase still, on the ground pose.
    let idle = drive(&mut walker, &mut watcher, STILL, 20);
    for (input, doll) in settled(&idle) {
        assert_eq!(input.speed, 0.0, "the walker stands: {input:?}");
        assert_eq!((doll.support, doll.airborne, doll.lower_body_turn), (Support::Grounded, 0.0, 0.0), "{doll:?}");
    }
    let phase = settled(&idle)[0].0.gait_phase;
    assert!(settled(&idle).iter().all(|(input, _)| input.gait_phase == phase), "an idle doll keeps its phase");

    // Walk, then run: the speed the server moves the walker at, the phase going round with the distance on the
    // ground. The test world is not flat, so a step down may take the walker off the ground for a moment.
    let gait = |walker: &mut ScriptedClient, watcher: &mut ScriptedClient, name: &str, input: MoveInput| {
        let seen = drive(walker, watcher, input, 30);
        let settled = settled(&seen);
        for (input_seen, doll) in settled {
            assert!((input_seen.speed - speed_of(input)).abs() < 1e-3, "{name}: {input_seen:?}");
            assert!(doll.lower_body_turn.abs() < 1e-9, "{name} goes the way it faces: {doll:?}");
        }
        let grounded: Vec<f64> = settled
            .windows(2)
            .filter(|pair| pair.iter().all(|(_, doll)| doll.support == Support::Grounded))
            .map(|pair| (pair[1].0.gait_phase - pair[0].0.gait_phase).rem_euclid(TAU))
            .collect();
        assert!(grounded.len() * 2 > settled.len(), "{name} is mostly on the ground");
        assert!(grounded.iter().all(|&step| step > 0.0 && step < PI), "{name}: the phase goes round: {grounded:?}");
        seen
    };
    let walk = gait(&mut walker, &mut watcher, "walk", WALK);

    // A jump from the walk: off the ground the phase holds and the pose fades to the airborne one; it rises,
    // falls and lands, and the fade goes back.
    let mut jump = drive(&mut walker, &mut watcher, JUMP, 1);
    jump.extend(drive(&mut walker, &mut watcher, WALK, 45));
    let rising = jump.iter().position(|(_, doll)| doll.support == Support::Rising).expect("the doll rises");
    let falling =
        rising + jump[rising..].iter().position(|(_, doll)| doll.support == Support::Falling).expect("the doll falls");
    let landed = falling
        + jump[falling..].iter().position(|(_, doll)| doll.support == Support::Grounded).expect("the doll lands");
    let air = &jump[rising..landed];
    assert!(air.iter().all(|(input, _)| input.gait_phase == air[0].0.gait_phase), "the phase holds in the air");
    assert!(air.iter().any(|(_, doll)| doll.airborne == 1.0), "the pose fades fully to the airborne one");
    let (input, doll) = &air[air.len() / 2];
    println!("in the air: speed {:.3} phase {:.3} {doll:?}", input.speed, input.gait_phase);
    assert!(jump[landed].1.airborne > 0.0, "the fade back starts on landing");
    assert!(jump[landed..].iter().any(|(_, doll)| doll.airborne == 0.0), "the walk's pose comes back");

    let run = gait(&mut walker, &mut watcher, "run", RUN);

    // A step sideways turns the legs toward it, as far as the figure lets them.
    let strafe = drive(&mut walker, &mut watcher, STRAFE, 30);
    let (_, strafing) = settled(&strafe).last().expect("seen");
    assert!(strafing.lower_body_turn > 0.5, "the legs turn toward travel to the right: {strafing:?}");

    // Backing away plays the gait backwards with the legs back under the facing.
    let back = drive(&mut walker, &mut watcher, BACK, 30);
    let settled = settled(&back);
    let phases: Vec<f64> = settled.iter().map(|(input, _)| input.gait_phase).collect();
    let backwards = phases.windows(2).filter(|pair| (pair[1] - pair[0]).rem_euclid(TAU) > 3.0).count();
    assert!(backwards * 2 > phases.len(), "the phase runs backwards: {phases:?}");
    assert!(settled.last().expect("seen").1.lower_body_turn.abs() < 1e-6, "{:?}", settled.last());

    // Every stage, as the evidence reads it.
    let stages =
        [("idle", &idle), ("walk", &walk), ("jump", &jump), ("run", &run), ("strafe", &strafe), ("back", &back)];
    for (stage, seen) in stages {
        let (input, doll) = seen.last().expect("seen");
        println!("{stage}: speed {:.3} phase {:.3} {doll:?}", input.speed, input.gait_phase);
    }
    server.stop();
}
