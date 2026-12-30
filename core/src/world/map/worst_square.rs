//! The dearest lawful buildings for one square (task/square-table): a building library that passes the load's
//! own check and a map that passes `MapContent::validate`, so that `SquareSlots::make` places them as it
//! places the game's.
//!
//! Every place reaches as far as one may (320 voxels) and asks for its building at the finest plot step that
//! still keeps its plots within their limit (40: at most 256 plots, four nudged spots each). Its building is as
//! wide and deep as the load admits (128 by 128 voxels), with 64 ways out: the footprint's columns are what a
//! try costs (storeys above the first change nothing a try does), and an entrance's strip what a try that
//! passes the ground costs. Lone buildings are asked for by nearly every plot (`MAX_LONE_DENSITY`), at their
//! widest (`WIDEST_LONE`: with its gates' approaches it takes `MAX_LONE_SIDE`, which the load holds a lone plan
//! to). Where tries fail ([`Fails`]),
//! every spot of every plot is tried. The ground is flat, as ground that steps ends most tries at their first
//! columns.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::worst_batch::{flat_spec, surface_blocks};
use super::{MAX_LONE_SIDE, Map, Square};
use crate::content::{
    Axis, Band, BuildingCapacities, BuildingPlan, BuildingsContent, ChimneyDef, Dir, FoundationDef, LayoutDef,
    LetterDef, LookDef, MAX_BUILDING_LIBRARY_BYTES, PlaceBuildingsContent, PlaceContent, PorchDef, RoofDef, SlabDef,
    StoreyDef,
};
use crate::world::buildings::CompiledLibrary;

/// The widest a building may be, and the widest the walls of a lone one may with a gate on every side, whose
/// approaches of 2 its padded side counts.
pub const WIDEST_BUILDING: u16 = 128;
/// Times taken when it was `MAX_LONE_SIDE` are of a larger building, and stand as upper bounds.
pub const WIDEST_LONE: u16 = MAX_LONE_SIDE as u16 - 4;
const PLOT_STEP: i32 = 40;
const PLACE_RADIUS: i32 = 320;
const WALL: &str = "wall";
/// Doors a side where a building has the most: 64 round it.
const DOORS_A_SIDE: usize = 16;

/// A building's ways out: a gate along each side, or as many as a building may have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Openings {
    FourGates,
    /// For a side of 128 only, as fewer voxels do not hold them.
    SixtyFour,
}

/// Whose tries fail at the last of their entrances, after the others are paid for: two of its openings lie
/// against each other, so their strips collide, and no such building stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fails {
    Nothing,
    Lone,
    Everything,
}

/// What the worst square's buildings are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    /// Voxels a side of a place's building.
    pub side: u16,
    pub openings: Openings,
    pub fails: Fails,
    /// Whether they have [`put_outworks`].
    pub outworks: bool,
}

impl Shape {
    /// The dearest found where the places' buildings stand. A function, as an associated constant of a type
    /// would go into the C header.
    #[must_use]
    pub const fn standing() -> Self {
        Self { side: WIDEST_BUILDING, openings: Openings::SixtyFour, fails: Fails::Nothing, outworks: false }
    }

    /// The same where tries fail late.
    #[must_use]
    pub const fn failing() -> Self {
        Self { fails: Fails::Everything, ..Self::standing() }
    }
}

/// The cells of one side that are openings, by their letter, from corner to corner.
fn side_of(n: usize, openings: Openings, blocked: bool) -> Vec<char> {
    let mut cells = vec!['#'; n];
    match openings {
        Openings::FourGates => {
            cells[2..n - 2].fill('G');
            if blocked {
                cells[n - 4..n - 2].fill('H');
            }
        }
        Openings::SixtyFour => {
            // Even widths with a metre of wall between, the first ones two voxels wider.
            let free = n - 4 - 2 * (DOORS_A_SIDE - 1);
            let width = (free / DOORS_A_SIDE) & !1;
            let wider = (free - DOORS_A_SIDE * width) / 2;
            let mut at = 2;
            for door in 0..DOORS_A_SIDE {
                let w = width + if door < wider { 2 } else { 0 };
                if blocked && door == DOORS_A_SIDE - 2 {
                    // The last door but one, and the wall after it, become a second opening against the last:
                    // as many openings as before.
                    cells[at..at + w + 2].fill('H');
                } else {
                    cells[at..at + w].fill('G');
                }
                at += w + 2;
            }
        }
    }
    cells
}

