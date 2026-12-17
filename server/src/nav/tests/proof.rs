//! The graph against movement: on zombie-sized fixtures, every edge the builder admits is walked by
//! `movement::step` from anchor to anchor, and no straight edge it refuses is.

use mork_core::actors::position::MorkPosition;
use mork_core::content::MorkHabitus;
use mork_core::movement::{ActorState, Collider, MoveInput, SKIN, step, step_seconds};
use mork_core::world::ChunkPos;
use mork_core::world::coords::EDGE;

use super::{Grid, Scene, anchor, built, zombie, zombie_class};
use crate::nav::{DIRECTIONS, EDGE_I, GraphPool, Places, STRAIGHT};

const TICK_HZ: u32 = 30;

/// Whether an actor of `habitus`, standing at `from`, steering straight at `to` with the strength a mob's
/// brain gives (slowing as it comes near), is on `to` at rest at some tick within four seconds.
fn walks(scene: &Scene, habitus: &MorkHabitus, from: MorkPosition, to: MorkPosition) -> bool {
    let dt = step_seconds(TICK_HZ);
    let mut state = ActorState { position: from, grounded: true, ..ActorState::default() };
    for _ in 0..(4 * TICK_HZ) {
        let [dx, dy, dz] = state.position.to(&to);
        let near = dx.hypot(dz);
        if near < 0.1 && dy.abs() < 0.03 && state.grounded {
            return true;
        }
        let wanted = (near / dt).min(habitus.walk_speed) / habitus.walk_speed;
        #[allow(clippy::cast_possible_truncation, reason = "a fraction of the full input")]
        let forward = ((wanted * 127.0).round() as i8).max(1);
        let heading = dx.atan2(dz).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a turn in 65536ths, wrapped")]
        let yaw = (heading * 65536.0).round() as u32 as u16;
        state = step(habitus, dt, &state, MoveInput { forward, yaw, ..MoveInput::default() }, scene);
    }
    false
}

/// What a fixture's proof counted.
#[derive(Debug, Default)]
struct Proof {
    /// Cells inside the window.
    cells: usize,
    /// Edges the builder admitted, each walked.
    admitted: usize,
    /// Of those, the ones that rise and the ones that drop.
    rises: usize,
    drops: usize,
    /// Cells a refused straight edge points at, each not walked to (but those past the drop limit, which is
    /// the route's policy and not movement's).
    refused: usize,
}

/// The world voxel column of a column of a place.
fn world_column(chunk: ChunkPos, column: usize) -> [i32; 2] {
    [
        chunk.x * EDGE_I + i32::try_from(column % EDGE).expect("a column"),
        chunk.z * EDGE_I + i32::try_from(column / EDGE).expect("a column"),
    ]
}

/// The place's chunk and column of a world voxel column, at the chunk layer `y`.
fn chunk_column(at: [i32; 2], y: i32) -> (ChunkPos, usize) {
    let column = usize::try_from(at[1].rem_euclid(EDGE_I) * EDGE_I + at[0].rem_euclid(EDGE_I)).expect("a column");
    (ChunkPos::new(at[0].div_euclid(EDGE_I), y, at[1].div_euclid(EDGE_I)), column)
}

/// The places `prove` holds: two by two, and two chunk layers, so that an edge over a layer boundary has its
/// target held.
const PROVED: [i32; 3] = [2, 2, 2];

