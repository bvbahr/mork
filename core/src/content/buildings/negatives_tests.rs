use std::collections::BTreeMap;

use mork_test_support::wall::Stopwatch;

use super::*;
use crate::content::tests_support::test_shared;
use crate::world::buildings::{ExpandedVariant, VariantKey, enumerate_stretches};

fn band(from: u8, to: u8, role: &str) -> Band {
    Band { from, to, role: role.to_owned() }
}

fn col(bands: Vec<Band>) -> LetterDef {
    LetterDef::Column { bands }
}

fn door(open_toward: Dir, hinge_toward: Dir, above: Vec<Band>) -> LetterDef {
    LetterDef::Door { height: 4, open_toward, hinge_toward, role: "door".to_owned(), above }
}

fn stair(rise: u8, ascend: Dir) -> LetterDef {
    LetterDef::Stair { rise, ascend, role: "stair".to_owned() }
}

fn ladder(facing: Dir) -> LetterDef {
    LetterDef::Ladder { facing, role: "ladder".to_owned() }
}

fn storey(rows: &[&str]) -> StoreyDef {
    StoreyDef { rows: rows.iter().map(|&r| r.to_owned()).collect() }
}

fn blocks_map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|&(k, v)| (k.to_owned(), v.to_owned())).collect()
}

fn replace_char(rows: &mut [String], x: usize, z: usize, ch: char) {
    let mut chars: Vec<char> = rows[z].chars().collect();
    chars[x] = ch;
    rows[z] = chars.into_iter().collect();
}

fn test_hut_plan() -> BuildingPlan {
    let mut letters = BTreeMap::new();
    letters.insert("#".into(), col(vec![band(0, 6, "outer")]));
    letters.insert(".".into(), col(vec![]));
    letters.insert("w".into(), col(vec![band(0, 2, "sill"), band(2, 4, "window"), band(4, 6, "outer")]));
    letters.insert("D".into(), door(Dir::Nz, Dir::Px, vec![band(4, 6, "outer")]));

    let mut storeys = BTreeMap::new();
    storeys.insert(
        "ground".into(),
        storey(&["########", "#......#", "#......w", "#......w", "#......#", "#......#", "#......#", "##DD####"]),
    );

    let mut layouts = BTreeMap::new();
    layouts.insert(
        "single".into(),
        LayoutDef {
            weight: 1,
            storeys: vec!["ground".into()],
            roof: RoofDef::Pitched {
                ridge_along: Axis::X,
                rise: 1,
                run: 1,
                overhang: 1,
                roof_role: "roof".into(),
                gable_role: "gable".into(),
                eave_role: "outer".into(),
                accessible: false,
                loft_windows: BTreeMap::new(),
            },
        },
    );

    let mut looks = BTreeMap::new();
    looks.insert(
        "timber".into(),
        LookDef {
            weight: 1,
            blocks: blocks_map(&[
                ("outer", "mork.test:wood"),
                ("sill", "mork.test:wood"),
                ("slab", "mork.test:stone"),
                ("foundation", "mork.test:stone"),
                ("roof", "mork.test:wood"),
                ("gable", "mork.test:wood"),
                ("window", "mork.test:glass"),
                ("door", "mork.test:wood"),
            ]),
            trim: None,
        },
    );

    BuildingPlan {
        width: 8,
        depth: 8,
        storey_height: 6,
        allow_mirror: true,
        front: Dir::Pz,
        slab: SlabDef { depth: 1, role: "slab".into() },
        foundation: FoundationDef { max_depth: 8, role: "foundation".into() },
        stretches: BTreeMap::new(),
        letters,
        storeys,
        layouts,
        looks,
        porch: None,
        chimney: None,
        trim: None,
    }
}

fn test_house_looks() -> BTreeMap<String, LookDef> {
    let mut looks = BTreeMap::new();
    looks.insert(
        "brick".into(),
        LookDef {
            weight: 2,
            blocks: blocks_map(&[
                ("outer", "mork.test:brick"),
                ("inner", "mork.test:wood"),
                ("sill", "mork.test:wood"),
                ("floor", "mork.test:wood"),
                ("stair", "mork.test:wood"),
                ("slab", "mork.test:stone"),
                ("foundation", "mork.test:stone"),
                ("roof", "mork.test:wood"),
                ("gable", "mork.test:brick"),
                ("window", "mork.test:glass"),
                ("ladder", "mork.test:ladder"),
                ("door", "mork.test:wood"),
            ]),
            trim: None,
        },
    );
    looks.insert(
        "timber".into(),
        LookDef {
            weight: 1,
            blocks: blocks_map(&[
                ("outer", "mork.test:wood"),
                ("inner", "mork.test:wood"),
                ("sill", "mork.test:wood"),
                ("floor", "mork.test:wood"),
                ("stair", "mork.test:wood"),
                ("slab", "mork.test:stone"),
                ("foundation", "mork.test:stone"),
                ("roof", "mork.test:wood"),
                ("gable", "mork.test:wood"),
                ("window", "mork.test:glass"),
                ("ladder", "mork.test:ladder"),
                ("door", "mork.test:wood"),
            ]),
            trim: None,
        },
    );
    looks
}

