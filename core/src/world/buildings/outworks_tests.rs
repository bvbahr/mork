//! The slate house's porch and chimney: where they stand, that they lie within the envelope however the house is
//! turned and stretched, and what the loader refuses of them.

use std::collections::{BTreeMap, BTreeSet};

use super::roof_tests::{each_house, refused, slate_house, slate_set, whole_errors};
use super::*;
use crate::content::{Axis, BuildingPlan, ChimneyDef, Dir, PorchDef, RoofDef, Structural};
use crate::identity::IdentityHasher;
use crate::world::voxel::Voxel;

/// Over and under the floor at the least and the most that the ground under a deck can lie, and at a slab's height.
const GROUNDS: [i32; 3] = [-5, -1, 1];

#[test]
fn a_house_s_porch_and_chimney_are_the_same_laid_and_spelled_out_and_lie_within_its_envelope() {
    let set = slate_set();
    let mut houses = 0;
    each_house(&set, set.buildings(), |what, lib, placed, spelled| {
        houses += 1;
        let (low, high) = (placed.bounds_min(), placed.bounds_max());
        let areas = lib.outwork_areas(placed);
        for area in [areas.deck, areas.chimney] {
            let Area { min, max } = area.expect("the house has both");
            assert!(low[0] <= min[0] && low[2] <= min[1] && max[0] <= high[0] && max[1] <= high[2], "{what}");
        }
        let origin = placed.origin;
        for ground in GROUNDS.map(|over| origin[1] + over) {
            for y in low[1] - 2..=high[1] + 1 {
                for at in (low[2] - 2..=high[2] + 1).flat_map(|z| (low[0] - 2..=high[0] + 1).map(move |x| [x, y, z])) {
                    let laid = lib.sample_voxel(placed, at[0], y, at[2], ground);
                    let local: [i32; 3] = std::array::from_fn(|axis| at[axis] - origin[axis]);
                    let told = spelled.voxel_at(local[0], local[1], local[2], ground - origin[1]);
                    assert_eq!(laid, told, "{what}: {at:?} over ground at {ground}");
                    let is_inside = (0..3).step_by(2).all(|axis| low[axis] <= at[axis] && at[axis] < high[axis]);
                    assert!(laid.is_none() || is_inside && y < high[1], "{what}: {at:?} is past the envelope");
                }
            }
        }
    });
    assert_eq!(houses, 24, "three lengths, mirrored and not, in four turns");
}

/// The words outside the walls at height `ly`, by what they are, of the house as it is written.
fn outside(at_height: i32) -> BTreeMap<String, BTreeSet<[i32; 2]>> {
    let set = slate_set();
    let lib = CompiledLibrary::compile(set.buildings(), set.blocks());
    let plan = lib.plan_index("mork.deadvox:slate_house").expect("the slate house");
    let spec = lib.build_variant(plan, 0, 0, &[0], false, 0);
    let placed = lib.place(&spec, [0, 0, 0]);
    let mut found: BTreeMap<String, BTreeSet<[i32; 2]>> = BTreeMap::new();
    for [x, z] in (-4..20).flat_map(|z| (-4..24).map(move |x| [x, z])) {
        if (0..16).contains(&x) && (0..12).contains(&z) {
            continue;
        }
        if let Some(word) = lib.sample_voxel(&placed, x, at_height, z, -3) {
            let name = set.blocks().in_id_order().nth(usize::from(word.block()).wrapping_sub(1));
            let name = if word == Voxel::CLEARED { "cleared" } else { name.expect("a block").0 };
            found.entry(name.rsplit(':').next().expect("a name").to_owned()).or_default().insert([x, z]);
        }
    }
    found
}

fn columns(x: std::ops::Range<i32>, z: std::ops::Range<i32>) -> BTreeSet<[i32; 2]> {
    z.flat_map(|z| x.clone().map(move |x| [x, z])).collect()
}

