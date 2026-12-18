//! Narrow cells (DESIGN.md, Squeeze at a narrow passage): where the graph is one lane wide, read from a cell's mask,
//! on the proof's fixtures and four of its own.

use mork_core::content::MAX_SQUEEZE_CELLS;
use mork_core::world::coords::EDGE;

use super::{Grid, Scene, built, zombie_class};
use crate::nav::descent::{Standing, narrow_within};
use crate::nav::{EDGE_I, Places, STRAIGHT};

/// The window of world voxel columns the fixtures are read in, as the proof's: clear of the held places' edges.
const WINDOW: std::ops::Range<i32> = 6..26;

/// A floor, then `solid` boxes on it.
fn on_floor(solid: &[([i32; 3], [i32; 3])]) -> Scene {
    solid.iter().fold(Scene::flat(), |scene, &(low, high)| scene.with(low, high))
}

/// A cell of the window: its world voxel column, its world rest layer, and whether it is narrow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Found {
    at: [i32; 2],
    layer: i32,
    narrow: bool,
}

/// Every cell of the window of `scene`, in the order of the grid's places and columns.
fn cells_of(scene: &Scene) -> Vec<(Found, crate::nav::Cell)> {
    let grid = Grid::of([2, 1, 2]);
    let pool = built(zombie_class(), &grid, scene);
    let mut found = Vec::new();
    for (slot, &chunk) in grid.chunks().iter().enumerate() {
        for column in 0..EDGE * EDGE {
            let at = [
                chunk.x * EDGE_I + i32::try_from(column % EDGE).expect("a column"),
                chunk.z * EDGE_I + i32::try_from(column / EDGE).expect("a column"),
            ];
            if !WINDOW.contains(&at[0]) || !WINDOW.contains(&at[1]) {
                continue;
            }
            for cell in pool.column(slot, column) {
                let layer = i32::from(cell.rest);
                found.push((Found { at, layer, narrow: cell.narrow() }, *cell));
            }
        }
    }
    found
}

/// The narrow cells of the window, by world column and layer.
fn narrow_of(scene: &Scene) -> Vec<[i32; 2]> {
    let mut narrow: Vec<_> = cells_of(scene).into_iter().filter(|(found, _)| found.narrow).map(|(f, _)| f.at).collect();
    narrow.sort_unstable();
    narrow
}

/// A wall plane at x = 15, eight layers tall, with a gap `width` voxels wide from z = 14 (the proof's doorway).
fn doorway(width: i32) -> Scene {
    on_floor(&[([15, 4, -64], [15, 11, 13]), ([15, 4, 14 + width], [15, 11, 95])])
}

#[test]
fn a_doorway_of_two_voxels_has_two_narrow_cells_on_its_lane_and_the_others_have_none() {
    assert_eq!(narrow_of(&doorway(2)), vec![[15, 15], [16, 15]], "the corners whose footprint takes the wall's column");
    assert_eq!(narrow_of(&doorway(1)), Vec::<[i32; 2]>::new(), "a gap of one has no cell at all");
    assert_eq!(narrow_of(&doorway(3)), Vec::<[i32; 2]>::new(), "two lanes abreast are not narrow");
    assert_eq!(narrow_of(&Scene::flat()), Vec::<[i32; 2]>::new(), "open floor");
    assert_eq!(narrow_of(&on_floor(&[([15, 4, 15], [15, 11, 15])])), Vec::<[i32; 2]>::new(), "a pillar");
    let corner = on_floor(&[([15, 4, 15], [15, 11, 24]), ([15, 4, 15], [24, 11, 15])]);
    assert_eq!(narrow_of(&corner), Vec::<[i32; 2]>::new(), "an inside corner");
}

