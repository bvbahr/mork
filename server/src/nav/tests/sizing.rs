//! Sizing: the slabs fit a saturated legal world, a world past a bound is refused at load, and the footprint
//! counted is the footprint made.

use mork_core::content::{ServerLocal, SharedContent};
use mork_core::world::ChunkPos;

use super::{COSTS, Grid, Scene, built, cell_at, field_for, zombie_class};
use crate::nav::field::{StartError, UNREACHED};
use crate::nav::sizing::MAX_CLASSES;
use crate::nav::{
    BodyClass, BodyClasses, COLUMNS, EdgeCosts, Field, FieldBox, FieldBuild, GraphPool, NavLimits, NavSizing, Progress,
    SizingError,
};

const EXTENT: [i32; 3] = [2, 1, 2];

fn limits() -> NavLimits {
    NavLimits { places: 4, field_box: EXTENT, fields: 2 }
}

#[test]
fn a_saturated_legal_fixture_builds_every_graph_and_field_in_its_slabs() {
    // Floors every five layers, so that every column of every place holds the most cells its body's height
    // allows (a support voxel and the box's clearance over it): four levels for the zombie.
    let class = zombie_class();
    let levels = class.levels();
    assert_eq!(levels, 4);
    let scene = Scene::solid_layers(&[-1, 4, 9, 14]);
    let grid = Grid::of(EXTENT);
    let mut pool = built(class, &grid, &scene);
    for slot in 0..grid.chunks().len() {
        assert_eq!(pool.cell_count(slot), class.cells_per_place(), "place {slot} holds the most cells it can");
    }
    // Every cell is reached by the field of one of the four levels, and none by two, in the one slab.
    let places = usize::try_from(EXTENT.iter().product::<i32>()).expect("a count");
    let mut reached = vec![0; places * class.cells_per_place()];
    for layer in [0, 5, 10, 15] {
        let field = field_for(&class, &mut pool, &grid, &scene, EXTENT, cell_at(10, 10, layer));
        for (seen, &cost) in reached.iter_mut().zip(field.costs()) {
            *seen += i32::from(cost != UNREACHED);
        }
    }
    assert!(reached.iter().all(|&seen| seen == 1), "each cell is on one level's plane");

    let classes = BodyClasses::of([class]);
    let sizing = NavSizing::new(&classes, limits()).expect("a legal world");
    assert_eq!(pool.allocated_bytes(), sizing.class(0).graphs);
}

#[test]
fn what_sizing_counts_is_what_the_slabs_take() {
    let class = zombie_class();
    let classes = BodyClasses::of([class]);
    let sizing = NavSizing::new(&classes, limits()).expect("a legal world");
    let grid_places = limits().places;
    assert_eq!(GraphPool::new(class, grid_places).allocated_bytes(), sizing.class(0).graphs);
    assert_eq!(Field::new(&class, sizing.box_places()).allocated_bytes(), sizing.class(0).field);
    assert_eq!(FieldBuild::new(&class, sizing.box_places()).allocated_bytes(), sizing.class(0).build);
    // Three slabs of a cell each, a bucket for every key an edge can queue (a key rises by at most the edge's cost and
    // the least a diagonal column costs, which a drawn build adds where the edge leads away), and a bit for every
    // column of the box, for what a build has read.
    let ring = class.max_edge_cost() + class.least_apart()[1] + 1;
    let cells = sizing.box_places() * class.cells_per_place();
    assert_eq!(
        sizing.class(0).build,
        (3 * cells + ring as usize) * size_of::<u32>() + sizing.box_places() * COLUMNS / 8
    );
    assert_eq!(
        sizing.bytes(),
        sizing.class(0).graphs + limits().fields * sizing.class(0).field + sizing.class(0).build
    );
}

fn refused(change: impl FnOnce(&mut BodyClass, &mut NavLimits)) -> SizingError {
    let (mut class, mut limits) = (zombie_class(), limits());
    change(&mut class, &mut limits);
    NavSizing::new(&BodyClasses::of([class]), limits).expect_err("a world past a bound")
}