fn test_house_layouts() -> BTreeMap<String, LayoutDef> {
    let mut loft_windows = BTreeMap::new();
    loft_windows.insert(
        "west".into(),
        LoftWindowDef {
            end: GableEnd::Low,
            span: [4, 8],
            dy: [2, 4],
            role: "window".into(),
            sill_role: Some("sill".into()),
        },
    );
    let mut layouts = BTreeMap::new();
    layouts.insert(
        "loft".into(),
        LayoutDef {
            weight: 1,
            storeys: vec!["ground_loft".into()],
            roof: RoofDef::Pitched {
                ridge_along: Axis::X,
                rise: 1,
                run: 1,
                overhang: 1,
                roof_role: "roof".into(),
                gable_role: "gable".into(),
                eave_role: "outer".into(),
                accessible: true,
                loft_windows,
            },
        },
    );
    layouts.insert(
        "two_storey".into(),
        LayoutDef {
            weight: 1,
            storeys: vec!["ground_stair".into(), "upper".into()],
            roof: RoofDef::Pitched {
                ridge_along: Axis::X,
                rise: 1,
                run: 1,
                overhang: 1,
                roof_role: "roof".into(),
                gable_role: "gable".into(),
                eave_role: "outer".into(),
                accessible: false,
                loft_windows: BTreeMap::new(),
            },
        },
    );
    layouts
}

fn test_house_plan() -> BuildingPlan {
    let ext = vec![band(4, 6, "outer")];
    let int = vec![band(4, 5, "inner"), band(5, 6, "floor")];
    let mut letters = BTreeMap::new();
    letters.insert("#".into(), col(vec![band(0, 6, "outer")]));
    letters.insert("+".into(), col(vec![band(0, 5, "inner"), band(5, 6, "floor")]));
    letters.insert("_".into(), col(vec![band(5, 6, "floor")]));
    letters.insert("o".into(), col(vec![]));
    letters.insert("w".into(), col(vec![band(0, 2, "sill"), band(2, 4, "window"), band(4, 6, "outer")]));
    letters.insert("D".into(), door(Dir::Nz, Dir::Px, ext.clone()));
    letters.insert("B".into(), door(Dir::Pz, Dir::Px, ext));
    letters.insert("d".into(), door(Dir::Px, Dir::Nz, int));
    letters.insert("L".into(), ladder(Dir::Px));
    for (ch, rise) in [("1", 1), ("2", 2), ("3", 3), ("4", 4), ("5", 5)] {
        letters.insert(ch.into(), stair(rise, Dir::Nz));
    }

    let mut storeys = BTreeMap::new();
    storeys.insert(
        "ground_loft".into(),
        storey(&[
            "##ww##BB####ww##",
            "#_________+____#",
            "#_________+____w",
            "#_________+____w",
            "#_________d____#",
            "#_________d__oL#",
            "#_________+__oL#",
            "#_________+____#",
            "#_________+____w",
            "#_________+____w",
            "#_________+____#",
            "##ww##DD####ww##",
        ]),
    );
    storeys.insert(
        "ground_stair".into(),
        storey(&[
            "##ww##BB####ww##",
            "#_________+____#",
            "#_________+____w",
            "#55_______+____w",
            "#44_______d____#",
            "#33_______d____#",
            "#22_______+____#",
            "#11_______+____#",
            "#oo_______+____w",
            "#_________+____w",
            "#_________+____#",
            "##ww##DD####ww##",
        ]),
    );
    storeys.insert(
        "upper".into(),
        storey(&[
            "##ww####ww##ww##",
            "#_________+____#",
            "#_________+____w",
            "#_________+____w",
            "#__+______d____#",
            "#__+______d____#",
            "#__+______+____#",
            "#__+______+____#",
            "#__+______+____w",
            "#_________+____w",
            "#_________+____#",
            "##ww####ww##ww##",
        ]),
    );

    let mut stretches = BTreeMap::new();
    stretches.insert("bay".into(), StretchBand { axis: Axis::X, from: 4, width: 2, min_repeats: 0, max_repeats: 2 });

    BuildingPlan {
        width: 16,
        depth: 12,
        storey_height: 6,
        allow_mirror: true,
        front: Dir::Pz,
        slab: SlabDef { depth: 1, role: "slab".into() },
        foundation: FoundationDef { max_depth: 8, role: "foundation".into() },
        stretches,
        letters,
        storeys,
        layouts: test_house_layouts(),
        looks: test_house_looks(),
        porch: None,
        chimney: None,
        trim: None,
    }
}

