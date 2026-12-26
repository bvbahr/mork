//! Spacing in the sim: a pack's push belongs to a kind's `spacing` entry, not to its routes, and its table to the
//! sim that has a spaced kind.

use mork_core::content::HuntTable;

use crate::block::test_shared;
use crate::spacing::Crowd;

use super::pursuit::{NAVIGATOR, STEERER, remember_at};
use super::tests::*;
use super::*;

/// The test set's hunt table, with every kind's routes taken off where `routed` is false, and the spacing of the
/// navigator on the kinds `spaced` names and on no other.
fn hunt_table(routed: bool, spaced: &[&str]) -> HuntTable {
    let mut actors = test_shared().actors().clone();
    let spacing = actors.kinds[NAVIGATOR].spacing;
    assert!(spacing.is_some(), "the navigator is spaced");
    for (key, kind) in &mut actors.kinds {
        kind.spacing = if spaced.contains(&key.as_str()) { spacing } else { None };
        if !routed {
            kind.navigation = None;
        }
    }
    actors.hunt_table()
}

/// How far apart two steerers stand, in metres, after walking side by side for a second and a half towards a
/// player both remember, and the others their pushes read; no kind routes.
fn steerers_apart(spaced: &[&str]) -> (f32, u64) {
    let hunt = hunt_table(false, spaced);
    let mut arena = Arena::open_with(|options| options.hunt_table = hunt);
    assert!(arena.sim.navigation.is_none(), "no kind routes");
    let player = arena.add_player(0, 6.0, 0.0);
    arena.settle();
    let pair = [0.0, 0.1].map(|z| arena.add_mob(STEERER, -4.0, z));
    for mob in pair {
        remember_at(&mut arena, mob, player, [12, 1, 0]);
    }
    for _ in 0..30 {
        arena.step_tick();
    }
    let [one, other] = pair.map(|mob| arena.sim.actors.get(mob).expect("mob").state.position);
    let [east, _, south] = one.to(&other);
    (east.hypot(south), arena.stats().spacing.candidates)
}

#[test]
fn a_spaced_kind_that_follows_no_routes_is_pushed_by_its_pack() {
    let (unspaced, unread) = steerers_apart(&[]);
    let (spaced, read) = steerers_apart(&[STEERER]);
    assert!(unspaced < 0.2, "unspaced, the two walk as near as they started: {unspaced} m");
    assert!(spaced > 0.4, "spaced, they stand apart: {spaced} m");
    assert_eq!(unread, 0);
    assert!(read > 0, "the pushes were counted");
}

#[test]
fn a_sim_has_a_spacing_table_where_a_kind_is_spaced_and_none_where_no_kind_is() {
    for routed in [false, true] {
        for (spaced, table) in [(&[][..], false), (&[STEERER][..], true)] {
            let hunt = hunt_table(routed, spaced);
            let arena = Arena::open_with(|options| options.hunt_table = hunt);
            assert_eq!(arena.sim.spacing.is_some(), table, "routed {routed}, spaced {spaced:?}");
            assert_eq!(arena.sim.navigation.is_some(), routed);
        }
    }
}

#[test]
fn the_sim_s_size_counts_the_spacing_table_whether_or_not_a_kind_routes() {
    let arena = Arena::open();
    let options = &arena.shared.options;
    let actors = options.content.capacity.actors as usize;
    for routed in [false, true] {
        let bytes = |spaced: &[&str]| {
            let hunt = hunt_table(routed, spaced);
            let plan = Sim::nav_plan(&options.content, &options.habitus_table, &hunt).expect("the routes are sized");
            assert_eq!(plan.is_some(), routed);
            Sim::heap_bytes(&options.content, 0, &hunt, &options.herd_table, plan.as_ref(), false)
        };
        assert_eq!(bytes(&[STEERER]) - bytes(&[]), Crowd::bytes(actors), "routed {routed}");
    }
}

#[test]
fn a_despawned_mob_leaves_no_carried_move_for_the_next_occupant_of_its_slot() {
    // When the last mob despawns, `step_mobs` skips `gather_pack` while no mobs exist, so the gather step stays
    // frozen across the slot hold; forgetting the slot on despawn ensures the next occupant starts from its own
    // velocity instead of the old mob's carried move.
    let hunt = hunt_table(false, &[STEERER]);
    let mut arena = Arena::open_with(|options| options.hunt_table = hunt);
    let player = arena.add_player(0, 6.0, 0.0);
    arena.settle();
    let kind = test_shared().actors().kind_number(STEERER).expect("steerer");
    let walk_speed = arena.shared.options.habitus_table.of(kind).expect("habitus").walk_speed;
    let (cx, cz) = arena.centre;
    let old = arena.sim.spawn_mob(&arena.shared, kind, cx - 8, cz, 0.0).expect("spawn").handle;
    remember_at(&mut arena, old, player, [12, 1, 0]);
    for _ in 0..3 {
        arena.step_tick();
    }
    arena.sim.despawn_mob(old).expect("despawn");
    assert_eq!(arena.sim.mobs.count(), 0, "no mobs left, so gather_pack is skipped during the hold");
    let hold = u64::from(arena.shared.options.content.expiry_ticks()) + 1;
    for _ in 0..=hold {
        arena.step_tick();
    }
    let fresh = arena.sim.spawn_mob(&arena.shared, kind, cx - 8, cz, 0.0).expect("reused slot").handle;
    assert_eq!(fresh.id, old.id, "the freed slot was reused");
    arena.step_tick();
    let carried = arena.sim.spacing.as_ref().expect("spacing").carried(fresh.id, walk_speed, [0.0, 0.0]);
    assert_eq!(carried, [0.0, 0.0], "reused slot starts from fallback velocity, not the previous occupant's");
}