#[test]
fn a_world_past_a_bound_is_refused_at_load_and_never_grown() {
    assert_eq!(refused(|class, _| class.drop_limit_m = 8.0), SizingError::DropLimit { class: 0 }, "a drop of a chunk");
    assert_eq!(refused(|class, _| class.drop_limit_m = f32::NAN), SizingError::DropLimit { class: 0 });
    assert_eq!(refused(|class, _| class.habitus.step_height = 8.0), SizingError::Step { class: 0 });
    assert_eq!(refused(|_, limits| limits.fields = 0), SizingError::Empty);
    assert_eq!(refused(|_, limits| limits.field_box = [2, 0, 2]), SizingError::Empty);
    assert_eq!(
        refused(|class, limits| {
            class.costs = EdgeCosts { walk: u16::MAX, diagonal: u16::MAX, rise: u16::MAX, drop: u16::MAX };
            limits.field_box = [100, 100, 100];
        }),
        SizingError::Costs { class: 0 },
        "costs that could overflow a field's"
    );
    let nine = (0..9).map(|walk| BodyClass { costs: EdgeCosts { walk: 10 + walk, ..COSTS }, ..zombie_class() });
    assert_eq!(
        NavSizing::new(&BodyClasses::of(nine), limits()).expect_err("nine classes"),
        SizingError::TooManyClasses
    );
    assert_eq!(NavSizing::new(&BodyClasses::of([]), limits()).expect_err("none"), SizingError::NoClasses);

    // And a field is not grown for a box it was not sized for.
    let class = zombie_class();
    let mut build = FieldBuild::new(&class, 4);
    assert_eq!(build.start(Grid::field_box([3, 1, 2]), cell_at(10, 10, 4)), Err(StartError::BoxTooLarge));
    assert_eq!(build.start(Grid::field_box([2, 1, 2]), cell_at(40, 10, 4)), Err(StartError::GoalOutside));
}

#[test]
fn classes_are_shared_only_between_bodies_that_are_alike() {
    let zombie = zombie_class();
    let wider = BodyClass { habitus: super::habitus_of(0.4, 1.8, 0.6), ..zombie };
    let costlier = BodyClass { costs: EdgeCosts { rise: 40, ..COSTS }, ..zombie };
    let classes = BodyClasses::of([zombie, zombie, wider, costlier, zombie]);
    assert_eq!(classes.len(), 3);
    assert_eq!(classes.class_of(&wider), Some(1));
}

#[test]
fn the_footprint_at_the_demo_content_defaults() {
    let folder = mork_test_support::content::compiled("demo-zombie");
    let shared = SharedContent::load(&folder).expect("the demo set loads");
    let ServerLocal { server, .. } = ServerLocal::load(&folder, &shared).expect("the demo set's server files load");
    let config = server.config();
    let (horizontal, vertical) = config.world.sim_reach_chunks();
    let field_box = [2 * horizontal + 1, 2 * vertical + 1, 2 * horizontal + 1];
    let places = config.world.resident_per_player() as usize * config.capacity.players as usize;
    let sizing = NavSizing::new(
        &BodyClasses::of([zombie_class()]),
        NavLimits { places, field_box, fields: config.capacity.players as usize },
    )
    .expect("the defaults are legal");
    let class = sizing.class(0);
    eprintln!(
        "nav footprint, one class: {places} places, {} players, field box {field_box:?} ({} places): \
         graph {} B a place, {} B in all; field {} B each, {} B for {} of them; build {} B; total {} B",
        config.capacity.players,
        sizing.box_places(),
        class.graph_per_place,
        class.graphs,
        class.field,
        class.field * config.capacity.players as usize,
        config.capacity.players,
        class.build,
        sizing.bytes(),
    );
}