fn test_shop_plan() -> BuildingPlan {
    let ext = vec![band(4, 6, "outer")];
    let int = vec![band(4, 5, "inner"), band(5, 6, "floor")];
    let mut letters = BTreeMap::new();
    letters.insert("#".into(), col(vec![band(0, 6, "outer")]));
    letters.insert("+".into(), col(vec![band(0, 5, "inner"), band(5, 6, "floor")]));
    letters.insert("_".into(), col(vec![band(5, 6, "floor")]));
    letters.insert("o".into(), col(vec![]));
    letters.insert("w".into(), col(vec![band(0, 2, "sill"), band(2, 4, "window"), band(4, 6, "outer")]));
    letters.insert("D".into(), door(Dir::Nz, Dir::Nx, ext.clone()));
    letters.insert("B".into(), door(Dir::Pz, Dir::Px, ext.clone()));
    letters.insert("d".into(), door(Dir::Nx, Dir::Pz, int));
    letters.insert("R".into(), door(Dir::Nx, Dir::Pz, ext));
    letters.insert("L".into(), ladder(Dir::Px));

    let mut storeys = BTreeMap::new();
    storeys.insert(
        "ground".into(),
        storey(&[
            "##BB####ww##########",
            "#___________+______#",
            "w___________d____oL#",
            "w___________d____oL#",
            "#___________+______#",
            "#___________+______#",
            "#++++++++++++______#",
            "#__________________#",
            "#__________________#",
            "#__________________#",
            "w__________________w",
            "w__________________w",
            "#__________________#",
            "#__________________#",
            "#__________________#",
            "##wwww##DD##wwwwww##",
        ]),
    );
    storeys.insert("bulkhead".into(), storey(&["######", "#____#", "R____#", "R____#", "#____#", "######"]));

    let mut layouts = BTreeMap::new();
    layouts.insert(
        "single".into(),
        LayoutDef {
            weight: 1,
            storeys: vec!["ground".into()],
            roof: RoofDef::Flat {
                parapet_height: 2,
                parapet_role: "outer".into(),
                bulkhead: Some(BulkheadDef { x: 14, z: 0, storey: "bulkhead".into() }),
            },
        },
    );

    let mut looks = BTreeMap::new();
    looks.insert(
        "brick".into(),
        LookDef {
            weight: 1,
            blocks: blocks_map(&[
                ("outer", "mork.test:brick"),
                ("inner", "mork.test:wood"),
                ("sill", "mork.test:wood"),
                ("floor", "mork.test:wood"),
                ("slab", "mork.test:stone"),
                ("foundation", "mork.test:stone"),
                ("window", "mork.test:glass"),
                ("ladder", "mork.test:ladder"),
                ("door", "mork.test:wood"),
            ]),
            trim: None,
        },
    );

    BuildingPlan {
        width: 20,
        depth: 16,
        storey_height: 6,
        allow_mirror: true,
        front: Dir::Pz,
        slab: SlabDef { depth: 1, role: "slab".into() },
        foundation: FoundationDef { max_depth: 8, role: "foundation".into() },
        stretches: BTreeMap::new(),
        letters,
        storeys,
        layouts,
        looks,
        porch: None,
        chimney: None,
        trim: None,
    }
}

/// Two-storey plan with two independent stair flights (west & east), isolating continuous
/// per-flight C08 checks in N19 when one flight is blocked while the other still connects the floors.
fn test_twin_stair_plan() -> BuildingPlan {
    let mut letters = BTreeMap::new();
    letters.insert("#".into(), col(vec![band(0, 6, "outer")]));
    letters.insert("_".into(), col(vec![band(5, 6, "floor")]));
    letters.insert("o".into(), col(vec![]));
    letters.insert("B".into(), col(vec![band(4, 6, "floor")]));
    letters.insert("D".into(), door(Dir::Nz, Dir::Px, vec![band(4, 6, "outer")]));
    for (ch, rise) in [("1", 1), ("2", 2), ("3", 3), ("4", 4), ("5", 5)] {
        letters.insert(ch.into(), stair(rise, Dir::Nz));
    }

    let mut storeys = BTreeMap::new();
    storeys.insert(
        "ground".into(),
        storey(&[
            "##############",
            "#____________#",
            "#____________#",
            "#55________55#",
            "#44________44#",
            "#33________33#",
            "#22________22#",
            "#11________11#",
            "#oo________oo#",
            "#____________#",
            "#____________#",
            "######DD######",
        ]),
    );
    storeys.insert(
        "upper".into(),
        storey(&[
            "##############",
            "#____________#",
            "#____________#",
            "#____________#",
            "#____________#",
            "#____________#",
            "#____________#",
            "#____________#",
            "#____________#",
            "#____________#",
            "#____________#",
            "##############",
        ]),
    );

    let mut layouts = BTreeMap::new();
    layouts.insert(
        "two_storey".into(),
        LayoutDef {
            weight: 1,
            storeys: vec!["ground".into(), "upper".into()],
            roof: RoofDef::Flat { parapet_height: 2, parapet_role: "outer".into(), bulkhead: None },
        },
    );

    let mut looks = BTreeMap::new();
    looks.insert(
        "stone".into(),
        LookDef {
            weight: 1,
            blocks: blocks_map(&[
                ("outer", "mork.test:brick"),
                ("floor", "mork.test:wood"),
                ("stair", "mork.test:wood"),
                ("slab", "mork.test:stone"),
                ("foundation", "mork.test:stone"),
                ("door", "mork.test:wood"),
            ]),
            trim: None,
        },
    );

    BuildingPlan {
        width: 14,
        depth: 12,
        storey_height: 6,
        allow_mirror: true,
        front: Dir::Pz,
        slab: SlabDef { depth: 1, role: "slab".into() },
        foundation: FoundationDef { max_depth: 8, role: "foundation".into() },
        stretches: BTreeMap::new(),
        letters,
        storeys,
        layouts,
        looks,
        porch: None,
        chimney: None,
        trim: None,
    }
}

