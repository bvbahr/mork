//! Zombies at the slate houses that the new ground places: in over the porch and through its door, and out again, near
//! a player and far from any, where the ground is level before the deck and where steps lead up or down from it.

use mork_core::actors::position::MorkPosition;
use mork_core::content::Dir;
use mork_core::movement::SKIN;
use mork_core::world::buildings::{Area, PORCH_DEPTH};
use mork_core::world::coords::{CHUNK_EDGE_METRES, VOXEL_METRES};
use mork_core::world::ground::{EntranceAccess, TestSquares};
use mork_core::world::map::{Square, square_of_voxel};

use super::Actor;
use super::shaped_tests::{arena_of, slate_options};
use crate::ServerOptions;
use crate::mobs::{Target, Tier};

/// How far past the door's last step a zombie starts and comes back to, and how far in it goes, in voxels.
const BEFORE: i32 = 3;
const INSIDE: i32 = 3;
/// The ticks it may take for either way, several times what it takes at its walk.
const WAY_TICKS: u32 = 400;

/// A house's door that has a porch.
#[derive(Clone, Copy, Debug)]
struct Porch {
    square: Square,
    door: EntranceAccess,
    deck: Area,
}

/// A porch with each number of steps up (above 0) or down that is asked for.
fn porches(options: &ServerOptions, steps: &[i32]) -> Vec<Porch> {
    let map = options.map.as_ref().expect("the set has a map");
    let squares = TestSquares::new(map.as_ref().clone(), options.content.world.terrain_seed);
    let mut found: Vec<Option<Porch>> = vec![None; steps.len()];
    let players = &options.content.players;
    let [x, z] = square_of_voxel(players.spawn_x, players.spawn_z);
    for square in (-2..=2).flat_map(|dz| (-2..=2).map(move |dx| [x + dx, z + dz])) {
        squares.make(square);
        let porches = squares.read(square, |built| {
            let houses = built.buildings.iter();
            let porches = houses.flat_map(|house| {
                let deck = map.buildings.outwork_areas(&house.placed).deck;
                let doors = house.doors.of(built.doors).iter().map(|door| door.access(&house.placed, &map.buildings));
                doors.filter_map(move |door| Some(Porch { square, door, deck: deck? }))
            });
            porches.filter(|porch| i32::from(porch.door.landing) == PORCH_DEPTH).collect::<Vec<_>>()
        });
        for porch in porches {
            let door = &porch.door;
            let last = door.strip_walk_y[usize::from(door.strip_count) - 1] - door.floor_y;
            if let Some(at) = steps.iter().position(|&steps| steps == last) {
                found[at].get_or_insert(porch);
            }
        }
        if found.iter().all(Option::is_some) {
            break;
        }
    }
    let found = found.into_iter().zip(steps);
    found.map(|(porch, steps)| porch.unwrap_or_else(|| panic!("no porch with {steps} steps near the spawn"))).collect()
}

/// The place `out` voxels from the middle of the wall's outer side, on the door's middle line, `y` voxels up.
fn before(door: &EntranceAccess, out: i32, y: i32) -> MorkPosition {
    let (dx, dz) = door.outward.delta();
    let half = f64::from(VOXEL_METRES) / 2.0;
    let across = f64::from(door.lat_min + door.lat_max) * half;
    let along = f64::from(2 * door.wall + 1 + (dx + dz) * (1 + 2 * out)) * half;
    let up = f64::from(y) * 2.0 * half + f64::from(SKIN);
    let place = if matches!(door.outward, Dir::Px | Dir::Nx) { [along, up, across] } else { [across, up, along] };
    MorkPosition::at_metres(place).expect("in the world")
}