#[test]
fn eight_classes_and_every_field_slot_at_once_take_exactly_what_sizing_counts() {
    // Eight distinct classes, each with its graphs saturated, its build slab, and every declared field slot
    // holding a complete field, all alive at once: the bytes the slabs hold are the bytes counted.
    let scene = Scene::solid_layers(&[-1, 4, 9, 14]);
    let grid = Grid::of(EXTENT);
    let bodies = (0..8u16).map(|more| BodyClass { costs: EdgeCosts { walk: 10 + more, ..COSTS }, ..zombie_class() });
    let classes = BodyClasses::of(bodies);
    assert_eq!(classes.len(), MAX_CLASSES);
    let layers = [0, 5, 10, 15];
    let limits = NavLimits { places: grid.chunks().len(), field_box: EXTENT, fields: layers.len() };
    let sizing = NavSizing::new(&classes, limits).expect("a legal world");

    let mut held = Vec::new();
    for index in 0..classes.len() {
        let class = *classes.get(index);
        let mut pool = built(class, &grid, &scene);
        for slot in 0..grid.chunks().len() {
            assert_eq!(pool.cell_count(slot), class.cells_per_place(), "class {index} place {slot} is saturated");
        }
        let mut build = FieldBuild::new(&class, sizing.box_places());
        let mut fields: Vec<Field> = layers.iter().map(|_| Field::new(&class, sizing.box_places())).collect();
        for (field, layer) in fields.iter_mut().zip(layers) {
            build.start(Grid::field_box(EXTENT), cell_at(10, 10, layer)).expect("the goal is in the box");
            let mut budget = u32::MAX;
            assert_eq!(build.advance(&mut pool, &grid, &scene, &mut budget), Progress::Done);
            build.finish_into(field);
            assert!(field.costs().contains(&0), "class {index}: a complete field of its goal");
        }
        let class_bytes =
            pool.allocated_bytes() + build.allocated_bytes() + fields.iter().map(Field::allocated_bytes).sum::<usize>();
        assert_eq!(Some(class_bytes), sizing.class(index).total(layers.len()), "class {index}");
        held.push((pool, build, fields));
    }
    let allocated: usize = held
        .iter()
        .map(|(pool, build, fields)| {
            pool.allocated_bytes() + build.allocated_bytes() + fields.iter().map(Field::allocated_bytes).sum::<usize>()
        })
        .sum();
    assert_eq!(allocated, sizing.bytes(), "every slab of every class, together");
}

#[test]
fn arithmetic_that_overflows_is_refused_before_anything_is_made() {
    let box_of = |field_box: [i32; 3]| refused(move |_, limits| limits.field_box = field_box);
    // A product of exactly 2^64 places, which wraps to none on a 64-bit target.
    assert_eq!(box_of([1 << 22, 1 << 22, 1 << 20]), SizingError::TooLarge);
    // Places past an i32, which numbers them.
    assert_eq!(box_of([1 << 16, 1 << 16, 1]), SizingError::TooLarge);
    // Cells past the queue's u32 index, though the places fit.
    assert_eq!(box_of([1 << 10, 1 << 10, 1 << 9]), SizingError::TooLarge, "cells past a u32");
    assert_eq!(refused(|_, limits| limits.places = usize::MAX), SizingError::TooLarge, "graph bytes");
    assert_eq!(refused(|_, limits| limits.fields = usize::MAX), SizingError::TooLarge, "field bytes");
    // Sums that fit a usize but not one allocation (isize::MAX bytes), which would panic when made: the
    // graph's cell slab alone is 10,240 bytes a place.
    assert_eq!(refused(|_, limits| limits.places = 1 << 50), SizingError::TooLarge, "a graph slab past isize");
    assert_eq!(refused(|_, limits| limits.fields = usize::MAX / 4), SizingError::TooLarge, "the sum of them");
    // A field is not started for a box whose places overflow, and nothing is allocated for it.
    let class = zombie_class();
    let mut build = FieldBuild::new(&class, 4);
    let huge = FieldBox { origin: ChunkPos::new(0, 0, 0), extent: [1 << 22, 1 << 22, 1 << 20] };
    assert_eq!(build.start(huge, cell_at(10, 10, 4)), Err(StartError::BoxTooLarge));
}

#[test]
fn a_step_that_costs_nothing_is_refused_at_load() {
    assert_eq!(refused(|class, _| class.costs.walk = 0), SizingError::ZeroCost { class: 0 });
    assert_eq!(refused(|class, _| class.costs.diagonal = 0), SizingError::ZeroCost { class: 0 });
}
