//! A ladder a pursuer cannot climb (slice/ladder, step 10): a body class with no climbing part never takes a ladder,
//! so a player who climbs one and walks off along the storey above is out of the pursuer's reach, and it forgets them
//! as it does any target it can neither see nor hear, after exactly the ticks its content has it remember. Nothing
//! follows the player up: the course asks of the hunt only what it asks for a target behind a wall.
//!
//! The course, in voxel offsets from the arena's centre (x east, z south, the floor at y = 0): a wall at z = 1 behind
//! a ladder two wide (x 0 and 1, at z = 0) rising `STOREY` voxels, and a floor one voxel thick at the run's top layer
//! across the three rows z = -2 to 0 and west from the ladder past what any sense of the pursuer reaches, with a two
//! by two hatch for the run to come up through. A partition keeps the pursuer on the ladder's side of the storey
//! below. The player stands on the run's middle line at the foot and the pursuer six metres out in front of it.
//!
//! The player is driven by their inputs, as a client's are: walks into the wall, grabs, holds forward up the run, then
//! walks west along the wall's row until it is far enough, and stands. The pursuer's senses are what they are in the
//! content, so the course derives how far "far enough" is from them, and how long the pursuer remembers from its hunt.
use mork_core::content::NoiseContent;
use mork_core::movement::{Action, MorkMovementMode, MoveInput, duration_ticks};
use mork_core::world::block::{AIR, MorkBlockId};
use mork_core::world::coords::VOXEL_METRES;

use super::hearing::send;
use super::pursuit::{NAVIGATOR, QUICK, face, standing_voxel};
use super::tests::*;
use super::*;
use crate::block::{test_block as block, test_shared};

/// The ladder's columns of x and the row of z its run stands in, against the wall at the row after.
const RUN_X: [i32; 2] = [0, 1];
const RUN_Z: i32 = 0;
/// The ladder's height in voxels, which is the storey's: the upper floor is its top layer, and the clearance under
/// it is a body's height and more.
const STOREY: i32 = 8;
/// The floor above, in rows of z, the hatch's two rows being the last two.
const FLOOR_Z: std::ops::RangeInclusive<i32> = -2..=0;
/// Air over the upper floor, in voxels, and how much the wall rises above it.
const HEADROOM: i32 = 4;
const WALL_ABOVE: i32 = 2;
/// The column of x, across the arena's floor and up to the upper floor, that keeps the pursuer on the ladder's side
/// of the storey, so that what it stands on is the course's and not the terrain past the arena's floor, and the
/// floor's half width in voxels.
const PARTITION: i32 = -4;
const ARENA: i32 = 16;
/// How far south of the foot the pursuer starts, in voxels, and the ticks the player spends walking into the wall.
const PURSUER_AT: i32 = -12;
const APPROACH_TICKS: u64 = 12;
/// Voxels the player walks past the farthest a sense of the pursuer reaches, and the floor runs beyond that.
const BEYOND: i32 = 4;
/// The most ticks the climb takes, which a ladder that does not take the player never ends within.
const CLIMB_LIMIT: u64 = 120;
/// The most ticks the walk along the upper floor takes.
const WALK_LIMIT: u64 = 200;
/// Ticks the course runs on after the target is forgotten, in which the pursuer is to have none again.
const AFTERWARDS: u64 = 15;

/// A key held on the run, which is forward the way up, and the grab that takes it.
const GRAB: MoveInput = MoveInput { action: Action::Grab, grabbing: true, ..MoveInput::neutral() };
const CLIMBING: MoveInput = MoveInput { forward: 127, grabbing: true, ..MoveInput::neutral() };
/// Facing west, a quarter turn from +z the other way from east.
const FACING_WEST: u16 = 3 << 14;

/// `count` voxels in metres.
fn voxels(count: i32) -> f32 {
    f32::from(i16::try_from(count).expect("a few voxels")) * VOXEL_METRES
}

/// The farthest, in voxels, the pursuer's sight or hearing of the player's steps reaches.
fn senses_reach(arena: &Arena, kind: u8) -> i32 {
    let options = &arena.shared.options;
    let sight = options.sight_table.spec(kind).expect("the kind sees").ranges.full_m();
    let NoiseContent { step_radius_m, land_radius_m, build_radius_m, .. } =
        options.hearing_table.noise().expect("the players make noises");
    let loudest = step_radius_m.max(land_radius_m).max(build_radius_m);
    let hearing = options.hearing_table.of(kind).expect("the kind hears").range_scale * loudest;
    let metres = sight.max(hearing);
    #[allow(clippy::cast_possible_truncation, reason = "a reach of a few dozen voxels at most")]
    let reach = (metres / VOXEL_METRES).ceil() as i32;
    reach
}

