//! How steep the ground is that is walked up is the content's (`worldgen.walk_slope_sq`): on one hillside of the new
//! ground, a player, a zombie near a player and one far from any climb it where the set says 50 degrees, and stop at
//! its foot where it says 30.

use mork_core::actors::position::MorkPosition;
use mork_core::content::SharedContent;
use mork_core::movement::facets::Limit;
use mork_core::movement::{ActorState, FULL_INPUT, MoveInput};
use mork_core::net::server::Input;
use mork_core::world::coords::VOXEL_METRES;
use mork_core::world::map::square_of_voxel;

use super::tests::Arena;
use super::{Actor, ActorHandle, Seat};
use crate::mobs::{Target, Tier};

/// Voxel (`x`, `z`) on `new-ground` from which the land is level for 4 m back and rises along +x at 35 to 48 degrees
/// from 2 m to 8 m on.
const FOOT: [i32; 2] = [-5028, -2452];
/// Voxels up from which a body drops onto the level ground before the hill.
const DROP_FROM: i32 = 16;
/// 30 degrees as `walkSlope` writes it: the squared tangent in 65536ths, rounded up.
const THIRTY: u32 = 21_846;
const FIFTY: u32 = 93_080;
/// The ticks a body is walked for, ample for the 12 m to the goal at either kind's walk.
const TICKS: u32 = 240;
const ZOMBIE: &str = "mork.bestiary:zombie_1";
/// The yaw that faces +x.
const UPHILL: u16 = 16_384;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Walker {
    Player,
    Near,
    Far,
}

fn place([x, z]: [i32; 2]) -> MorkPosition {
    MorkPosition::of_voxel_centre([x, DROP_FROM, z])
}

fn voxels_along_x(position: &MorkPosition) -> f32 {
    #[allow(clippy::cast_precision_loss, reason = "a few thousand voxels")]
    let chunk = (position.chunk[0] * 16 - FOOT[0]) as f32;
    chunk + position.offset[0] / VOXEL_METRES
}

/// The farthest up the hill, in voxels past [`FOOT`], that `walker` comes to in [`TICKS`] ticks where the steepest
/// ground walked up is `walk_slope_sq`.
fn farthest(walker: Walker, walk_slope_sq: u32) -> f32 {
    let folder = mork_test_support::content::compiled("new-ground");
    let content = SharedContent::load(&folder).expect("new-ground loads");
    let mut arena = Arena::generated_with("new-ground", |options| {
        options.worldgen.walk_slope_sq = walk_slope_sq;
        options.plants = None;
        // Deaf, all but blind and breaking nothing, so that a zombie holds to the place it is given.
        let mut actors = content.actors().clone();
        for kind in actors.kinds.values_mut() {
            if let Some(sight) = kind.sight.as_mut() {
                sight.range_m = 0.1;
            }
            (kind.hearing, kind.bash) = (None, None);
        }
        options.sight_table = actors.sight_table();
        options.hearing_table = actors.hearing_table();
        options.hunt_table = actors.hunt_table();
    });
    let start = [FOOT[0] - 4, FOOT[1]];
    arena.sim.warm_square(&arena.shared, square_of_voxel(FOOT[0], FOOT[1]));
    let player_kind = arena.shared.options.habitus_table.player_kind();
    let mut state = ActorState { position: place(start), ..Default::default() };
    state.yaw = UPHILL;
    let watcher = arena.sim.actors.spawn(Actor::new(player_kind, state)).expect("room");
    (arena.sim.clients[0].seat, arena.sim.clients[0].actor) = (Seat::Occupied, Some(watcher));
    let beside = place([start[0], start[1] + 4]);
    let away = place([start[0] - 1200, start[1]]);
    let hold = |arena: &mut Arena| {
        if walker != Walker::Player {
            let held = &mut arena.sim.actors.get_mut(watcher).expect("player").state;
            (held.position, held.velocity) = (if walker == Walker::Near { beside } else { away }, [0.0; 3]);
        }
    };
    hold(&mut arena);
    arena.settle();

    let body = if walker == Walker::Player { watcher } else { send_up(&mut arena, &content, start, state) };
    let mut farthest = f32::MIN;
    let mut full = 0;
    for _ in 0..TICKS {
        hold(&mut arena);
        if walker == Walker::Player {
            let tick = arena.tick + 1;
            let input = MoveInput { forward: FULL_INPUT, yaw: UPHILL, ..MoveInput::default() };
            let seq = u32::try_from(tick).expect("few ticks");
            let input = Input { seq, placement: 0, tick, input, hand: None, build: None, mode: None };
            assert!(arena.shared.lanes[0].inputs.push(input));
        }
        arena.step_tick();
        farthest = farthest.max(voxels_along_x(&arena.sim.actors.get(body).expect("live").state.position));
        full += u32::from(arena.sim.mobs.get(body).is_some_and(|mob| mob.tier == Tier::Full));
    }
    match walker {
        Walker::Near => assert!(full > TICKS / 2, "near a player it is stepped: {full}"),
        Walker::Far => assert_eq!(full, 0, "far from any it is never stepped"),
        Walker::Player => {}
    }
    farthest
}

/// A zombie at `start` that hunts a place up the hill.
fn send_up(arena: &mut Arena, content: &SharedContent, start: [i32; 2], state: ActorState) -> ActorHandle {
    let kind = content.actors().kind_number(ZOMBIE).expect("the set has it");
    let mob = arena.sim.spawn_mob(&arena.shared, kind, start[0], start[1], 0.0).expect("room").handle;
    arena.sim.actors.get_mut(mob).expect("mob").state = state;
    let goal = place([FOOT[0] + 24, FOOT[1]]);
    let quarry = Actor::new(arena.shared.options.habitus_table.player_kind(), state);
    let quarry = arena.sim.actors.spawn(quarry).expect("room");
    arena.sim.actors.get_mut(quarry).expect("quarry").state.position = goal;
    let target = Target { handle: quarry, last_seen: goal, ticks_unseen: 0 };
    arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target = Some(target);
    mob
}

fn climbs_at_fifty_and_stops_at_thirty(walker: Walker) {
    let (up, stopped) = (farthest(walker, FIFTY), farthest(walker, THIRTY));
    assert!(up > 14.0, "{walker:?} climbs the hill at 50 degrees: {up}");
    assert!(stopped > 2.0 && stopped < 7.0, "{walker:?} comes to the hill's foot at 30 degrees and stops: {stopped}");
}

#[test]
fn a_player_walks_up_no_steeper_than_the_set_says() {
    climbs_at_fifty_and_stops_at_thirty(Walker::Player);
}

#[test]
fn a_zombie_near_a_player_walks_up_no_steeper_than_the_set_says() {
    climbs_at_fifty_and_stops_at_thirty(Walker::Near);
}

#[test]
fn a_zombie_far_from_any_player_walks_up_no_steeper_than_the_set_says() {
    climbs_at_fifty_and_stops_at_thirty(Walker::Far);
}

#[test]
fn a_set_without_faceted_ground_walks_on_no_slope_whatever_it_names() {
    let arena = Arena::generated_with("base", |options| {
        assert!(!options.worldgen.is_faceted(), "base is made of voxels");
        options.worldgen.walk_slope_sq = Limit::MOST_SQUARED_TANGENT;
    });
    assert_eq!(arena.sim.facet_cells.limit(), Limit::LEVEL);
}
