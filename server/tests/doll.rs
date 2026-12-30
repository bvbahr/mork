//! A player drawn as the doll, watched by a second client: a scripted walker stands, walks, runs, jumps,
//! strafes, backs away and looks up and down against a real server, and the watcher's core derives the
//! walker's doll from the snapshots it hears, as the C client draws it; standing, the walker is drawn with its
//! soles on the floor the server stands it on, as tall as the box it moves as. A builder places and breaks
//! before two watchers, who each see its strike start on the tick its edit lands, alike; a break the rules deny,
//! which the watchers never see, the builder's own strike plays from the click and cuts short as the server's word
//! comes back, while its builds that took effect play on. Its own binary, because every
//! scenario here runs on the test set with its player drawn as the doll (content/sets/test-doll.content.ts), and a
//! process runs on one content set.

mod support;

use std::f64::consts::{PI, TAU};

use mork_core::actors::compose::{Action, CommonInput, DollInput, FigureInput};
use mork_core::actors::motion::Support;
use mork_core::actors::position::MorkPosition;
use mork_core::build::{Build, BuildKind, Denied};
use mork_core::movement::{MAX_PITCH, MoveInput, pitch_radians};
use mork_core::session::MorkSessionSpec;
use mork_core::world::VoxelPos;
use mork_core::world::block::AIR;
use mork_core::world::coords::{ChunkPos, VOXEL_METRES};
use support::Server;
use support::{ScriptedClient, start_server_with, wait_for};

const TICK_HZ: u32 = 30;
const SPEC: MorkSessionSpec = MorkSessionSpec {
    squares: 0,
    square_buildings: 0,
    square_doors: 0,
    resident_chunks: 4,
    spare_slots: 2,
    actors: 0,
    remote_actors: 4,
    columns: 9,
    mesh_pages: 64,
    predicted_builds: 0,
    predicted_slots: 0,
};
const STILL: MoveInput =
    MoveInput { forward: 0, strafe: 0, yaw: 0, pitch: 0, jump: false, descend: false, ..MoveInput::neutral() };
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
    client.stepping();
    client
}

/// What the watcher composes the walker's figure from, one frame of the watcher's actors on.
type Seen = (CommonInput, DollInput);

fn watched(watcher: &mut ScriptedClient) -> Option<Seen> {
    match &watcher.others_inputs()[..] {
        [] => None,
        [input] => match &input.figure {
            FigureInput::Doll(doll) => Some((input.common, doll.clone())),
            FigureInput::Mob(_) => panic!("the walker is drawn as the doll"),
        },
        more => panic!("one other player, not {}", more.len()),
    }
}

/// A frame of the actors, as `ScriptedClient::others_inputs` steps it.
const FRAME_SECONDS: f32 = 1.0 / 60.0;

/// A strike a watcher draws the actor `builder` play: what the build did and the tick it took effect, from the age
/// the snapshot told it at, played on for the one frame since; `None` while its doll strikes nothing.
fn strike_seen(watcher: &mut ScriptedClient, builder: u32) -> Option<(BuildKind, u64)> {
    let (inputs, told) = watcher.others_inputs_told();
    let input = inputs.iter().find(|input| input.common.id == Some(builder)).expect("the builder is in view");
    let FigureInput::Doll(doll) = &input.figure else { panic!("the builder is drawn as the doll") };
    let Action { kind, seconds, .. } = doll.action?;
    let age = (seconds - f64::from(FRAME_SECONDS)) * f64::from(TICK_HZ);
    assert!((age - age.round()).abs() < 1e-6, "a whole age of ticks, played on a frame: {seconds} s");
    // A whole number of ticks, as the snapshot told it.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some((kind, told - age.round() as u64))
}

/// The builder makes `build`, and each watcher draws a frame a tick until it has seen the strike and seen it end:
/// the strikes each saw, frame by frame, and the tick the build took effect, as the builder was told.
fn strike(
    builder: &mut ScriptedClient,
    watchers: &mut [&mut ScriptedClient; 2],
    build: Build,
) -> ([Vec<(BuildKind, u64)>; 2], u64) {
    let seq = builder.build(build);
    let actor = builder.view().player_actor;
    let mut seen = [Vec::new(), Vec::new()];
    let mut over = [false; 2];
    for _ in 0..TICK_HZ * 2 {
        let heard = builder.view().last_server_tick;
        builder.pump_until("the next tick", |view| view.last_server_tick > heard);
        for ((watcher, seen), over) in watchers.iter_mut().zip(&mut seen).zip(&mut over) {
            // A snapshot told since the last frame, not only a tick's datagram, so that each frame is one on from a
            // telling.
            let told = watcher.player().tick;
            watcher.pump_until("the watcher to hear the next snapshot", |view| view.player.tick > told.max(heard));
            let strike = strike_seen(watcher, actor);
            *over = strike.is_none() && !seen.is_empty();
            seen.extend(strike);
        }
        if over.iter().all(|&over| over) {
            break;
        }
    }
    builder.pump_until("the build's input to be applied", |view| view.player.applied_seq >= seq);
    (seen, builder.view().player.applied_tick)
}