#[test]
fn a_corridor_two_voxels_wide_is_narrow_along_its_whole_length() {
    // Walls at z = 13 and z = 16, so the clear columns are z = 14 and 15 and the lane is the corner z = 15.
    let scene = on_floor(&[([-64, 4, 13], [95, 11, 13]), ([-64, 4, 16], [95, 11, 16])]);
    let expected: Vec<[i32; 2]> = WINDOW.map(|x| [x, 15]).collect();
    assert_eq!(narrow_of(&scene), expected);
}

#[test]
fn a_diagonal_lane_is_narrow_though_each_of_its_cells_keeps_a_straight_exit_on_each_axis() {
    // A flat strip of clear columns with -1 <= x - z <= 2, walled two thick on both sides: the anchors at
    // x - z = 0 and 1 are its cells.
    let walls: Vec<_> =
        (-4..40).flat_map(|z| [([z - 3, 4, z], [z - 2, 11, z]), ([z + 3, 4, z], [z + 4, 11, z])]).collect();
    let strip = on_floor(&walls);
    let ground = super::GROUND;
    let on_ground = || cells_of(&strip).into_iter().filter(|(found, _)| found.layer == ground);
    let lane: Vec<_> = on_ground().filter(|(found, _)| (0..=1).contains(&(found.at[0] - found.at[1]))).collect();
    assert!(lane.len() > 20, "the strip has cells: {}", lane.len());
    for (found, cell) in &lane {
        assert!(found.narrow, "{found:?} {cell:?}");
        let exits = |axis: usize| (0..STRAIGHT).filter(|&d| cell.target(d).is_some()).any(|d| d / 2 == axis);
        assert!(exits(0) && exits(1), "an exit on each axis, though not both ways: {found:?} {cell:?}");
        assert_eq!(cell.mask >> STRAIGHT, 0, "no diagonal: {found:?} {cell:?}");
    }
    let others: Vec<_> = on_ground()
        .filter(|(found, _)| (-1..=2).contains(&(found.at[0] - found.at[1])) && !lane.iter().any(|(l, _)| l == found))
        .collect();
    assert!(others.is_empty(), "no other cell in the strip: {others:?}");
}

/// The cell of the corner column (10, 10) on the floor.
fn corner_cell(scene: &Scene) -> crate::nav::Cell {
    let ground = super::GROUND;
    cells_of(scene)
        .into_iter()
        .find(|(found, _)| found.at == [10, 10] && found.layer == ground)
        .expect("a cell on the floor at the corner")
        .1
}

#[test]
fn a_cell_that_loses_one_diagonal_to_a_double_lift_is_not_narrow() {
    // The proof's fixture: a block at (11, 10) and a stack of two at (11, 11).
    let cell = corner_cell(&on_floor(&[([11, 4, 10], [11, 4, 10]), ([11, 4, 11], [11, 5, 11])]));
    assert!(cell.target(0).is_some() && cell.target(2).is_some(), "{cell:?}");
    assert!(cell.target(4).is_none(), "{cell:?}");
    assert!(!cell.narrow(), "{cell:?}");
}

#[test]
fn a_stepped_basin_keeps_its_straight_edges_and_loses_every_diagonal_and_is_not_narrow() {
    // A block in each of the eight columns next to the cell's footprint (columns 9 and 10 on both axes) along a
    // side, and a stack of two in each of the four corner columns: each straight step rises a layer, each
    // diagonal two, and one lift is all a sample takes.
    let sides =
        [([11, 4, 9], [11, 4, 10]), ([8, 4, 9], [8, 4, 10]), ([9, 4, 11], [10, 4, 11]), ([9, 4, 8], [10, 4, 8])];
    let corners = [[11, 11], [8, 11], [11, 8], [8, 8]].map(|[x, z]| ([x, 4, z], [x, 5, z]));
    let cell = corner_cell(&on_floor(&[sides.as_slice(), corners.as_slice()].concat()));
    assert_eq!(cell.mask & 0xf, 0xf, "all four straight edges: {cell:?}");
    assert_eq!(cell.mask >> STRAIGHT, 0, "and no diagonal: {cell:?}");
    assert!(!cell.narrow(), "{cell:?}");
}