fn test_gate_hut_plan() -> BuildingPlan {
    let mut letters = BTreeMap::new();
    letters.insert("#".into(), col(vec![band(0, 6, "outer")]));
    letters.insert(".".into(), col(vec![]));
    letters.insert("G".into(), LetterDef::Gate { height: 4, above: vec![band(4, 6, "outer")] });

    let mut storeys = BTreeMap::new();
    storeys.insert(
        "ground".into(),
        storey(&[
            "####GG####",
            "#........#",
            "#........#",
            "#........#",
            "#........#",
            "#........#",
            "#........#",
            "#........#",
            "#........#",
            "####GG####",
        ]),
    );

    let mut layouts = BTreeMap::new();
    layouts.insert(
        "single".into(),
        LayoutDef {
            weight: 1,
            storeys: vec!["ground".into()],
            roof: RoofDef::Pitched {
                ridge_along: Axis::X,
                rise: 1,
                run: 1,
                overhang: 1,
                roof_role: "roof".into(),
                gable_role: "gable".into(),
                eave_role: "outer".into(),
                accessible: false,
                loft_windows: BTreeMap::new(),
            },
        },
    );

    let mut looks = BTreeMap::new();
    looks.insert(
        "timber".into(),
        LookDef {
            weight: 1,
            blocks: blocks_map(&[
                ("outer", "mork.test:wood"),
                ("slab", "mork.test:stone"),
                ("foundation", "mork.test:stone"),
                ("roof", "mork.test:wood"),
                ("gable", "mork.test:wood"),
            ]),
            trim: None,
        },
    );

    BuildingPlan {
        width: 10,
        depth: 10,
        storey_height: 6,
        allow_mirror: true,
        front: Dir::Pz,
        slab: SlabDef { depth: 1, role: "slab".into() },
        foundation: FoundationDef { max_depth: 8, role: "foundation".into() },
        stretches: BTreeMap::new(),
        letters,
        storeys,
        layouts,
        looks,
        porch: None,
        chimney: None,
        trim: None,
    }
}

fn heavy_lut_plan() -> BuildingPlan {
    let mut letters = BTreeMap::new();
    letters.insert("#".into(), col(vec![band(0, 200, "outer")]));
    letters.insert(".".into(), col(vec![]));
    letters.insert("D".into(), door(Dir::Nz, Dir::Px, vec![band(4, 200, "outer")]));
    for code in b'!'..=b'~' {
        if letters.len() >= usize::try_from(MAX_BUILDING_LETTERS_PER_PLAN).expect("u32 fits usize") {
            break;
        }
        let ch = char::from(code);
        letters.entry(ch.to_string()).or_insert_with(|| col(vec![]));
    }

    let mut storeys = BTreeMap::new();
    storeys.insert(
        "ground".into(),
        storey(&["########", "#......#", "#......#", "#......#", "#......#", "#......#", "#......#", "##DD####"]),
    );

    let mut layouts = BTreeMap::new();
    layouts.insert(
        "single".into(),
        LayoutDef {
            weight: 1,
            storeys: vec!["ground".into()],
            roof: RoofDef::Flat { parapet_height: 2, parapet_role: "outer".into(), bulkhead: None },
        },
    );

    let base_blocks = blocks_map(&[
        ("outer", "mork.test:wood"),
        ("slab", "mork.test:stone"),
        ("foundation", "mork.test:stone"),
        ("door", "mork.test:wood"),
    ]);
    let mut looks = BTreeMap::new();
    for i in 0..12 {
        looks.insert(format!("look_{i:02}"), LookDef { weight: 1, blocks: base_blocks.clone(), trim: None });
    }

    BuildingPlan {
        width: 8,
        depth: 8,
        storey_height: 200,
        allow_mirror: true,
        front: Dir::Pz,
        slab: SlabDef { depth: 1, role: "slab".into() },
        foundation: FoundationDef { max_depth: 8, role: "foundation".into() },
        stretches: BTreeMap::new(),
        letters,
        storeys,
        layouts,
        looks,
        porch: None,
        chimney: None,
        trim: None,
    }
}

fn valid_fixture_set() -> BuildingsContent {
    let mut plans = BTreeMap::new();
    plans.insert("mork.test:hut".into(), test_hut_plan());
    plans.insert("mork.test:house".into(), test_house_plan());
    plans.insert("mork.test:shop".into(), test_shop_plan());
    plans.insert("mork.test:twin_stair".into(), test_twin_stair_plan());
    plans.insert("mork.test:gate_hut".into(), test_gate_hut_plan());
    BuildingsContent {
        capacities: BuildingCapacities {
            plans: 16,
            storeys: 64,
            layouts: 32,
            looks: 32,
            letters_per_plan: 48,
            max_footprint: 32,
            max_storeys: 8,
            max_doors: 32,
            max_variants_per_plan: 256,
            max_placed_buildings: 4096,
        },
        plans,
        trim_colours: BTreeMap::new(),
    }
}

struct NegativeCase {
    id: &'static str,
    expected_code: &'static str,
    expected_plan: &'static str,
    expected_variant: &'static str,
    expected_spot: &'static str,
    mutate: fn(&mut BuildingsContent),
}