/// One plan of `side` by `side` voxels. A blocked one has its two openings that collide on the last side
/// that a try looks at.
fn plan(side: u16, openings: Openings, blocked: bool) -> BuildingPlan {
    let wall = || vec![Band { from: 0, to: 6, role: WALL.into() }];
    let n = usize::from(side);
    let (open, last) = (side_of(n, openings, false), side_of(n, openings, blocked));
    let rows = (0..n)
        .map(|z| {
            (0..n)
                .map(|x| match (x == 0 || x == n - 1, z == 0 || z == n - 1) {
                    (true, true) => '#',
                    (true, false) => {
                        if x == n - 1 {
                            last[z]
                        } else {
                            open[z]
                        }
                    }
                    (false, true) => open[x],
                    (false, false) => '.',
                })
                .collect()
        })
        .collect();
    let gate = || LetterDef::Gate { height: 4, above: vec![Band { from: 4, to: 6, role: WALL.into() }] };
    let mut letters = BTreeMap::from([
        ('#'.to_string(), LetterDef::Column { bands: wall() }),
        ('.'.to_string(), LetterDef::Column { bands: Vec::new() }),
        ('G'.to_string(), gate()),
    ]);
    if blocked {
        // Of another height, as a load reads cells of one kind and height side by side as one opening.
        letters.insert('H'.to_string(), LetterDef::Gate { height: 6, above: Vec::new() });
    }
    let roof = RoofDef::Flat { parapet_height: 0, parapet_role: WALL.into(), bulkhead: None };
    let layout = LayoutDef { weight: 1, storeys: vec!["ground".into()], roof };
    let look = LookDef { weight: 1, blocks: BTreeMap::from([(WALL.into(), "m:s0".into())]), trim: None };
    BuildingPlan {
        width: side,
        depth: side,
        storey_height: 6,
        allow_mirror: false,
        front: Dir::Pz,
        slab: SlabDef { depth: 1, role: WALL.into() },
        foundation: FoundationDef { max_depth: 8, role: WALL.into() },
        stretches: BTreeMap::new(),
        letters,
        storeys: BTreeMap::from([("ground".into(), StoreyDef { rows })]),
        layouts: BTreeMap::from([("one".into(), layout)]),
        looks: BTreeMap::from([("one".into(), look)]),
        porch: None,
        chimney: None,
        trim: None,
    }
}

/// Puts a porch before one door of every plan, or before a gate where it has no door, and a chimney on one of its
/// walls, a gable where the roof has any. For timing only: a load would refuse some of them, as what they stand
/// before is not looked at, and they are of the slab's block, posts too.
///
/// # Panics
///
/// If a plan has no door or gate that every layout's ground storey has in its outer walls.
pub fn put_outworks(content: &mut BuildingsContent) {
    for (name, plan) in &mut content.plans {
        let grounds: Vec<_> = plan.layouts.values().map(|layout| &plan.storeys[&layout.storeys[0]]).collect();
        let is_door = |letter: &str| matches!(plan.letters[letter], LetterDef::Door { .. });
        let door = plan
            .letters
            .iter()
            .filter(|(_, def)| matches!(def, LetterDef::Door { .. } | LetterDef::Gate { .. }))
            .map(|(letter, _)| letter)
            .filter(|letter| grounds.iter().all(|ground| !ground.outer_runs(letter).is_empty()))
            .max_by_key(|letter| (is_door(letter), grounds[0].outer_runs(letter)[0].0 == plan.front))
            .unwrap_or_else(|| panic!("{name} has no way out"))
            .clone();
        let ridge = plan.layouts.values().find_map(|layout| match layout.roof {
            RoofDef::Pitched { ridge_along, .. } => Some(ridge_along),
            RoofDef::Flat { .. } => None,
        });
        let (side, wall) = if ridge == Some(Axis::Z) { (Dir::Pz, plan.width) } else { (Dir::Px, plan.depth) };
        let role = plan.slab.role.clone();
        plan.porch = Some(PorchDef {
            door,
            before: 2,
            after: 6,
            posts: vec![0, 5, 9],
            height: 4,
            deck_role: role.clone(),
            post_role: role.clone(),
        });
        plan.chimney = Some(ChimneyDef { side, span: [wall / 2 - 2, wall / 2 + 2], shoulder: 5, role });
    }
}