/// Builds the graph of the places of `scene` and checks every cell's eight edges against movement, for the
/// cells in the window of world voxel columns 6 to 26 on both axes, in both chunk layers, and prints what it
/// counted. An admitted edge whose target is not held, or names no cell, fails the proof; the straight edges
/// not admitted are compared with the target column's cells of every held chunk layer by absolute height.
fn prove(label: &str, scene: &Scene) -> Proof {
    let (from, to) = (6, 26);
    let habitus = zombie();
    let grid = Grid::of(PROVED);
    let pool = built(zombie_class(), &grid, scene);
    let drop_layers = pool.class().drop_layers();
    let mut proof = Proof::default();
    for (slot, &chunk) in grid.chunks().iter().enumerate() {
        for column in 0..EDGE * EDGE {
            let here = world_column(chunk, column);
            if !(from..to).contains(&here[0]) || !(from..to).contains(&here[1]) {
                continue;
            }
            for cell in pool.column(slot, column) {
                proof.cells += 1;
                let start = anchor(chunk, column, cell);
                for (direction, step_to) in DIRECTIONS.iter().enumerate() {
                    let (target_chunk, target_column) =
                        chunk_column([here[0] + step_to[0], here[1] + step_to[1]], chunk.y);
                    let edge = cell.target(direction);
                    if let Some((layers, rest)) = edge {
                        let at = ChunkPos::new(target_chunk.x, chunk.y + layers, target_chunk.z);
                        let target_slot = grid.slot(at).unwrap_or_else(|| {
                            panic!("edge {direction} of the cell at {here:?} rest {} names a place not held", cell.rest)
                        });
                        let level = pool.level_of(target_slot, target_column, rest).unwrap_or_else(|| {
                            panic!("edge {direction} of the cell at {here:?} rest {} names no cell", cell.rest)
                        });
                        let there = anchor(at, target_column, &pool.column(target_slot, target_column)[level]);
                        assert!(
                            walks(scene, &habitus, start, there),
                            "movement does not walk the admitted edge {direction} from {here:?} rest {} to rest {rest}",
                            cell.rest
                        );
                        proof.admitted += 1;
                        let climbed = (at.y - chunk.y) * EDGE_I + i32::from(rest) - i32::from(cell.rest);
                        proof.rises += usize::from(climbed > 0);
                        proof.drops += usize::from(climbed < 0);
                    }
                    if direction >= STRAIGHT {
                        continue;
                    }
                    let height = chunk.y * EDGE_I + i32::from(cell.rest);
                    for layer in -1..=1 {
                        let at = ChunkPos::new(target_chunk.x, chunk.y + layer, target_chunk.z);
                        let Some(target_slot) = grid.slot(at) else { continue };
                        for other in pool.column(target_slot, target_column) {
                            let admitted = edge == Some((layer, other.rest));
                            if admitted || height - (at.y * EDGE_I + i32::from(other.rest)) > drop_layers {
                                continue;
                            }
                            assert!(
                                !walks(scene, &habitus, start, anchor(at, target_column, other)),
                                "movement walks the refused edge {direction} from {here:?} height {height} to {}",
                                at.y * EDGE_I + i32::from(other.rest)
                            );
                            proof.refused += 1;
                        }
                    }
                }
            }
        }
    }
    eprintln!("nav proof, {label}: {proof:?}");
    proof
}

/// A floor, then `solid` boxes on it.
fn on_floor(solid: &[([i32; 3], [i32; 3])]) -> Scene {
    solid.iter().fold(Scene::flat(), |scene, &(low, high)| scene.with(low, high))
}

#[test]
fn a_floor_is_walked_in_every_direction() {
    let proof = prove("floor", &Scene::flat());
    assert_eq!(proof.cells, 20 * 20, "a cell to a column");
    assert_eq!(proof.admitted, 20 * 20 * 8, "every direction of every cell");
    assert_eq!(proof.refused, 0);
}

#[test]
fn a_rise_of_one_block_is_walked_and_two_is_a_wall() {
    let one = prove("a rise of one block", &on_floor(&[([14, 4, -64], [95, 4, 95])]));
    let two = prove("a wall of two blocks", &on_floor(&[([14, 4, -64], [95, 5, 95])]));
    assert!(one.rises > 0 && one.drops > 0, "{one:?}");
    assert!(two.rises == 0 && two.drops > 0, "a wall of two blocks is dropped from and never climbed: {two:?}");
    // A one-block rise leaves cells across it joined both ways; a two-block wall refuses the cells on
    // top of it, whose rest is two layers over the floor's.
    assert!(two.refused > one.refused, "{one:?} {two:?}");
    assert!(two.refused > 0, "{two:?}");
}