fn negative_cases_part_a() -> Vec<NegativeCase> {
    vec![
        NegativeCase {
            id: "N01_exceed_footprint_capacity",
            expected_code: "C01",
            expected_plan: "mork.test:house",
            expected_variant: "static",
            expected_spot: "footprint",
            mutate: |c| {
                c.capacities.max_footprint = 20;
                c.plans.get_mut("mork.test:house").unwrap().stretches.get_mut("bay").unwrap().max_repeats = 3;
            },
        },
        NegativeCase {
            id: "N02_exceed_door_capacity",
            expected_code: "C01",
            expected_plan: "mork.test:shop",
            expected_variant: "single/brick/t0",
            expected_spot: "doors",
            mutate: |c| {
                c.capacities.max_doors = 3;
                c.plans.remove("mork.test:house");
            },
        },
        NegativeCase {
            id: "N03_unknown_letter",
            expected_code: "C02",
            expected_plan: "mork.test:hut",
            expected_variant: "static",
            expected_spot: "storeys.ground[x=3,z=3]",
            mutate: |c| {
                let rows = &mut c.plans.get_mut("mork.test:hut").unwrap().storeys.get_mut("ground").unwrap().rows;
                replace_char(rows, 3, 3, 'Z');
            },
        },
        NegativeCase {
            id: "N04_missing_look_block",
            expected_code: "C02",
            expected_plan: "mork.test:house",
            expected_variant: "look:brick",
            expected_spot: "looks.brick.blocks.outer",
            mutate: |c| {
                c.plans
                    .get_mut("mork.test:house")
                    .unwrap()
                    .looks
                    .get_mut("brick")
                    .unwrap()
                    .blocks
                    .insert("outer".into(), "mork.test:marble".into());
            },
        },
        NegativeCase {
            id: "N05_stretch_hits_door",
            expected_code: "C03",
            expected_plan: "mork.test:house",
            expected_variant: "static",
            expected_spot: "stretches.bay@ground_loft[x=6,z=0]",
            mutate: |c| {
                c.plans.get_mut("mork.test:house").unwrap().stretches.get_mut("bay").unwrap().from = 6;
            },
        },
    ]
}

fn negative_cases_part_a2() -> Vec<NegativeCase> {
    vec![
        NegativeCase {
            id: "N06_stair_no_headroom",
            expected_code: "C04",
            expected_plan: "mork.test:house",
            expected_variant: "two_storey/brick/bay+0/t0",
            expected_spot: "storey 0 stair step 4 (1,6,4)",
            mutate: |c| {
                let rows = &mut c.plans.get_mut("mork.test:house").unwrap().storeys.get_mut("upper").unwrap().rows;
                replace_char(rows, 1, 4, '+');
            },
        },
        NegativeCase {
            id: "N07_stair_to_nowhere",
            expected_code: "C04",
            expected_plan: "mork.test:house",
            expected_variant: "two_storey/brick/bay+0/t0",
            expected_spot: "storey 0 (1,3)",
            mutate: |c| {
                c.plans.get_mut("mork.test:house").unwrap().layouts.get_mut("two_storey").unwrap().storeys.pop();
            },
        },
        NegativeCase {
            id: "N08_stair_lower_landing_closed_ceiling",
            expected_code: "C04",
            expected_plan: "mork.test:house",
            expected_variant: "two_storey/brick/bay+0/t0",
            expected_spot: "storey 0 stair lower landing (1,5,8)",
            mutate: |c| {
                let rows =
                    &mut c.plans.get_mut("mork.test:house").unwrap().storeys.get_mut("ground_stair").unwrap().rows;
                replace_char(rows, 1, 8, '_');
            },
        },
        NegativeCase {
            id: "N09_ladder_missing_backing_wall",
            expected_code: "C05",
            expected_plan: "mork.test:house",
            expected_variant: "loft/brick/bay+0/t0",
            expected_spot: "storey 0 ladder wall (15,2,5)",
            mutate: |c| {
                let rows =
                    &mut c.plans.get_mut("mork.test:house").unwrap().storeys.get_mut("ground_loft").unwrap().rows;
                replace_char(rows, 15, 4, 'w');
                replace_char(rows, 15, 5, 'w');
            },
        },
        NegativeCase {
            id: "N10_ladder_top_shut",
            expected_code: "C05",
            expected_plan: "mork.test:shop",
            expected_variant: "single/brick/t0",
            expected_spot: "storey 0 ladder hatch top (17,6,2)",
            mutate: |c| {
                let rows = &mut c.plans.get_mut("mork.test:shop").unwrap().storeys.get_mut("bulkhead").unwrap().rows;
                replace_char(rows, 3, 2, '+');
            },
        },
    ]
}

