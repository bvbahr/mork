//! The base set's zombie walks straight (D-4CAVBY52XNUR55NB), so a server of it makes and pays for no navigation.
//! The set is `demo-horde`: the base set with a horde about the spawn, on ground where it sees who joins.
use mork_core::world::block::AIR;

use super::tests::*;
use super::*;
use crate::stats::NavStats;

/// Ticks the hunt goes on after the player joins, and between one edit and the next.
const TO_HUNT: u32 = 30;
const BETWEEN_EDITS: u32 = 5;

#[test]
fn a_hunt_with_edits_on_the_base_set_makes_no_routes_and_sizes_navigation_at_nothing() {
    let mut arena = Arena::generated("demo-horde");
    let player = arena.join(0);
    arena.settle();
    for _ in 0..TO_HUNT {
        arena.step_tick();
    }
    assert!(arena.stats().mobs_hunting > 0, "the horde hunts the player");
    // Stone above the player's head and beside it, laid and taken again.
    let [x, y, z] = arena.sim.actors.get(player).expect("player").state.position.voxel();
    let at = VoxelPos::new(x + 2, y + 4, z);
    let stone = arena.shared.options.worldgen.rock;
    for block in [stone, AIR, stone, AIR] {
        let edit = arena.sim.edit(at, block, &arena.shared);
        assert!(matches!(edit, Ok(Some(_))), "the edit changes the world: {edit:?}");
        for _ in 0..BETWEEN_EDITS {
            arena.step_tick();
        }
    }

    assert!(arena.sim.navigation.is_none());
    assert_eq!(arena.stats().nav, NavStats::default());
    let options = &arena.shared.options;
    let plan = Sim::nav_plan(&options.content, &options.habitus_table, &options.hunt_table).expect("nothing to size");
    assert_eq!(plan.map_or(0, |plan| plan.bytes(options.content.capacity.actors as usize)), 0);
}