#[test]
fn the_deck_has_its_posts_and_the_chimney_its_shoulder_where_the_plan_says() {
    let (deck, wide, narrow) = (columns(4..14, 12..15), columns(16..18, 4..8), columns(16..18, 5..7));
    let posts: BTreeSet<_> = [4, 9, 13].map(|x| [x, 14]).into();
    let free: BTreeSet<_> = deck.difference(&posts).copied().collect();

    let floor = outside(-1);
    assert_eq!((&floor["wood"], &floor["brick"], floor.len()), (&deck, &wide, 2), "{floor:?}");
    for ly in 0..4 {
        let storey = outside(ly);
        assert_eq!((&storey["wood_post"], &storey["cleared"]), (&posts, &free), "{ly} up");
        assert_eq!((&storey["brick"], storey.len()), (&wide, 3), "{ly} up");
    }
    assert_eq!(outside(4), [("brick".to_owned(), wide.clone())].into(), "over the posts");
    assert_eq!(outside(5), [("brick".to_owned(), narrow.clone())].into(), "over the shoulder");
    // Seven courses climb from the storey's top to the ridge, as the eaves reach a column out, and two blocks more.
    assert_eq!(outside(12).keys().collect::<Vec<_>>(), ["brick", "slate_slant"], "the ridge's course");
    for ly in [13, 14] {
        assert_eq!(outside(ly), [("brick".to_owned(), narrow.clone())].into(), "over the ridge");
    }
    assert_eq!(outside(15), [].into());
    let under = outside(-2);
    assert!(deck.is_subset(under.values().find(|at| at.contains(&[4, 14])).expect("a foundation")), "{under:?}");
    assert!(under["brick"].is_superset(&wide), "{under:?}");
}

fn code(change: impl FnOnce(&mut BuildingPlan)) -> Vec<(&'static str, String)> {
    let mut errors = refused(|content| change(slate_house(content)));
    errors.dedup();
    errors
}

type Change = fn(&mut BuildingPlan);

/// Fails unless each change is refused, and in every variant for its own reason alone: at the one spot, with a message
/// that has the words.
fn each_is_refused_alone(changes: &[(&str, [&str; 3], Change)]) {
    for (what, [code, spot, words], change) in changes {
        let errors = whole_errors(|content| change(slate_house(content)));
        assert!(!errors.is_empty(), "{what}: it is let in");
        for error in &errors {
            let is_own = error.code == *code && error.spot == *spot && error.message.contains(words);
            assert!(is_own, "{what}: {error:?}, not {spot}, {words}");
        }
    }
}

/// A row of the ground storey's outer walls with its cells from `from` on as `cells`.
fn lay(plan: &mut BuildingPlan, row: usize, from: usize, cells: &str) {
    let row = &mut plan.storeys.get_mut("ground_loft").expect("the ground storey").rows[row];
    row.replace_range(from..from + cells.len(), cells);
}

/// Another door in the front wall, two columns past the porch's own, with the room's partition out of its way.
fn second_front_door(plan: &mut BuildingPlan) {
    plan.letters.insert("Q".to_owned(), plan.letters["D"].clone());
    lay(plan, 11, 10, "QQ##");
    for row in [9, 10] {
        lay(plan, row, 10, "_");
    }
}

#[test]
fn a_porch_that_cannot_stand_is_refused() {
    each_is_refused_alone(&[
        ("no such letter", ["C02", "porch.door", "'Q' is no door"], |plan| porch(plan).door = "Q".to_owned()),
        ("a wall", ["C02", "porch.door", "'#' is no door"], |plan| porch(plan).door = "#".to_owned()),
        ("two letters", ["C02", "porch.door", "'DB' is no door"], |plan| porch(plan).door = "DB".to_owned()),
        ("a door that stands nowhere", ["C10", "porch.door", "stands 0 times"], |plan| {
            plan.letters.insert("Q".to_owned(), plan.letters["D"].clone());
            porch(plan).door = "Q".to_owned();
        }),
        ("a door at the front and the back", ["C10", "porch.door", "stands 2 times"], |plan| {
            plan.letters.insert("D".to_owned(), plan.letters["B"].clone());
            lay(plan, 0, 6, "DD");
        }),
        ("low posts", ["C10", "porch.height", "posts 3 high"], |plan| porch(plan).height = 3),
        ("posts over the storey", ["C10", "porch.height", "posts 7 high"], |plan| porch(plan).height = 7),
        ("no post", ["C10", "porch.posts", "one or more"], |plan| porch(plan).posts.clear()),
        ("posts out of order", ["C10", "porch.posts", "rising order"], |plan| porch(plan).posts = vec![5, 0]),
        ("a post twice", ["C10", "porch.posts", "rising order"], |plan| porch(plan).posts = vec![0, 0]),
        ("a post past the deck", ["C10", "porch.posts", "past the deck"], |plan| porch(plan).posts = vec![0, 10]),
        ("a post right before the doorway", ["C10", "porch.posts", "post 1 is within"], |plan| {
            porch(plan).posts = vec![0, 1];
        }),
        ("a post right after the doorway", ["C10", "porch.posts", "post 4 is within"], |plan| {
            porch(plan).posts = vec![0, 4];
        }),
        ("a deck too wide", ["C10", "porch.width", "is over 16"], |plan| porch(plan).after = 13),
        ("a deck past the wall", ["C10", "porch.width", "go past the wall's"], |plan| {
            (porch(plan).before, porch(plan).posts) = (7, vec![0]);
        }),
        ("a deck before another door", ["C10", "porch.width", "before another opening"], |plan| {
            second_front_door(plan);
        }),
    ]);
    // The nearest to those that stands.
    assert_eq!(code(|plan| porch(plan).posts = vec![0, 5]), [], "a post a column off the doorway");
    let to_the_end = code(|plan| {
        (porch(plan).height, porch(plan).before, porch(plan).posts) = (6, 6, vec![0, 9]);
    });
    assert_eq!(to_the_end, [], "a deck to the wall's end, its posts as high as the storey");
    let beside = code(|plan| {
        second_front_door(plan);
        (porch(plan).after, porch(plan).posts) = (1, vec![0]);
    });
    assert_eq!(beside, [], "a deck that ends a column before another door");
}