fn negative_cases_part_b() -> Vec<NegativeCase> {
    vec![
        NegativeCase {
            id: "N11_ladder_hits_low_roof_eave",
            expected_code: "C05",
            expected_plan: "mork.test:house",
            expected_variant: "loft/brick/bay+0/t0",
            expected_spot: "storey 0 ladder top (14,8,1)",
            mutate: |c| {
                let rows =
                    &mut c.plans.get_mut("mork.test:house").unwrap().storeys.get_mut("ground_loft").unwrap().rows;
                for (x, z, ch) in [
                    (14, 5, '_'),
                    (14, 6, '_'),
                    (13, 5, '_'),
                    (13, 6, '_'),
                    (15, 2, '#'),
                    (15, 3, '#'),
                    (14, 1, 'L'),
                    (14, 2, 'L'),
                    (13, 1, 'o'),
                    (13, 2, 'o'),
                ] {
                    replace_char(rows, x, z, ch);
                }
            },
        },
        NegativeCase {
            id: "N12_door_leaf_hits_parapet",
            expected_code: "C06",
            expected_plan: "mork.test:shop",
            expected_variant: "single/brick/t0",
            expected_spot: "bulkhead door(14,2) leaf L1 (13,6,0)",
            mutate: |c| {
                if let LetterDef::Door { hinge_toward, .. } =
                    c.plans.get_mut("mork.test:shop").unwrap().letters.get_mut("R").unwrap()
                {
                    *hinge_toward = Dir::Nz;
                }
            },
        },
        NegativeCase {
            id: "N13_door_leaf_blocks_interior_wall",
            expected_code: "C06",
            expected_plan: "mork.test:hut",
            expected_variant: "single/timber/t0",
            expected_spot: "storey 0 door(3,7) leaf L0 (4,0,6)",
            mutate: |c| {
                let hut = c.plans.get_mut("mork.test:hut").unwrap();
                hut.letters.insert("+".into(), col(vec![band(0, 6, "outer")]));
                replace_char(&mut hut.storeys.get_mut("ground").unwrap().rows, 4, 6, '+');
            },
        },
        NegativeCase {
            id: "N14_odd_aligned_opening",
            expected_code: "C07",
            expected_plan: "mork.test:hut",
            expected_variant: "single/timber/t0",
            expected_spot: "door(4,7)",
            mutate: |c| {
                let rows = &mut c.plans.get_mut("mork.test:hut").unwrap().storeys.get_mut("ground").unwrap().rows;
                replace_char(rows, 2, 7, '#');
                replace_char(rows, 4, 7, 'D');
            },
        },
        NegativeCase {
            id: "N15_interior_partition_fills_far_window",
            expected_code: "C07",
            expected_plan: "mork.test:shop",
            expected_variant: "single/brick/t0",
            expected_spot: "window(0,2,6) cell[0..,2..,6..]",
            mutate: |c| {
                let rows = &mut c.plans.get_mut("mork.test:shop").unwrap().storeys.get_mut("ground").unwrap().rows;
                replace_char(rows, 0, 6, 'w');
                replace_char(rows, 0, 7, 'w');
            },
        },
    ]
}

fn negative_cases_part_c() -> Vec<NegativeCase> {
    vec![
        NegativeCase {
            id: "N16_sealed_room_no_way_in",
            expected_code: "C08",
            expected_plan: "mork.test:house",
            expected_variant: "loft/brick/bay+0/t0",
            expected_spot: "storey 0 room(11,0,1)",
            mutate: |c| {
                let rows =
                    &mut c.plans.get_mut("mork.test:house").unwrap().storeys.get_mut("ground_loft").unwrap().rows;
                replace_char(rows, 10, 4, '+');
                replace_char(rows, 10, 5, '+');
            },
        },
        NegativeCase {
            id: "N17_loft_window_pokes_through_roof",
            expected_code: "C09",
            expected_plan: "mork.test:house",
            expected_variant: "loft/brick/bay+0/t0",
            expected_spot: "loft_windows.west across=4",
            mutate: |c| {
                if let RoofDef::Pitched { loft_windows, .. } =
                    &mut c.plans.get_mut("mork.test:house").unwrap().layouts.get_mut("loft").unwrap().roof
                {
                    loft_windows.get_mut("west").unwrap().dy = [4, 6];
                }
            },
        },
        NegativeCase {
            id: "N18_third_stretch_band_on_axis",
            expected_code: "C01",
            expected_plan: "mork.test:hut",
            expected_variant: "static",
            expected_spot: "stretches.x",
            mutate: |c| {
                let hut = c.plans.get_mut("mork.test:hut").unwrap();
                hut.width = 12;
                hut.storeys.get_mut("ground").unwrap().rows = vec![
                    "############".into(),
                    "#..........#".into(),
                    "#..........w".into(),
                    "#..........w".into(),
                    "#..........#".into(),
                    "#..........#".into(),
                    "#..........#".into(),
                    "##DD########".into(),
                ];
                for (name, from) in [("a", 4), ("b", 6), ("c", 8)] {
                    hut.stretches.insert(
                        name.into(),
                        StretchBand { axis: Axis::X, from, width: 2, min_repeats: 0, max_repeats: 0 },
                    );
                }
            },
        },
        NegativeCase {
            id: "N19_broken_stair_with_alternate_working_stair",
            expected_code: "C08",
            expected_plan: "mork.test:twin_stair",
            expected_variant: "two_storey/stone/t0",
            expected_spot: "storey 0 stair(1,8)",
            mutate: |c| {
                // Low beam 'B' (dy=4..6) on the west flight's approach passes C04 (which checks dy=0..4)
                // and leaves the upper storey reachable via the east flight, isolating continuous per-flight C08.
                let rows =
                    &mut c.plans.get_mut("mork.test:twin_stair").unwrap().storeys.get_mut("ground").unwrap().rows;
                replace_char(rows, 1, 9, 'B');
                replace_char(rows, 2, 9, 'B');
            },
        },
        NegativeCase {
            id: "N_pitched_overhang_parity",
            expected_code: "C09",
            expected_plan: "mork.test:hut",
            expected_variant: "single",
            expected_spot: "roof.overhang",
            mutate: |c| {
                if let RoofDef::Pitched { overhang, .. } =
                    &mut c.plans.get_mut("mork.test:hut").unwrap().layouts.get_mut("single").unwrap().roof
                {
                    *overhang = 2;
                }
            },
        },
    ]
}

