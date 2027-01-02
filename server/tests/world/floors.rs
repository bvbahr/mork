//! The floors the desk lays, read back from the server (`support::wrong_columns`), on both grounds: a floor with a
//! column too high, with a hole or laid at another height must not pass, and a column no edit touched reads as the
//! ground generated there, never as air.

use mork_core::world::VoxelPos;
use mork_core::world::block::{AIR, MorkBlockId};
use mork_core::world::coords::{EDGE, MAX_Y, MIN_Y};
use mork_core::world::ground::{TestSquares, map_column_top};
use mork_core::world::map::square_of;
use mork_server::stats::EditCause;

use super::support::{self, Server};

/// High over all ground, so that a floor's columns are air until laid.
const FLOOR: i32 = MAX_Y - 40;
const HEADROOM: i32 = 8;
const TICK_HZ: u32 = 30;
/// Voxels from the spawn to columns nobody stands near: eight map squares, past every square the spawn has made.
const FAR: i32 = 8 * 2048;

fn columns(x: i32, z: i32) -> Vec<(i32, i32)> {
    (x - 10..x + 10).flat_map(|x| (z..z + 3).map(move |z| (x, z))).collect()
}

fn lay(server: &Server, columns: &[(i32, i32)], y: i32, block: MorkBlockId) {
    for &(x, z) in columns {
        server.edit(VoxelPos::new(x, y, z), block).expect("the edit is allowed");
    }
}

fn catches_every_floor_that_is_not_whole(server: &Server) {
    let players = &support::server_content().players;
    let (x, z) = (players.spawn_x, players.spawn_z);
    let (rock, floor) = (support::rock(), columns(x, z));
    lay(server, &floor, FLOOR, rock);
    assert_eq!(support::wrong_columns(server, &floor, FLOOR, HEADROOM), []);

    let at = floor[7];
    lay(server, &[at], FLOOR + 1, rock);
    assert_eq!(support::wrong_columns(server, &floor, FLOOR, HEADROOM), [(at, Some(FLOOR + 1))]);
    lay(server, &[at], FLOOR + 1, AIR);

    lay(server, &[at], FLOOR, AIR);
    assert_eq!(support::wrong_columns(server, &floor, FLOOR, HEADROOM), [(at, None)]);
    lay(server, &[at], FLOOR, rock);

    for (row, height) in [(z + 4, FLOOR + 1), (z + 8, FLOOR - 1)] {
        let other = columns(x, row);
        lay(server, &other, height, rock);
        let wrong = support::wrong_columns(server, &other, FLOOR, HEADROOM);
        assert_eq!(wrong.len(), other.len(), "laid at {height}: {wrong:?}");
        assert!(wrong.iter().all(|&(_, top)| top == Some(height)), "laid at {height}: {wrong:?}");
    }
}

/// The tops the server reads from the top of the world, of the row of columns at (`x`, `z`), against `generated`.
fn reads_the_ground(server: &Server, [x, z]: [i32; 2], generated: impl Fn(i32, i32) -> i32) {
    let tops = server.column_tops([x, z], MAX_Y - 1, MIN_Y);
    for (column, top) in (x..).zip(tops) {
        assert_eq!(top, Some(generated(column, z)), "column ({column}, {z})");
    }
}

#[test]
fn a_floor_that_is_not_whole_is_caught_on_the_old_ground() {
    let server = support::start_server(TICK_HZ, None);
    let players = &support::server_content().players;
    let (worldgen, seed, table) = (support::shared().worldgen(), server.terrain_seed(), support::shared().table());
    let generated = |x, z| mork_core::world::worldgen::column_top(&worldgen, seed, x, z, |block| table.solid(block));
    for x in [players.spawn_x, players.spawn_x + FAR] {
        reads_the_ground(&server, [x, players.spawn_z], generated);
    }
    catches_every_floor_that_is_not_whole(&server);
}

#[test]
fn a_floor_that_is_not_whole_is_caught_on_the_new_ground() {
    support::choose_content("new-ground");
    let server = support::start_server_with(TICK_HZ, None, |mut content| {
        // No mob to walk into the columns.
        content.world.mobs.clear();
        content
    });
    let players = &support::server_content().players;
    let shared = support::shared();
    let (worldgen, seed, table) = (shared.worldgen(), server.terrain_seed(), shared.table());
    let squares = TestSquares::new(shared.map().expect("new ground has a map"), seed);
    let generated = |x, z| {
        let square = square_of(VoxelPos::new(x, 0, z).chunk());
        squares.make(square);
        squares.read(square, |built| {
            map_column_top(&worldgen, squares.map(), built, seed, x, z, |block| table.solid(block))
        })
    };
    // At the spawn the server holds the square; far off it does not, and finishes the read from the map itself.
    let edge = i32::try_from(EDGE).expect("a chunk's edge");
    for x in [players.spawn_x, players.spawn_x + FAR] {
        reads_the_ground(&server, [x.div_euclid(edge) * edge, players.spawn_z], generated);
    }
    catches_every_floor_that_is_not_whole(&server);
}

/// What `relevel` asks of the voxels that stand as they were: a generated one is changed, once, as the desk sets a
/// mode with every block it lays, and one the desk laid is left alone.
#[test]
fn relevelling_an_untouched_floor_changes_its_generated_voxels_once() {
    let server = support::start_server(TICK_HZ, None);
    let players = &support::server_content().players;
    let (worldgen, seed, table) = (support::shared().worldgen(), server.terrain_seed(), support::shared().table());
    let (x, z) = (players.spawn_x, players.spawn_z);
    let floor = mork_core::world::worldgen::column_top(&worldgen, seed, x, z, |block| table.solid(block));
    let columns = columns(x, z);
    let desk = || server.stats().edits_by_cause[EditCause::Desk as usize];
    support::level_deep(&server, &columns, floor, 2, HEADROOM);
    let laid = desk();
    support::relevel(&server, &columns, floor, 2, HEADROOM);
    let first = desk() - laid;
    support::relevel(&server, &columns, floor, 2, HEADROOM);
    assert!(first > 0, "the first relevel found every voxel as it lays it");
    assert_eq!(desk() - laid, first, "the second relevel changes nothing");
}