/// The block of the test pack's ladder that faces +z, towards the wall.
fn ladder() -> MorkBlockId {
    test_shared().blocks().facing_id("mork.test:ladder", 0).expect("the test pack has a ladder")
}

/// Lays the wall, the run and the upper floor, which runs `west` voxels from the ladder.
fn lay(arena: &mut Arena, west: i32) {
    let (cx, cz) = arena.centre;
    let mut edit = |at: [i32; 3], block: MorkBlockId| {
        let at = VoxelPos::new(cx + at[0], arena.floor_y + at[1], cz + at[2]);
        arena.sim.edit(at, block, &arena.shared).expect("the course lies in resident chunks");
    };
    for x in -2..=RUN_X[1] + 3 {
        for y in 1..=STOREY + WALL_ABOVE {
            edit([x, y, RUN_Z + 1], block("stone"));
        }
    }
    for z in -ARENA..=ARENA {
        for y in 1..STOREY {
            edit([PARTITION, y, z], block("stone"));
        }
    }
    for x in -west..=RUN_X[1] {
        for z in FLOOR_Z {
            for y in STOREY..=STOREY + HEADROOM {
                let hatch = RUN_X.contains(&x) && z >= RUN_Z - 1;
                let layer = if y == STOREY && !hatch { block("stone") } else { AIR };
                edit([x, y, z], layer);
            }
        }
    }
    for x in RUN_X {
        for y in 1..=STOREY {
            edit([x, y, RUN_Z], ladder());
        }
    }
}

/// What the course saw of the pursuer, tick by tick, and of the player.
#[derive(Debug, Default)]
struct Account {
    /// The highest the player's feet got in a tick of the climb above the floor, in metres.
    climbed_to: f32,
    /// Whether the player's state was Climb in some tick.
    climbed: bool,
    /// The ticks the pursuer's senses gave it the player (seen or heard) while the player was on the run.
    sensed_climbing: u64,
    /// The last tick its senses gave it the player, which is the hunt's own count of unseen ticks starting, and the
    /// first tick after it that the pursuer held no target.
    last_sensed: Option<u64>,
    forgot: Option<u64>,
    /// How many ticks of what its senses gave the hunt the course has read.
    given: usize,
    /// How far, horizontally, the pursuer was from the foot when it began and at its nearest, in metres.
    started_at: f32,
    nearest: f32,
    /// Whether the pursuer was ever in the climbing mode, and the highest its feet got above the floor, in metres.
    pursuer_climbed: bool,
    pursuer_highest: f32,
}