fn negative_cases_part_d() -> Vec<NegativeCase> {
    vec![
        NegativeCase {
            id: "N_hard_cap_footprint",
            expected_code: "C00",
            expected_plan: "<set>",
            expected_variant: "limits",
            expected_spot: "capacities.max_footprint",
            mutate: |c| c.capacities.max_footprint = MAX_BUILDING_FOOTPRINT + 1,
        },
        NegativeCase {
            id: "N_hard_cap_layouts",
            expected_code: "C00",
            expected_plan: "<set>",
            expected_variant: "limits",
            expected_spot: "capacities.layouts",
            mutate: |c| c.capacities.layouts = MAX_BUILDING_LAYOUTS + 1,
        },
        NegativeCase {
            id: "N_hard_cap_height",
            expected_code: "C01",
            expected_plan: "mork.test:hut",
            expected_variant: "single",
            expected_spot: "roof.height",
            mutate: |c| c.plans.get_mut("mork.test:hut").unwrap().storey_height = 254,
        },
        NegativeCase {
            id: "N_library_over_1mib",
            expected_code: "C01",
            expected_plan: "mork.test:lut_3",
            expected_variant: "static",
            expected_spot: "library_memory",
            mutate: |c| {
                c.capacities.looks = MAX_BUILDING_LOOKS;
                c.capacities.letters_per_plan = MAX_BUILDING_LETTERS_PER_PLAN;
                c.plans.clear();
                let plan = heavy_lut_plan();
                for i in 0..4 {
                    c.plans.insert(format!("mork.test:lut_{i}"), plan.clone());
                }
            },
        },
        NegativeCase {
            id: "N_thousands_overlapping_bands",
            expected_code: "C00",
            expected_plan: "mork.test:hut",
            expected_variant: "limits",
            expected_spot: "stretches",
            mutate: |c| {
                let hut = c.plans.get_mut("mork.test:hut").unwrap();
                for i in 0..2000 {
                    hut.stretches.insert(
                        format!("b{i:04}"),
                        StretchBand { axis: Axis::X, from: 2, width: 2, min_repeats: 0, max_repeats: 0 },
                    );
                }
            },
        },
    ]
}

fn negative_cases_part_e() -> Vec<NegativeCase> {
    vec![
        NegativeCase {
            id: "N_all_wall_hut",
            expected_code: "C08",
            expected_plan: "mork.test:hut",
            expected_variant: "single/timber/t0",
            expected_spot: "storey 0",
            mutate: |c| {
                let hut = c.plans.get_mut("mork.test:hut").unwrap();
                hut.letters.insert("G".into(), LetterDef::Gate { height: 4, above: vec![band(4, 6, "outer")] });
                hut.storeys.get_mut("ground").unwrap().rows = vec![
                    "########".into(),
                    "########".into(),
                    "########".into(),
                    "########".into(),
                    "########".into(),
                    "########".into(),
                    "##..####".into(),
                    "##GG####".into(),
                ];
            },
        },
        NegativeCase {
            id: "N_front_side_without_entrance",
            expected_code: "C02",
            expected_plan: "mork.test:hut",
            expected_variant: "static",
            expected_spot: "front",
            mutate: |c| {
                c.plans.get_mut("mork.test:hut").unwrap().front = Dir::Nz;
            },
        },
        NegativeCase {
            id: "N_front_side_missing_on_second_layout",
            expected_code: "C02",
            expected_plan: "mork.test:house",
            expected_variant: "static",
            expected_spot: "front",
            mutate: |c| {
                let rows =
                    &mut c.plans.get_mut("mork.test:house").unwrap().storeys.get_mut("ground_stair").unwrap().rows;
                replace_char(rows, 6, 11, '#');
                replace_char(rows, 7, 11, '#');
            },
        },
        NegativeCase {
            id: "N_floorless_upper_storey",
            expected_code: "C08",
            expected_plan: "mork.test:hut",
            expected_variant: "single/timber/t0",
            expected_spot: "storey 1",
            mutate: |c| {
                let hut = c.plans.get_mut("mork.test:hut").unwrap();
                hut.storeys.insert(
                    "upper".into(),
                    storey(&[
                        "########", "#......#", "#......#", "#......#", "#......#", "#......#", "#......#", "########",
                    ]),
                );
                hut.layouts.get_mut("single").unwrap().storeys.push("upper".into());
            },
        },
        NegativeCase {
            id: "N_south_gate_wall_two_behind",
            expected_code: "C08",
            expected_plan: "mork.test:gate_hut",
            expected_variant: "single/timber/t0",
            expected_spot: "storey 0 gate(4,9)",
            mutate: |c| {
                let rows = &mut c.plans.get_mut("mork.test:gate_hut").unwrap().storeys.get_mut("ground").unwrap().rows;
                replace_char(rows, 4, 7, '#');
                replace_char(rows, 5, 7, '#');
            },
        },
        NegativeCase {
            id: "N_north_gate_wall_two_behind",
            expected_code: "C08",
            expected_plan: "mork.test:gate_hut",
            expected_variant: "single/timber/t0",
            expected_spot: "storey 0 gate(4,0)",
            mutate: |c| {
                let rows = &mut c.plans.get_mut("mork.test:gate_hut").unwrap().storeys.get_mut("ground").unwrap().rows;
                replace_char(rows, 4, 2, '#');
                replace_char(rows, 5, 2, '#');
            },
        },
    ]
}

fn negative_cases() -> Vec<NegativeCase> {
    let mut cases = negative_cases_part_a();
    cases.extend(negative_cases_part_a2());
    cases.extend(negative_cases_part_b());
    cases.extend(negative_cases_part_c());
    cases.extend(negative_cases_part_d());
    cases.extend(negative_cases_part_e());
    cases
}