#[test]
fn doorways_have_cells_on_the_lanes_the_box_fits_and_none_in_one_voxel() {
    // A wall plane at x = 15, eight layers tall, with a gap `width` voxels wide from z = 14. A cell is anchored
    // at a voxel's low corner, so the box covers the two columns either side of it: a lane is a corner
    // with the gap's columns on both sides, which a gap of one has none of, two has one (the corner
    // z = 15), and three two.
    let doorway = |width: i32| on_floor(&[([15, 4, -64], [15, 11, 13]), ([15, 4, 14 + width], [15, 11, 95])]);
    for width in [1, 2, 3] {
        let scene = doorway(width);
        let proof = prove(&format!("a doorway {width} wide"), &scene);
        let grid = Grid::of([2, 1, 2]);
        let pool = built(zombie_class(), &grid, &scene);
        for x in 15..=16 {
            for z in 12..=18 {
                let lane = (15..14 + width).contains(&z);
                assert_eq!(
                    stands_on_floor(&pool, &grid, [x, z]),
                    lane,
                    "a doorway {width} voxels wide, the cell at ({x}, {z}) on the floor"
                );
            }
        }
        assert!(proof.admitted > 0 && proof.refused > 0, "{proof:?}");
    }
}

/// Whether the column holds a cell on the fixtures' floor.
fn stands_on_floor(pool: &GraphPool, grid: &Grid, at: [i32; 2]) -> bool {
    let (chunk, column) = chunk_column(at, 0);
    let layer = u8::try_from(super::GROUND).expect("a layer");
    pool.column(grid.slot(chunk).expect("held"), column).iter().any(|cell| cell.rest == layer)
}

#[test]
fn the_graph_walks_through_a_doorway_of_two_voxels() {
    // The zombie's box fits a gap of two voxels, and its corner anchors lie on the lane through the middle.
    let scene = on_floor(&[([15, 4, -64], [15, 11, 13]), ([15, 4, 16], [15, 11, 95])]);
    let grid = Grid::of([2, 1, 2]);
    let pool = built(zombie_class(), &grid, &scene);
    let ground = u8::try_from(super::GROUND).expect("a layer");
    let edge_east = |x: i32| {
        let (chunk, column) = chunk_column([x, 15], 0);
        let cells = pool.column(grid.slot(chunk).expect("held"), column);
        let cell = cells.iter().find(|cell| cell.rest == ground).unwrap_or_else(|| panic!("no cell at x = {x}"));
        cell.target(0)
    };
    for x in 14..=16 {
        assert_eq!(edge_east(x), Some((0, ground)), "a step east through the doorway from x = {x}");
    }
    let from = MorkPosition { chunk: [0, 0, 0], offset: [6.25, super::GROUND_METRES + SKIN, 7.5] };
    let to = MorkPosition { chunk: [1, 0, 0], offset: [1.25, super::GROUND_METRES + SKIN, 7.5] };
    assert!(walks(&scene, &zombie(), from, to), "and movement walks it");
}

/// Samples the places in the window of voxels 8 to 24 on both axes on an eighth of a metre, and at the rests 4
/// to 12; where movement's box stands (rests on what is under it and overlaps nothing, as the graph's scan
/// asks), one of the four corners of the voxel column it is over has a cell at that rest. How many places stood.
fn every_standing_place_has_a_cell(scene: &Scene) -> usize {
    let habitus = zombie();
    let class = zombie_class();
    let grid = Grid::of([2, 1, 2]);
    let pool = built(class, &grid, scene);
    let collider = Collider::of(&habitus, [0, 0, 0], scene);
    let has_cell = |at: [i32; 2], rest: u8| {
        let (chunk, column) = chunk_column(at, 0);
        pool.column(grid.slot(chunk).expect("held"), column).iter().any(|cell| cell.rest == rest)
    };
    let mut stood = 0;
    // In eighths of a metre, four to a voxel: the window's voxels 8 to 24 are 32 to 96.
    for x in 32..96_i32 {
        for z in 32..96_i32 {
            for rest in 4..12_u8 {
                #[allow(clippy::cast_precision_loss, reason = "a small count of eighths")]
                let at = [x as f32 * 0.125, f32::from(rest) * 0.5 + SKIN, z as f32 * 0.125];
                let mut below = at;
                let rests = collider.slide(&mut below, 1, -0.5);
                if !rests || collider.overlaps(at) {
                    continue;
                }
                stood += 1;
                let (cx, cz) = (x.div_euclid(4), z.div_euclid(4));
                assert!(
                    [[cx, cz], [cx + 1, cz], [cx, cz + 1], [cx + 1, cz + 1]]
                        .iter()
                        .any(|&corner| has_cell(corner, rest)),
                    "the box stands at ({}, {}) m rest {rest} and no corner of its column has a cell",
                    f64::from(x) * 0.125,
                    f64::from(z) * 0.125
                );
            }
        }
    }
    stood
}