/// Leaves the house without a loft that anyone gets to: where another roof is over the ladder, it ends under it.
fn take_out_loft(plan: &mut BuildingPlan) {
    for row in [5, 6] {
        lay(plan, row, 13, "__");
    }
    for layout in plan.layouts.values_mut() {
        let RoofDef::Pitched { accessible, loft_windows, .. } = &mut layout.roof else { panic!("a gable") };
        *accessible = false;
        loft_windows.clear();
    }
}

/// A house whose gables are at the front and the back, with walls there that have no windows, and a chimney at the
/// front beside a deck that ends at column 11.
fn front_chimney(plan: &mut BuildingPlan, span: [u16; 2]) {
    turn_ridge(plan);
    take_out_loft(plan);
    for row in [0, 11] {
        lay(plan, row, 2, "##");
        lay(plan, row, 12, "##");
    }
    (porch(plan).after, porch(plan).posts) = (3, vec![0, 5]);
    (chimney(plan).side, chimney(plan).span) = (Dir::Pz, span);
}

#[test]
fn a_chimney_that_cannot_stand_is_refused() {
    let span = |words| ["C10", "chimney.span", words];
    each_is_refused_alone(&[
        ("under the eaves", ["C10", "chimney.side", "is no gable"], |plan| {
            (chimney(plan).side, chimney(plan).span) = (Dir::Nz, [8, 11]);
        }),
        ("under a flat roof", ["C10", "chimney.side", "is no gable"], |plan| {
            take_out_loft(plan);
            for layout in plan.layouts.values_mut() {
                layout.roof = RoofDef::Flat { parapet_height: 2, parapet_role: "outer".to_owned(), bulkhead: None };
            }
        }),
        ("two wide", span("fewer than 3"), |plan| chimney(plan).span = [4, 6]),
        ("turned round", span("fewer than 3"), |plan| chimney(plan).span = [8, 4]),
        ("past the wall", span("past the wall's 12"), |plan| chimney(plan).span = [9, 13]),
        ("before a window", span("has a window"), |plan| chimney(plan).span = [3, 8]),
        ("before the window past it", span("has a window"), |plan| chimney(plan).span = [4, 9]),
        ("before the loft's window", span("has a window"), |plan| {
            lay(plan, 4, 0, "#");
            chimney(plan).side = Dir::Nx;
        }),
        ("on the porch", span("stands on the porch"), |plan| front_chimney(plan, [9, 13])),
        ("on the porch by its foot alone", span("stands on the porch"), |plan| {
            front_chimney(plan, [10, 13]);
            chimney(plan).shoulder = 0;
        }),
        ("before the back door", span("in the way of the opening"), |plan| {
            front_chimney(plan, [7, 11]);
            chimney(plan).side = Dir::Nz;
        }),
    ]);
    assert_eq!(code(|plan| chimney(plan).span = [4, 7]), [], "three wide");
    for shoulder in [0, 5] {
        let beside = code(|plan| {
            front_chimney(plan, [11, 14]);
            chimney(plan).shoulder = shoulder;
        });
        assert_eq!(beside, [], "right beside the deck, its shoulder at {shoulder}");
    }
}