#[test]
fn a_pursuer_whose_class_has_no_climbing_part_does_not_follow_a_player_up_a_ladder_and_forgets_them() {
    let mut arena = Arena::open_with(|options| options.content.world.nav_work_per_tick = Some(QUICK));
    // The player stands on the run's middle line, between its two columns, a body's width from the wall.
    let middle = f32::midpoint(voxels(RUN_X[0]), voxels(RUN_X[1]));
    let player = arena.add_player(0, middle, voxels(RUN_Z - 1));
    arena.settle();
    let mob = arena.add_mob(NAVIGATOR, middle, voxels(PURSUER_AT));
    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    let player_kind = arena.sim.actors.get(player).expect("player").kind;
    let habitus_table = arena.shared.options.habitus_table;
    assert!(habitus_table.of(kind).expect("habitus").climbing().is_none(), "the pursuer's class cannot climb");
    assert!(habitus_table.of(player_kind).expect("habitus").climbing().is_some(), "the player's class can");

    let away = senses_reach(&arena, kind) + BEYOND;
    lay(&mut arena, away + 2);
    let place = standing_voxel(&arena, [0, 1, RUN_Z - 1]);
    face(&mut arena, mob, &place);
    let floor = arena.sim.actors.get(mob).expect("mob").state.position;
    arena.sim.watch_senses(mob, None);
    let remembers = duration_ticks(
        arena.shared.options.hunt_table.of(kind).expect("it hunts").give_up_s,
        arena.shared.options.content.tick_hz,
    );

    let to_foot = floor.to(&place);
    let mut account = Account { started_at: to_foot[0].hypot(to_foot[2]), nearest: f32::MAX, ..Account::default() };
    let observe = |arena: &Arena, account: &mut Account| {
        let body = &arena.sim.actors.get(player).expect("player").state;
        let pursuer = &arena.sim.actors.get(mob).expect("mob").state;
        account.climbed |= body.mode == MorkMovementMode::Climb;
        if body.mode == MorkMovementMode::Climb {
            account.climbed_to = account.climbed_to.max(floor.to(&body.position)[1]);
        }
        account.pursuer_climbed |= pursuer.mode == MorkMovementMode::Climb;
        account.pursuer_highest = account.pursuer_highest.max(floor.to(&pursuer.position)[1]);
        let to_foot = pursuer.position.to(&place);
        account.nearest = account.nearest.min(to_foot[0].hypot(to_foot[2]));
        // What its senses gave the hunt since the last tick looked: nothing in a tick the mob was not stepped, which
        // is no sensing and not the last tick's over again.
        let given = &arena.sim.senses_given()[account.given..];
        let perceived = given.iter().any(|senses| senses.seen.is_some() || senses.heard.is_some());
        account.given += given.len();
        if perceived {
            account.last_sensed = Some(arena.tick);
            account.sensed_climbing += u64::from(body.mode == MorkMovementMode::Climb);
        }
        match arena.sim.mobs.get(mob).expect("mob").target() {
            Some(held) if held.handle == player => {
                assert!(account.forgot.is_none(), "the pursuer holds the player again after forgetting: {account:?}");
            }
            Some(other) => panic!("the pursuer holds somebody else: {other:?}"),
            None => {
                if account.last_sensed.is_some() {
                    account.forgot.get_or_insert(arena.tick);
                }
            }
        }
    };

    // In sight at the foot, up the run, and off along the upper floor.
    let step = |arena: &mut Arena, account: &mut Account, input: MoveInput| {
        send(arena, 0, input, None);
        arena.step_tick();
        observe(arena, account);
    };
    for _ in 0..APPROACH_TICKS {
        step(&mut arena, &mut account, MoveInput { forward: 127, ..MoveInput::neutral() });
    }
    assert!(account.last_sensed.is_some(), "the pursuer has the player in sight at the foot");
    step(&mut arena, &mut account, GRAB);
    let mut climbing = 0;
    while arena.sim.actors.get(player).expect("player").state.mode == MorkMovementMode::Climb || climbing == 0 {
        assert!(climbing < CLIMB_LIMIT, "the player is up the run within {CLIMB_LIMIT} ticks");
        step(&mut arena, &mut account, CLIMBING);
        climbing += 1;
    }
    let up = arena.sim.actors.get(player).expect("player").state;
    assert!(account.climbed, "the player climbed");
    assert_eq!(up.mode, MorkMovementMode::Walk, "off the run, walking");

    let mut walked = 0;
    let west = MoveInput { forward: 127, yaw: FACING_WEST, ..MoveInput::neutral() };
    let upper = floor.to(&up.position)[1];
    while floor.to(&arena.sim.actors.get(player).expect("player").state.position)[0] > -voxels(away) {
        assert!(walked < WALK_LIMIT, "the player is far along the upper floor within {WALK_LIMIT} ticks");
        step(&mut arena, &mut account, west);
        let state = arena.sim.actors.get(player).expect("player").state;
        assert!(
            state.mode == MorkMovementMode::Walk
                && state.grounded
                && (floor.to(&state.position)[1] - upper).abs() < 0.01,
            "walking on the upper floor at tick {walked}: {state:?}"
        );
        walked += 1;
    }
    // The hunt's own count is not the evidence: the player is out of every sense at the walk's end, so the pursuer
    // forgets them within what it remembers of it, and a noise lives only the tick it is made in.
    let deadline = arena.tick + remembers + AFTERWARDS;
    while arena.tick < deadline {
        step(&mut arena, &mut account, MoveInput::neutral());
    }

    let state = arena.sim.actors.get(player).expect("player").state;
    let (sensed, forgot) = (account.last_sensed.expect("sensed"), account.forgot.expect("forgot"));
    assert!(account.climbed_to > voxels(STOREY) - 1.0, "the player rose the storey: {account:?}");
    assert!(state.mode == MorkMovementMode::Walk && state.grounded, "stands on the upper floor: {state:?}");
    assert!(account.sensed_climbing > 0, "the pursuer perceived the climb: {account:?}");
    assert!(account.nearest < account.started_at / 2.0, "and came for the ladder: {account:?}");
    assert!(!account.pursuer_climbed, "the pursuer never took the ladder: {account:?}");
    assert!(account.pursuer_highest < voxels(STOREY - 1), "nor rose above the ground storey: {account:?}");
    assert_eq!(forgot - sensed, remembers, "it forgot them exactly when its content has it forget: {account:?}");
}