#[test]
fn valid_fixture_set_and_all_negative_fixtures_match_expected_codes() {
    let blocks = &test_shared().blocks;
    let base = valid_fixture_set();

    let watch = Stopwatch::start();
    let counts = validate_all(&base, blocks).expect("unmutated multi-plan fixture set passes C01..C09");
    let took = watch.wall();
    println!("buildings fixture validate_all ({} plans): {took}", counts.len());

    for case in negative_cases() {
        let mut mutated = base.clone();
        (case.mutate)(&mut mutated);
        let errors = validate_all(&mutated, blocks)
            .expect_err(&format!("{} ({}) unexpectedly passed validation", case.id, case.expected_code));
        assert!(
            errors.len() <= MAX_BUILDING_ERRORS,
            "{}: error list ({}) exceeded MAX_BUILDING_ERRORS ({MAX_BUILDING_ERRORS})",
            case.id,
            errors.len()
        );
        assert!(
            errors.iter().all(|e| e.code == case.expected_code && e.plan == case.expected_plan),
            "{}: expected only ({}, {}), got {:?}",
            case.id,
            case.expected_code,
            case.expected_plan,
            errors
        );
        assert!(
            errors.iter().any(|e| {
                e.code == case.expected_code
                    && e.plan == case.expected_plan
                    && e.variant == case.expected_variant
                    && e.spot == case.expected_spot
            }),
            "{}: expected exact ({}, {}, {}, {}), got {:?}",
            case.id,
            case.expected_code,
            case.expected_plan,
            case.expected_variant,
            case.expected_spot,
            errors
        );
        let sample = errors[0].to_string();
        assert!(
            sample.starts_with(&format!("[{}] ", case.expected_code))
                && sample.contains(" (")
                && sample.contains(") @ ")
                && sample.contains(": "),
            "{}: malformed diagnostic format: {sample}",
            case.id
        );
    }
}

#[test]
fn d4_symmetry_agrees_across_all_eight_transforms() {
    let blocks = &test_shared().blocks;
    let table = blocks.table();
    let base = valid_fixture_set();

    // Valid plans pass identically across all 8 (mirror_x, turn) transforms.
    for (plan_name, plan) in &base.plans {
        let stretches = enumerate_stretches(plan);
        let layout_name = plan.layouts.keys().next().unwrap();
        let look_name = plan.looks.keys().next().unwrap();
        for mirror_x in [false, true] {
            for turn in 0_u8..4 {
                let key = VariantKey {
                    plan: plan_name.clone(),
                    layout: layout_name.clone(),
                    look: look_name.clone(),
                    stretches: stretches[0].clone(),
                    mirror_x,
                    turn,
                };
                let var = ExpandedVariant::build(key, plan, blocks).expect("build variant");
                validate_variant(&var, &base.capacities, &table)
                    .unwrap_or_else(|e| panic!("{plan_name} mirror={mirror_x} turn={turn} failed: {e:?}"));
            }
        }
    }

    // Broken stair (N19) fails with C08 identically across all 8 (mirror_x, turn) transforms.
    let mut broken = base.clone();
    let rows = &mut broken.plans.get_mut("mork.test:twin_stair").unwrap().storeys.get_mut("ground").unwrap().rows;
    replace_char(rows, 1, 9, 'B');
    replace_char(rows, 2, 9, 'B');
    let plan = &broken.plans["mork.test:twin_stair"];
    for mirror_x in [false, true] {
        for turn in 0_u8..4 {
            let key = VariantKey {
                plan: "mork.test:twin_stair".into(),
                layout: "two_storey".into(),
                look: "stone".into(),
                stretches: vec![],
                mirror_x,
                turn,
            };
            let var = ExpandedVariant::build(key, plan, blocks).expect("build broken variant");
            let errs = validate_variant(&var, &broken.capacities, &table)
                .expect_err(&format!("N19 mirror={mirror_x} turn={turn} should fail"));
            assert!(errs.iter().all(|e| e.code == "C08"), "N19 mirror={mirror_x} turn={turn}: {errs:?}");
        }
    }

    // Wall two cells behind a south gate fails with C08 identically across all 8 D4 transforms.
    let mut blocked_gate = base.clone();
    let gate_rows =
        &mut blocked_gate.plans.get_mut("mork.test:gate_hut").unwrap().storeys.get_mut("ground").unwrap().rows;
    replace_char(gate_rows, 4, 7, '#');
    replace_char(gate_rows, 5, 7, '#');
    let gate_plan = &blocked_gate.plans["mork.test:gate_hut"];
    for mirror_x in [false, true] {
        for turn in 0_u8..4 {
            let key = VariantKey {
                plan: "mork.test:gate_hut".into(),
                layout: "single".into(),
                look: "timber".into(),
                stretches: vec![],
                mirror_x,
                turn,
            };
            let var = ExpandedVariant::build(key, gate_plan, blocks).expect("build blocked gate variant");
            let errs = validate_variant(&var, &blocked_gate.capacities, &table)
                .expect_err(&format!("blocked gate mirror={mirror_x} turn={turn} should fail"));
            assert!(errs.iter().all(|e| e.code == "C08"), "gate mirror={mirror_x} turn={turn}: {errs:?}");
        }
    }
}