/// A zombie goes in over the porch of `door` and comes out again, by the full tier alone or by the reduced one.
fn in_and_out(options: &ServerOptions, kind: u8, Porch { square, door, deck }: &Porch, near: bool) {
    let what = format!("{door:?}, near a player: {near}");
    let last = i32::from(door.strip_count);
    let ground = door.strip_walk_y[usize::from(door.strip_count) - 1];
    let [outside, inside] = [before(door, last + BEFORE, ground), before(door, -1 - INSIDE, door.floor_y)];

    let mut arena = arena_of(options);
    arena.sim.warm_square(&arena.shared, *square);
    let watcher = arena.add_player(0, 0.0, 0.0);
    let close = outside.moved([1.0, 6.0, 1.0]).expect("in the world");
    let away = outside.moved([600.0, 6.0, 0.0]).expect("in the world");
    let hold = |arena: &mut super::tests::Arena, near: bool| {
        let state = &mut arena.sim.actors.get_mut(watcher).expect("player").state;
        (state.position, state.velocity) = (if near { close } else { away }, [0.0; 3]);
    };
    hold(&mut arena, true);
    arena.settle();

    let [x, _, z] = outside.voxel();
    let mob = arena.sim.spawn_mob(&arena.shared, kind, x, z, 0.0).expect("room before the door").handle;
    let state = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
    state.position = outside.moved([0.0, VOXEL_METRES, 0.0]).expect("in the world");
    state.grounded = false;
    let state = *state;
    let quarry = Actor::new(options.habitus_table.player_kind(), state);
    let quarry = arena.sim.actors.spawn(quarry).expect("room for it");
    // Down on the ground, and handed over to the tier it goes by.
    for _ in 0..30 {
        hold(&mut arena, near);
        arena.step_tick();
    }
    // How far the body's middle is out of the wall's outer side, and along the wall, in voxels of the world.
    let place = |position: &MorkPosition| {
        let voxels = |axis: usize| {
            let metres = f64::from(position.chunk[axis]) * f64::from(CHUNK_EDGE_METRES);
            (metres + f64::from(position.offset[axis])) / f64::from(VOXEL_METRES)
        };
        let (x, z) = (voxels(0), voxels(2));
        let (dx, dz) = door.outward.delta();
        let (out, along) = if dx == 0 { (z, x) } else { (x, z) };
        let sign = f64::from(dx + dz);
        ((out - f64::from(door.wall) - 0.5) * sign - 0.5, along)
    };
    let lateral = usize::from(matches!(door.outward, Dir::Px | Dir::Nx));
    let deck = [deck.min[lateral], deck.max[lateral]].map(f64::from);
    let doorway = [door.lat_min, door.lat_max].map(f64::from);
    let mut was_on_deck = [false; 2];
    let mut was_in_doorway = [false; 2];
    let mut tiers = [0; 2];
    for (way, goal) in [inside, outside].into_iter().enumerate() {
        arena.sim.actors.get_mut(quarry).expect("quarry").state.position = goal;
        let target = Target { handle: quarry, last_seen: goal, ticks_unseen: 0 };
        arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target = Some(target);
        let came = (0..WAY_TICKS).any(|_| {
            hold(&mut arena, near);
            arena.step_tick();
            tiers[usize::from(arena.sim.mobs.get(mob).expect("mob").tier == Tier::Full)] += 1;
            let state = arena.sim.actors.get(mob).expect("mob").state;
            let dy = before(door, 0, door.floor_y).to(&state.position)[1];
            let (out, along) = place(&state.position);
            // On the deck clear of the wall and of its outer edge, and never beside it.
            if out > 1.0 && out < f64::from(PORCH_DEPTH) - 1.0 && state.grounded {
                assert!(deck[0] < along && along < deck[1], "{what}: {along} along the wall, beside the deck");
                assert!(dy.abs() < 0.01, "{what}: {dy} m over the deck");
                was_on_deck[way] = true;
            }
            // Through the wall by the door's opening.
            if (-1.0..0.0).contains(&out) {
                assert!(doorway[0] < along && along < doorway[1], "{what}: {along} along the wall, not in the doorway");
                was_in_doorway[way] = true;
            }
            let [gx, _, gz] = state.position.to(&goal);
            gx.hypot(gz) < 0.4
        });
        let at = arena.sim.actors.get(mob).expect("mob").state;
        assert!(came, "{what}: way {way} ends at {:?}, not {goal:?}", at.position);
        assert!(at.grounded, "{what}: way {way} ends in the air");
        let over = goal.to(&at.position)[1];
        // The room's floor is level; the ground outside may lie half a voxel off its step, and slopes on.
        let most = if way == 0 { 0.01 } else { VOXEL_METRES };
        assert!(over.abs() < most, "{what}: way {way} ends {over} m over its goal");
    }
    assert_eq!(was_on_deck, [true; 2], "{what}: over the deck both ways");
    assert_eq!(was_in_doorway, [true; 2], "{what}: by the doorway both ways");
    assert_eq!(tiers[usize::from(!near)], 0, "{what}: in one tier all the way: {tiers:?}");
}

#[test]
fn a_zombie_goes_in_over_a_porch_and_out_again_near_a_player_and_far_from_any() {
    let (options, kind) = slate_options();
    for porch in porches(&options, &[0, -1, 1]) {
        for near in [true, false] {
            in_and_out(&options, kind, &porch, near);
        }
    }
}