#[test]
fn a_look_gives_each_part_the_block_it_can_stand_with() {
    let set = slate_set();
    let looks: Vec<&String> = set.buildings().plans["mork.deadvox:slate_house"].looks.keys().collect();
    let [slate, post] = ["mork.building-blocks:slate_slant", "mork.building-blocks:wood_post"];
    let wrong = [
        ("deck", slate),
        ("deck", post),
        ("deck", "mork.structures:ladder"),
        ("chimney", slate),
        ("chimney", post),
        ("post", slate),
        ("post", "mork.building-blocks:wood"),
        ("post", "mork.structures:ladder"),
        ("gable", post),
    ];
    for (role, block) in wrong {
        let errors = code(|plan| {
            for look in plan.looks.values_mut() {
                assert!(look.blocks.insert(role.to_owned(), block.to_owned()).is_some(), "the look has a {role}");
            }
        });
        for look in &looks {
            let spot = format!("looks.{look}.blocks.{role}");
            assert!(errors.contains(&("C02", spot)), "a {role} of {block}: {errors:?}");
        }
    }
    let without = code(|plan| {
        for look in plan.looks.values_mut() {
            look.blocks.remove("post").expect("the look has posts");
        }
    });
    assert!(without.iter().any(|(code, _)| *code == "C02"), "{without:?}");
}

fn porch(plan: &mut BuildingPlan) -> &mut PorchDef {
    plan.porch.as_mut().expect("the slate house has a porch")
}

fn chimney(plan: &mut BuildingPlan) -> &mut ChimneyDef {
    plan.chimney.as_mut().expect("the slate house has a chimney")
}

fn turn_ridge(plan: &mut BuildingPlan) {
    for layout in plan.layouts.values_mut() {
        let RoofDef::Pitched { ridge_along, .. } = &mut layout.roof else { panic!("a gable") };
        *ridge_along = Axis::Z;
    }
}

#[test]
fn each_word_of_a_porch_and_a_chimney_changes_the_content_s_identity() {
    let set = slate_set();
    let identity = |change: Change| {
        let mut content = set.buildings().clone();
        change(slate_house(&mut content));
        let mut into = IdentityHasher::new();
        content.feed_structural(&mut into);
        into.finish()
    };
    let changes: [Change; 14] = [
        |_| {},
        |plan| plan.porch = None,
        |plan| plan.chimney = None,
        |plan| porch(plan).door = "B".to_owned(),
        |plan| porch(plan).before = 3,
        |plan| porch(plan).after = 7,
        |plan| porch(plan).posts = vec![0, 9],
        |plan| porch(plan).height = 5,
        |plan| porch(plan).deck_role = "chimney".to_owned(),
        |plan| porch(plan).post_role = "chimney".to_owned(),
        |plan| chimney(plan).side = Dir::Nx,
        |plan| chimney(plan).span = [4, 7],
        |plan| chimney(plan).shoulder = 4,
        |plan| chimney(plan).role = "deck".to_owned(),
    ];
    let known: BTreeSet<_> = changes.map(identity).into();
    assert_eq!(known.len(), changes.len(), "two of them feed the same");
}

#[test]
fn a_door_s_landing_is_as_deep_as_the_deck_and_every_envelope_knows_the_chimney() {
    let set = slate_set();
    let (content, lib) = (set.buildings(), CompiledLibrary::compile(set.buildings(), set.blocks()));
    for (plan, (name, def)) in content.plans.iter().enumerate() {
        for seed in 0..40 {
            let spec = lib.pick_variant(plan, seed, None);
            let quick = lib.pick_variant_footprint(plan, seed);
            assert_eq!((quick.out_w, quick.out_d), (spec.out_w, spec.out_d), "{name}, seed {seed}");
            assert_eq!(quick.envelope_pad, spec.envelope_pad, "{name}, seed {seed}");
            let mut landings: Vec<i32> = spec.entrances.iter().map(ExteriorEntrance::landing).collect();
            landings.sort_unstable();
            let porches = usize::from(def.porch.is_some());
            let (bare, porch) = landings.split_at(landings.len() - porches);
            assert!(bare.iter().all(|&deep| deep == DOOR_LANDING), "{name}, seed {seed}");
            assert!(porch.iter().all(|&deep| deep == PORCH_DEPTH), "{name}, seed {seed}");
        }
    }
}