/// What the builder's own doll plays of its build.
fn own_strike(builder: &mut ScriptedClient) -> Option<Action> {
    match builder.own_input().figure {
        FigureInput::Doll(doll) => doll.action,
        FigureInput::Mob(_) => panic!("the builder is drawn as the doll"),
    }
}

/// Two watchers see a place and a break start on the tick the edit lands, alike, and see nothing of a denied break
/// while the builder's own strike plays from the click and cuts short. Runs as a phase of
/// `a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch` on its shared server and floor.
fn two_watchers_see_a_place_and_a_break_start_on_the_tick_the_edit_lands_and_alike(
    server: &Server,
    builder: &mut ScriptedClient,
    left: &mut ScriptedClient,
) {
    let mut right = join(server);
    for watcher in [&mut *left, &mut right] {
        wait_for("the watcher to see the others", || watcher.others_inputs().len(), |seen| *seen == 2);
    }
    // The builder aims, as a client does, in the chunks it holds: the one it stands in and those above and below.
    let [x, y, z] = builder.player().position.chunk;
    let around = [ChunkPos::new(x, y + 1, z), ChunkPos::new(x, y, z), ChunkPos::new(x, y - 1, z)];
    for pos in around {
        builder.want(pos);
    }
    let edited = around.map(|pos| server.chunk_state(pos));
    wait_for(
        "the builder to hold its floor",
        || {
            builder.view();
            around.map(|pos| builder.held(pos).map(|(state, _)| state))
        },
        |held| held.iter().zip(&edited).all(|(held, edited)| held.as_ref() == Some(edited)),
    );
    let placing =
        builder.aim([0.0, -1.0, 0.6]).and_then(|aim| aim.placing(support::rock())).expect("aimed at the floor");
    let breaking = Build::Break { at: placing.at(), look: placing.look() };
    let mut watchers = [left, &mut right];
    for (build, kind) in [(placing, BuildKind::Place), (breaking, BuildKind::Break)] {
        let ([left_seen, right_seen], applied) = strike(builder, &mut watchers, build);
        println!("{kind:?} applied at tick {applied}: left saw {left_seen:?}, right saw {right_seen:?}");
        // Alike: each draws, in every frame it strikes, the one strike of the build, from the tick it landed; how
        // many frames each draws is the watcher's own pace.
        for seen in [&left_seen, &right_seen] {
            assert!(!seen.is_empty(), "each watcher sees the {kind:?}");
            assert!(seen.iter().all(|&strike| strike == (kind, applied)), "from the edit's tick: {seen:?}");
        }
        let own = own_strike(builder).expect("the builder's own strike plays from its click");
        assert_eq!((own.kind, own.cut), (kind, None), "a build that took effect plays on");
        let edited = server.chunk_state(build.at().chunk());
        wait_for(
            "the builder to hold its edit",
            || {
                builder.view();
                builder.held(build.at().chunk()).map(|(state, _)| state)
            },
            |held| held.as_ref() == Some(&edited),
        );
    }
    // The voxel is broken now, so breaking it again is denied: the builder swings at the click, and cuts the swing
    // short once the server's Builds outcome comes back, as its watchers see none.
    let seq = builder.build(breaking);
    assert_eq!(own_strike(builder).map(|own| own.cut), Some(None), "it swings at the click");
    let own = wait_for(
        "the denied build's outcome to cut the own strike",
        || {
            builder.view();
            match builder.own_input_now().figure {
                FigureInput::Doll(doll) => doll.action,
                FigureInput::Mob(_) => panic!("the builder is drawn as the doll"),
            }
        },
        |own| own.is_some_and(|action| action.cut.is_some()),
    )
    .expect("still fading out");
    assert_eq!(own.kind, BuildKind::Break);
    builder.pump_until("the denied build's input to be applied", |view| view.player.applied_seq >= seq);
    let applied = builder.view().player.applied_tick;
    for watcher in watchers {
        watcher.pump_until("the watcher to hear the denial's tick", |view| view.player.tick > applied);
        assert_eq!(strike_seen(watcher, builder.view().player_actor), None, "no watcher sees the denied break");
    }
    let stats = server.stats();
    assert_eq!((stats.breaks_applied, stats.placings_applied), (1, 1), "the two builds were applied");
    assert_eq!(stats.denied_for(Denied::Empty), 1, "the third was denied");
}

