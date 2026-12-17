//! An edit against the graphs it changes: the places `edit_region` names hold every graph that a change of the
//! voxel can alter, wherever the cell whose edge reads it stands.

use super::{Grid, Scene, built, zombie_class};
use crate::nav::{COLUMNS, Cell, Places, edit_region};

/// Every cell of every graph of `grid` over `scene`, by place.
fn cells(grid: &Grid, scene: &Scene) -> Vec<Vec<Cell>> {
    let pool = built(zombie_class(), grid, scene);
    grid.chunks()
        .iter()
        .map(|&chunk| {
            let slot = grid.slot(chunk).expect("held");
            (0..COLUMNS).flat_map(|column| pool.column(slot, column).iter().copied()).collect()
        })
        .collect()
}

/// A slab at layer 16 (rest 17, the second layer of the chunk layer over) that ends before column `edge`, and
/// a pad of ground at layer 13 (rest 14, in the chunk layer under) two voxels wide from `edge` on and in the
/// rows `row - 1` and `row`, the body's footprint, so that taking the last voxel of it takes the landing: a maximum drop of three
/// blocks, the class's limit, that crosses a chunk layer, with the landing's support in the lower and the source
/// of the edge in the upper. The pad's voxels in `gone` are air.
fn maximum_drop(edge: i32, row: i32, gone: &[[i32; 3]]) -> Scene {
    let mut scene = Scene::solid_layers(&[])
        .with([-64, 16, -64], [edge - 1, 16, 95])
        .with([edge, 13, row - 1], [edge + 1, 13, row]);
    for &voxel in gone {
        scene = scene.without(voxel);
    }
    scene
}

#[test]
fn an_edit_of_the_landing_of_a_maximum_drop_is_reached_by_the_places_of_its_source_across_a_chunk_layer() {
    let grid = Grid::of([2, 3, 2]);
    let class = zombie_class();
    assert_eq!(class.drop_layers(), 3, "the drop is the class's limit");
    // The pad in the middle of a chunk, and across a chunk face in x and in z. Its four voxels are taken out one
    // by one, in each order's last place: only the last takes the landing from the box, so it is the edit whose
    // places must reach the source.
    for (edge, row) in [(24, 8), (15, 8), (24, 16), (15, 16)] {
        let pad: Vec<[i32; 3]> =
            [(edge, row - 1), (edge, row), (edge + 1, row - 1), (edge + 1, row)].map(|(x, z)| [x, 13, z]).to_vec();
        let mut moved_the_upper_graph = false;
        for last in 0..pad.len() {
            let others: Vec<[i32; 3]> =
                pad.iter().enumerate().filter(|&(at, _)| at != last).map(|(_, &voxel)| voxel).collect();
            let before = cells(&grid, &maximum_drop(edge, row, &others));
            let after = cells(&grid, &maximum_drop(edge, row, &pad));
            let (low, high) = edit_region(&class, pad[last]);
            for (place, &chunk) in grid.chunks().iter().enumerate() {
                if before[place] == after[place] {
                    continue;
                }
                moved_the_upper_graph |= chunk.y == 1;
                let reached = (low.x..=high.x).contains(&chunk.x)
                    && (low.y..=high.y).contains(&chunk.y)
                    && (low.z..=high.z).contains(&chunk.z);
                assert!(reached, "removing {:?} changes the graph of {chunk:?}, outside {low:?}..{high:?}", pad[last]);
            }
        }
        assert!(moved_the_upper_graph, "the landing's removal changes a graph of the layer over, as the test needs");
    }
}