#[test]
fn every_place_the_box_stands_has_a_cell_at_a_corner_of_its_column() {
    let doorway = |width: i32| on_floor(&[([15, 4, -64], [15, 11, 13]), ([15, 4, 14 + width], [15, 11, 95])]);
    let scenes = [
        ("a floor", Scene::flat()),
        ("a rise", on_floor(&[([14, 4, -64], [95, 4, 95])])),
        ("a pillar", on_floor(&[([15, 4, 15], [15, 11, 15])])),
        ("an inside corner", on_floor(&[([15, 4, 15], [15, 11, 24]), ([15, 4, 15], [24, 11, 15])])),
        ("a doorway of one", doorway(1)),
        ("a doorway of two", doorway(2)),
        ("a doorway of three", doorway(3)),
        ("a staircase of two", on_floor(&flight(10, 14, 2, 1, 6, 1))),
    ];
    for (label, scene) in scenes {
        let stood = every_standing_place_has_a_cell(&scene);
        eprintln!("nav standing, {label}: {stood} places");
        assert!(stood > 0, "{label}");
    }
}

#[test]
fn corners_are_cut_only_where_the_box_clears_them() {
    // A pillar, and an inside corner of two walls.
    let pillar = prove("a pillar", &on_floor(&[([15, 4, 15], [15, 11, 15])]));
    let inside = prove("an inside corner", &on_floor(&[([15, 4, 15], [15, 11, 24]), ([15, 4, 15], [24, 11, 15])]));
    assert!(pillar.admitted > 0 && pillar.refused > 0, "{pillar:?}");
    assert!(inside.admitted > 0 && inside.refused > 0, "{inside:?}");
}

/// A flight of `count` steps along +x from x = `at`, `treads` voxels deep and `width` voxels wide from
/// z = `z`, the first `first` layers over the floor and each a layer higher than the last.
fn flight(at: i32, z: i32, width: i32, treads: i32, count: i32, first: i32) -> Vec<([i32; 3], [i32; 3])> {
    (0..count)
        .map(|step| {
            ([at + step * treads, 4, z], [at + step * treads + treads - 1, 4 + first + step - 1, z + width - 1])
        })
        .collect()
}

#[test]
fn whole_block_staircases_are_walked_up_and_down() {
    // One tread to a block and two, one, two and three voxels wide; the walk down is the same graph's other edges.
    for (width, treads) in [(1, 1), (2, 1), (2, 2), (3, 1), (3, 2)] {
        let scene = on_floor(&flight(10, 14, width, treads, 6, 1));
        let proof = prove(&format!("a staircase {width} wide, {treads} voxel treads"), &scene);
        assert!(proof.rises > 0 && proof.drops > 0 && proof.refused > 0, "width {width} treads {treads}: {proof:?}");
    }
}

#[test]
fn a_staircase_that_turns_is_walked_up_and_down() {
    // A flight along +x, a landing, and a flight along +z on its far side.
    let mut blocks = flight(10, 12, 3, 1, 4, 1);
    blocks.push(([14, 4, 12], [16, 4 + 3, 14]));
    blocks.extend((0..4).map(|step| ([14, 4, 15 + step], [16, 4 + 4 + step, 15 + step])));
    let proof = prove("a staircase that turns", &on_floor(&blocks));
    assert!(proof.admitted > 0 && proof.refused > 0, "{proof:?}");
}