#[test]
fn the_staircases_narrow_cells_are_listed() {
    // Listed, for the evidence: a flight two voxels wide, one wide and the proof's turning one.
    let flight = |z: i32, width: i32| -> Vec<([i32; 3], [i32; 3])> {
        (0..6).map(|step| ([10 + step, 4, z], [10 + step, 4 + step, z + width - 1])).collect()
    };
    for (label, blocks) in [("two wide", flight(14, 2)), ("one wide", flight(14, 1))] {
        let narrow: Vec<_> = cells_of(&on_floor(&blocks))
            .into_iter()
            .filter(|(found, _)| found.narrow)
            .map(|(f, _)| (f.at, f.layer))
            .collect();
        eprintln!("nav narrow, a staircase {label}: {} narrow cells {narrow:?}", narrow.len());
    }
    let mut turning = flight(12, 3);
    turning.truncate(4);
    turning.push(([14, 4, 12], [16, 7, 14]));
    turning.extend((0..4).map(|step| ([14, 4, 15 + step], [16, 8 + step, 15 + step])));
    let narrow: Vec<_> = cells_of(&on_floor(&turning))
        .into_iter()
        .filter(|(found, _)| found.narrow)
        .map(|(f, _)| (f.at, f.layer))
        .collect();
    eprintln!("nav narrow, a staircase that turns: {} narrow cells {narrow:?}", narrow.len());
}

/// Whether a pursuer standing at the corner (`x`, `z`) on the floor, reading `field` over `pool`, finds a narrow
/// cell within `lead` cells of the route.
fn narrow_ahead(
    pool: &crate::nav::GraphPool,
    field: &crate::nav::Field,
    grid: &Grid,
    [x, z]: [i32; 2],
    lead: u8,
) -> bool {
    let at = super::cell_at(x, z, super::GROUND);
    let place = grid.slot(at.chunk).expect("held");
    let level = pool.level_of(place, usize::from(at.column), at.rest).expect("a cell on the floor");
    let from = Standing { chunk: at.chunk, place, column: usize::from(at.column), level };
    narrow_within(pool, field, grid, from, lead)
}

/// The look-ahead's answers from the cells at the doorway's mouth and before it, and from past it, at each lead up
/// to the most content may ask, over a field built from nothing.
fn look_ahead_answers(from: [i32; 2]) -> Vec<bool> {
    let scene = doorway(2);
    let grid = Grid::of([2, 1, 2]);
    let mut pool = built(zombie_class(), &grid, &scene);
    let goal = super::cell_at(24, 15, super::GROUND);
    let field = super::field_for(&zombie_class(), &mut pool, &grid, &scene, [2, 1, 2], goal);
    (0..=MAX_SQUEEZE_CELLS).map(|lead| narrow_ahead(&pool, &field, &grid, from, lead)).collect()
}

#[test]
fn the_look_ahead_finds_a_narrow_cell_the_route_reaches_within_its_cells_and_none_past_the_passage() {
    // The two-voxel doorway, its lane the row z = 15, narrow at x = 15 and 16; the goal beyond the wall.
    let answers = |at: [i32; 2]| look_ahead_answers(at);
    let two_before = answers([13, 15]);
    assert!(two_before[2] && !two_before[1] && !two_before[0], "two before the first narrow cell: {two_before:?}");
    let mouth = answers([14, 15]);
    assert!(mouth[1] && !mouth[0], "one before it: {mouth:?}");
    assert!(answers([15, 15])[0] && answers([16, 15])[0], "on a narrow cell");
    assert!(answers([17, 15]).iter().all(|&found| !found), "past the last narrow cell, at every lead");
    assert!(answers([6, 6]).iter().all(|&found| !found), "open ground far from the door");
    assert_eq!(two_before, answers([13, 15]), "the same answers on a rerun");
}