/// The walker sends `input` for each of the next `ticks` ticks, and the watcher draws a frame after each.
fn drive(walker: &mut ScriptedClient, watcher: &mut ScriptedClient, input: MoveInput, ticks: u64) -> Vec<Seen> {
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
fn settled(seen: &[Seen]) -> &[Seen] {
    &seen[seen.len() / 2..]
}

/// A level floor under the walker's feet along its way, with room above it, so that it walks, runs and lands
/// on the ground every frame: across from `ACROSS` voxels of its own column, ahead `AHEAD`, and `HEADROOM`
/// voxels clear above. The test world's terrain falls away ahead of the seat, and a doll stepping down a slope
/// is off the ground as often as on it.
const ACROSS: std::ops::RangeInclusive<i32> = -2..=5;
const AHEAD: std::ops::RangeInclusive<i32> = -6..=28;
const HEADROOM: std::ops::RangeInclusive<i32> = 1..=4;

/// Lays the floor, on a server started on the laying desk (`support::laying_desk`); the top face of the
/// floor voxel under the walker, where it stands.
fn lay_floor(server: &Server, walker: &mut ScriptedClient) -> MorkPosition {
    let feet = walker.player().position.moved([0.0, -VOXEL_METRES / 2.0, 0.0]).expect("a short move");
    let [x, y, z] = feet.voxel();
    let layer = |up: i32| -> Vec<VoxelPos> {
        ACROSS.flat_map(|across| AHEAD.map(move |ahead| VoxelPos::new(x + across, y + up, z + ahead))).collect()
    };
    support::lay(server, &layer(0), support::rock());
    support::lay(server, &HEADROOM.flat_map(layer).collect::<Vec<_>>(), AIR);
    MorkPosition::of_voxel_centre([x, y, z]).moved([0.0, VOXEL_METRES / 2.0, 0.0]).expect("a short move")
}

/// How far the drawn doll's soles may lie from the floor the server stands the player on: the idle's base frame
/// stands the doll on its soles (core/src/actors/doll.rs, `Doll::standing_eye_height`), and movement keeps the
/// box a millimetre's skin off the face it rests on (core/src/movement.rs, `SKIN`).
const SOLE_SLACK_METRES: f32 = 0.01;
/// How far the drawn doll's height may lie from the box the player moves as. The doll stands 1.83 m, its crown
/// 3 cm above the 1.8 m box, which the owner kept, accepting the doll's head through a ceiling it brushes
/// (slice/avatar DESIGN section 4).
const HEIGHT_SLACK_METRES: f32 = 0.05;

/// Standing on the laid floor after `STILL`, the drawn doll's soles sit on the floor and its height matches
/// the player's collision box. Runs as a phase of
/// `a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch`.
fn a_watcher_draws_the_standing_walkers_doll_on_its_floor_as_tall_as_its_box(
    walker: &mut ScriptedClient,
    watcher: &mut ScriptedClient,
    floor: MorkPosition,
) {
    // The drawn walker eases toward where the server has it; it is measured once it is there.
    wait_for(
        "the watcher to draw the walker where the server has it",
        || {
            let told = watcher.player().position.to(&walker.player().position);
            let drawn = watcher.others()[0];
            (0..3).map(|axis| (drawn[axis] - told[axis]).abs()).fold(0.0, f32::max)
        },
        |gap| *gap < 1e-4,
    );
    let ground = watcher.player().position.to(&floor)[1];
    let [[soles, crown]] = watcher.others_heights()[..] else { panic!("one other player") };
    let (height, box_height) = (crown - soles, support::player_habitus().height);
    println!("soles {:.4} m off the floor; the doll {height:.4} m tall, its box {box_height} m", soles - ground);
    assert!((soles - ground).abs() <= SOLE_SLACK_METRES, "the soles stand on the floor: {soles} against {ground}");
    assert!(
        (height - box_height).abs() <= HEIGHT_SLACK_METRES,
        "the doll is as tall as the box it moves as: {height} m against {box_height} m"
    );
}

#[test]
#[ignore = "see ope_0401"]
#[allow(clippy::float_cmp)] // a held phase and a full fade are exact, not near
fn a_watcher_derives_the_walkers_doll_through_idle_walk_run_jump_back_and_its_pitch() {
    support::choose_content("test-doll");
    let server = start_server_with(TICK_HZ, None, support::laying_desk);
    let mut walker = join(&server);
    let mut watcher = join(&server);
    let floor = lay_floor(&server, &mut walker);
    wait_for("the watcher to see the walker", || watched(&mut watcher), Option::is_some);

    // Idle: standing, its phase still, on the ground pose, with soles on the floor and box height.
    let idle = drive(&mut walker, &mut watcher, STILL, 20);
    for (input, doll) in settled(&idle) {
        assert_eq!(input.speed, 0.0, "the walker stands: {input:?}");
        assert_eq!((doll.support, doll.airborne, doll.lower_body_turn), (Support::Grounded, 0.0, 0.0), "{doll:?}");
    }
    let phase = settled(&idle)[0].1.gait_phase;
    assert!(settled(&idle).iter().all(|(_, doll)| doll.gait_phase == phase), "an idle doll keeps its phase");
    a_watcher_draws_the_standing_walkers_doll_on_its_floor_as_tall_as_its_box(&mut walker, &mut watcher, floor);

    // Walk, then run, on the laid floor: the speed the server moves the walker at, on the ground every frame,
    // the phase going round with the distance.
    let gait = |walker: &mut ScriptedClient, watcher: &mut ScriptedClient, name: &str, input: MoveInput| {
        let seen = drive(walker, watcher, input, 30);
        let settled = settled(&seen);
        for (input_seen, doll) in settled {
            assert!((input_seen.speed - speed_of(input)).abs() < 1e-3, "{name}: {input_seen:?}");
            assert_eq!(doll.support, Support::Grounded, "{name} on the floor: {doll:?}");
            assert!(doll.lower_body_turn.abs() < 1e-9, "{name} goes the way it faces: {doll:?}");
        }
        let steps: Vec<f64> =
            settled.windows(2).map(|pair| (pair[1].1.gait_phase - pair[0].1.gait_phase).rem_euclid(TAU)).collect();
        assert!(steps.iter().all(|&step| step > 0.0 && step < PI), "{name}: the phase goes round: {steps:?}");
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
    assert!(air.iter().all(|(_, doll)| doll.gait_phase == air[0].1.gait_phase), "the phase holds in the air");
    assert!(air.iter().any(|(_, doll)| doll.airborne == 1.0), "the pose fades fully to the airborne one");
    let (input, doll) = &air[air.len() / 2];
    println!("in the air: speed {:.3} {doll:?}", input.speed);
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
    let phases: Vec<f64> = settled.iter().map(|(_, doll)| doll.gait_phase).collect();
    let steps: Vec<f64> = phases.windows(2).map(|pair| (pair[1] - pair[0]).rem_euclid(TAU)).collect();
    assert!(steps.iter().all(|&step| step > PI), "the phase runs backwards: {phases:?}");
    assert!(settled.last().expect("seen").1.lower_body_turn.abs() < 1e-6, "{:?}", settled.last());

    // Standing, it looks up, level and down: the watcher's doll takes each pitch the server carries.
    let mut pitched = Vec::new();
    for pitch in [MAX_PITCH / 4, 0, -MAX_PITCH / 4] {
        let seen = drive(&mut walker, &mut watcher, MoveInput { pitch, ..STILL }, 10);
        let (_, doll) = seen.last().expect("seen");
        assert_eq!(doll.pitch, f64::from(pitch_radians(pitch)), "the walker looks {pitch}: {doll:?}");
        pitched.extend(seen);
    }

    // Every stage, as the evidence reads it.
    let stages = [
        ("idle", &idle),
        ("walk", &walk),
        ("jump", &jump),
        ("run", &run),
        ("strafe", &strafe),
        ("back", &back),
        ("pitch", &pitched),
    ];
    for (stage, seen) in stages {
        let (input, doll) = seen.last().expect("seen");
        println!("{stage}: speed {:.3} {doll:?}", input.speed);
    }
    two_watchers_see_a_place_and_a_break_start_on_the_tick_the_edit_lands_and_alike(&server, &mut walker, &mut watcher);
    server.stop();
}