/// The library of a place's building and a lone one no wider than a lone one may be, checked as a load
/// checks it.
fn library(shape: Shape) -> Arc<CompiledLibrary> {
    let Shape { side, openings, fails, outworks } = shape;
    // A porch reaches a voxel further than a gate's landing, and the openings want an even width.
    let widest_lone = if outworks { WIDEST_LONE - 2 } else { WIDEST_LONE };
    let lone = side.min(widest_lone);
    let mut content = BuildingsContent {
        capacities: BuildingCapacities {
            plans: 2,
            storeys: 2,
            layouts: 2,
            looks: 2,
            letters_per_plan: 4,
            max_footprint: WIDEST_BUILDING,
            max_storeys: 1,
            max_doors: 64,
            max_variants_per_plan: 4,
            max_placed_buildings: 65_536,
        },
        plans: BTreeMap::from([
            ("m:hall".into(), plan(side, openings, fails == Fails::Everything)),
            ("m:lone".into(), plan(lone, openings, fails != Fails::Nothing)),
        ]),
        trim_colours: BTreeMap::new(),
    };
    let blocks = surface_blocks();
    content.validate_against_blocks(&blocks).expect("a load admits the worst buildings");
    if outworks {
        put_outworks(&mut content);
    }
    Arc::new(CompiledLibrary::try_compile(&content, &blocks, MAX_BUILDING_LIBRARY_BYTES).expect("within the library"))
}

/// The lawful map whose every place and lone plot asks for those buildings.
#[must_use]
pub fn map(shape: Shape) -> Map {
    let mut content = flat_spec();
    for country in content.countries.values_mut() {
        country.settled = 255;
        // Flat to the voxel: ground that steps ends most tries at their first columns.
        (country.base, country.octaves, country.push) = (0, [0; 4], 0);
    }
    let places: &mut BTreeMap<String, PlaceContent> = content.places.as_mut().expect("places");
    for place in places.values_mut() {
        place.level_radius = PLACE_RADIUS;
        place.buildings = Some(PlaceBuildingsContent {
            plot_step: PLOT_STEP,
            max_buildings: u16::try_from(super::MAX_PLACE_BUILDINGS).expect("a small limit"),
            main_road_reach: 0,
            along_road: BTreeMap::new(),
            plans: BTreeMap::from([("m:hall".into(), 1)]),
        });
    }
    for lone in content.lone.as_mut().expect("lone").values_mut() {
        lone.plan = "m:lone".into();
    }
    content.validate().expect("lawful worst-square map");
    let roles = super::Layers { surface: 1, subsoil: 1 };
    let walk = Some(crate::movement::facets::Limit::FIFTY_DEGREES);
    content.resolve(&surface_blocks(), library(shape), roles, walk).expect("resolve worst-square map")
}

/// The square of each shape whose placement is dearest by the guard's prices on that shape's own map, among the
/// 576 squares of seeds 1 to 4 and 96 to 107 either way: not over the 251 maps of `costliest::CASES`, and not
/// shown to be the dearest there is. As `(seed, square)`.
pub const STANDING_AT: (u64, Square) = (3, [97, 101]);
pub const FAILING_AT: (u64, Square) = (3, [97, 101]);
/// Tries of the standing square refused at its access and its gap to others, and those that stood.
pub const STANDING_ENDS: [u64; 3] = [125, 287, 229];
/// Tries of the failing square refused at their access and at their strips, and those that stood.
pub const FAILING_ENDS: [u64; 3] = [127, 1199, 0];

#[cfg(test)]
mod tests {
    use super::*;

    /// Fails, in [`map`], if a load refuses the maps the bench times.
    #[test]
    fn the_worst_maps_are_content_a_load_admits() {
        for shape in [Shape::standing(), Shape::failing()] {
            for outworks in [false, true] {
                assert!(map(Shape { outworks, ..shape }).lone.is_some());
            }
        }
    }
}