#[test]
fn a_drop_within_the_limit_is_walked_down_and_one_past_it_is_left_out() {
    // Platforms two and three layers over the floor (1 m and the 1.5 m limit) are stepped off by walking, and
    // one of four layers (2 m) has no edge down at all.
    let low = prove("a drop of two blocks", &on_floor(&[([-64, 4, -64], [15, 5, 95])]));
    let limit = prove("a drop of three blocks, the limit", &on_floor(&[([-64, 4, -64], [15, 6, 95])]));
    assert!(low.drops > 0 && limit.drops > 0 && low.rises == 0 && limit.rises == 0, "{low:?} {limit:?}");
    // The platform ends at x = 15 and a box anchored at the corner x = 16 still rests on it (rest 8): the step
    // down is from x = 16 to x = 17, at rest 4, four layers.
    let scene = on_floor(&[([-64, 4, -64], [15, 7, 95])]);
    let proof = prove("a drop of four blocks", &scene);
    assert_eq!(proof.drops, 0, "no edge of the window drops: {proof:?}");
    let grid = Grid::of([2, 1, 2]);
    let pool = built(zombie_class(), &grid, &scene);
    let cell_at = |x: i32, rest: u8| {
        let (chunk, column) = chunk_column([x, 20], 0);
        let cells = pool.column(grid.slot(chunk).expect("held"), column);
        *cells.iter().find(|cell| cell.rest == rest).unwrap_or_else(|| panic!("no cell at x = {x} rest {rest}"))
    };
    let (edge, below) = (cell_at(16, 8), cell_at(17, 4));
    assert!(edge.target(0).is_none(), "no step down from x = 16 to x = 17");
    assert!((0..8).all(|direction| edge.target(direction).is_none_or(|(_, rest)| rest >= 8)), "no way down");
    assert!(below.target(1).is_none(), "no step up from x = 17 to x = 16");
}

#[test]
fn a_rise_and_a_drop_are_walked_across_a_chunk_face_and_a_chunk_layer() {
    // Ground at rest 15 up to x = 16, and a layer higher from x = 17: the box anchored at the corner x = 17
    // rests on the higher ground (rest 16, which is rest 0 of the chunk layer over), the one at x = 16 (the first
    // column of the next chunk) and the one at x = 15 (the last of its chunk) rest at 15. The edges between
    // them leave the chunk, and then its layer.
    let scene = Scene::solid_layers(&[]).with([-64, -64, -64], [16, 14, 95]).with([17, -64, -64], [95, 15, 95]);
    let proof = prove("a rise of a layer across a chunk face and layer", &scene);
    assert!(proof.rises > 0 && proof.drops > 0, "{proof:?}");
    let grid = Grid::of(PROVED);
    let pool = built(zombie_class(), &grid, &scene);
    let find = |chunk_x: i32, chunk_y: i32, x: i32, rest: u8| {
        let (chunk, column) = chunk_column([x, 10], chunk_y);
        assert_eq!(chunk.x, chunk_x);
        let cells = pool.column(grid.slot(chunk).expect("held"), column);
        *cells.iter().find(|cell| cell.rest == rest).unwrap_or_else(|| panic!("no cell at x = {x} rest {rest}"))
    };
    let (before, low, high) = (find(0, 0, 15, 15), find(1, 0, 16, 15), find(1, 1, 17, 0));
    assert_eq!(before.target(0), Some((0, 15)), "over the chunk face, level");
    assert_eq!(low.target(0), Some((1, 0)), "up and over the layer, from rest 15 to rest 0 of the layer above");
    assert_eq!(high.target(1), Some((-1, 15)), "and back down");
}

#[test]
fn a_diagonal_does_not_lift_twice_in_one_sample() {
    // From the cell at the corner (10, 10), whose box covers the columns 9 and 10: a block in the next column
    // in x (11, 10) and a stack of two diagonally past it (11, 11). The straight edges are walked, the first
    // lifting the block; the diagonal's box meets both and would lift the stack's two in a single sample,
    // which is more than the step.
    let scene = on_floor(&[([11, 4, 10], [11, 4, 10]), ([11, 4, 11], [11, 5, 11])]);
    let grid = Grid::of([2, 1, 2]);
    let pool = built(zombie_class(), &grid, &scene);
    let (chunk, column) = chunk_column([10, 10], 0);
    let cells = pool.column(grid.slot(chunk).expect("held"), column);
    let cell = cells.iter().find(|cell| i32::from(cell.rest) == super::GROUND).expect("a cell on the floor");
    assert!(cell.target(0).is_some() && cell.target(2).is_some(), "the straight edges are there: {cell:?}");
    assert!(cell.target(4).is_none(), "the diagonal that would lift twice is not: {cell:?}");
    prove("a corner that lifts twice", &scene);
}
