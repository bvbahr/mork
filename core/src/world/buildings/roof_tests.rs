//! A roof laid of slants: each of its blocks rises to the ridge whichever way the house is turned, and content that
//! lays a shape where none can lie is refused.

use super::*;
use crate::content::{Axis, BuildingsContent, CheckError, RoofDef, SharedContent, validate_all};
use crate::world::block::Facing;
use crate::world::voxel::{RampMode, Voxel};

const HOUSE: &str = "mork.deadvox:slate_house";
const SLATE: &str = "mork.building-blocks:slate_slant";

pub(super) fn slate_set() -> SharedContent {
    SharedContent::load(&mork_test_support::content::compiled("trial-slate-house")).expect("the slate house's set")
}

/// The voxel one step from `at` the way `facing`.
fn ahead(at: [i32; 3], facing: Facing) -> [i32; 3] {
    let (dx, dz) = [(0, 1), (1, 0), (0, -1), (-1, 0)][usize::from(facing.turns())];
    [at[0] + dx, at[1], at[2] + dz]
}

/// Calls `look` with every variant of the slate house in `buildings` but for its looks, which change no shape: what
/// it is, the library, the house placed and the one spelled out.
pub(super) fn each_house(
    set: &SharedContent,
    buildings: &BuildingsContent,
    mut look_at: impl FnMut(&str, &CompiledLibrary, &PlacedBuilding, &ExpandedVariant),
) {
    let lib = CompiledLibrary::compile(buildings, set.blocks());
    let plan_idx = lib.plan_index(HOUSE).expect("the slate house");
    let plan = &buildings.plans[HOUSE];
    let stretches = enumerate_stretches(plan);
    assert!(plan.allow_mirror && stretches.len() > 1, "a house to mirror and to stretch");
    let look = 0;
    for layout in 0..plan.layouts.len() {
        for stretch in &stretches {
            let repeats: Vec<i32> = stretch.iter().map(|choice| choice.repeats).collect();
            for (mirror_x, turn) in [false, true].into_iter().flat_map(|m| (0..4).map(move |t| (m, t))) {
                let what = format!("{repeats:?}, mirrored {mirror_x}, turn {turn}");
                let placed = lib.place(&lib.build_variant(plan_idx, layout, look, &repeats, mirror_x, turn), [2, 2, 2]);
                let key = VariantKey {
                    plan: HOUSE.to_owned(),
                    layout: plan.layouts.keys().nth(layout).expect("a layout").clone(),
                    look: plan.looks.keys().nth(look).expect("a look").clone(),
                    stretches: stretch.clone(),
                    mirror_x,
                    turn,
                };
                let spelled = ExpandedVariant::build(key, plan, set.blocks()).expect("a variant");
                look_at(&what, &lib, &placed, &spelled);
            }
        }
    }
}

/// Checks the roof of every variant of the slate house, whose ridge lies `along`: each slant rises to the next or to
/// the ridge, and the plan spelled out has the same words as the one that is laid.
fn check_every_roof(set: &SharedContent, buildings: &BuildingsContent, along: Axis) {
    let slant = set.blocks().id(SLATE).expect("the set's slant");
    each_house(set, buildings, |what, lib, placed, spelled| {
        let what = format!("ridge along {along:?}, {what}");
        let (origin, low, high) = (placed.origin, placed.bounds_min(), placed.bounds_max());
        let word = |[x, y, z]: [i32; 3]| lib.sample_voxel(placed, x, y, z, 1);
        let uphill = |at: [i32; 3]| match word(at).filter(|word| word.block() == slant)?.mode() {
            RampMode::Faced(facing) => Some(facing),
            mode => panic!("a slant that lies no way: {mode:?} at {at:?}"),
        };
        let chimney = lib.outwork_areas(placed).chimney;
        let (mut slants, mut ridges) = (0, 0);
        for y in low[1]..high[1] {
            for at in (low[2]..high[2]).flat_map(|z| (low[0]..high[0]).map(move |x| [x, y, z])) {
                let Some(facing) = uphill(at) else { continue };
                slants += 1;
                let local: [i32; 3] = std::array::from_fn(|axis| at[axis] - origin[axis]);
                assert_eq!(spelled.voxel_at(local[0], local[1], local[2], 1), word(at), "{what}: {at:?}");
                let next = ahead(at, facing);
                let ridge = uphill(next).is_some_and(|other| other.turns() == (facing.turns() + 2) % 4);
                ridges += usize::from(ridge);
                // The eaves' ends beside the chimney run into it.
                let at_chimney = chimney.is_some_and(|Area { min, max }| {
                    (min[0]..max[0]).contains(&next[0]) && (min[1]..max[1]).contains(&next[2])
                });
                let goes_on = uphill([next[0], next[1] + 1, next[2]]) == Some(facing);
                assert!(ridge || goes_on || at_chimney, "{what}: {at:?}");
            }
        }
        assert!(ridges > 0 && slants > 4 * ridges, "{what}: {slants} slants, {ridges} at the ridge");
    });
}

#[test]
fn every_block_of_a_roof_of_slants_rises_to_the_next_or_to_the_ridge() {
    let set = slate_set();
    check_every_roof(&set, set.buildings(), Axis::X);
    // Only a ridge along z has sides that a mirrored house swaps.
    let mut buildings = set.buildings().clone();
    for layout in slate_house(&mut buildings).layouts.values_mut() {
        let RoofDef::Pitched { ridge_along, .. } = &mut layout.roof else { panic!("a gable") };
        *ridge_along = Axis::Z;
    }
    check_every_roof(&set, &buildings, Axis::Z);
}

/// The errors' codes and spots of the slate house's set with `change` made to its buildings.
pub(super) fn refused(change: impl FnOnce(&mut BuildingsContent)) -> Vec<(&'static str, String)> {
    whole_errors(change).into_iter().map(|error| (error.code, error.spot)).collect()
}

/// The same errors whole.
pub(super) fn whole_errors(change: impl FnOnce(&mut BuildingsContent)) -> Vec<CheckError> {
    let set = slate_set();
    let mut buildings = set.buildings().clone();
    change(&mut buildings);
    validate_all(&buildings, set.blocks()).err().unwrap_or_default()
}

pub(super) fn slate_house(content: &mut BuildingsContent) -> &mut crate::content::BuildingPlan {
    content.plans.get_mut(HOUSE).expect("the slate house")
}

#[test]
fn a_plan_that_lays_a_slant_anywhere_but_on_a_roof_of_one_to_one_is_refused() {
    assert_eq!(refused(|_| {}), []);
    let slate_for = |role: &'static str| {
        refused(move |content| {
            for look in slate_house(content).looks.values_mut() {
                assert!(look.blocks.insert(role.to_owned(), SLATE.to_owned()).is_some(), "the look has a {role}");
            }
        })
    };
    let looks: Vec<String> = slate_set().buildings().plans[HOUSE].looks.keys().cloned().collect();
    for role in ["gable", "slab", "stair"] {
        let each: Vec<_> = looks.iter().map(|look| ("C02", format!("looks.{look}.blocks.{role}"))).collect();
        assert_eq!(slate_for(role), each, "a {role} of slants");
    }
    let steeper = refused(|content| {
        for layout in slate_house(content).layouts.values_mut() {
            let RoofDef::Pitched { rise, .. } = &mut layout.roof else { panic!("a gable") };
            *rise = 2;
        }
    });
    assert!(steeper.contains(&("C02", format!("looks.{}.blocks.roof", looks[0]))), "{steeper:?}");
}

#[test]
fn a_look_never_changes_a_roofs_shape() {
    let one_flat = refused(|content| {
        let look = slate_house(content).looks.values_mut().next_back().expect("a look");
        let wall = look.blocks["gable"].clone();
        look.blocks.insert("roof".to_owned(), wall);
    });
    assert_eq!(one_flat, [("C02", "looks.*.blocks.roof".to_owned())]);
}

#[test]
fn a_set_whose_ground_holds_no_shapes_is_refused_a_plan_that_lays_one() {
    let set = slate_set();
    let refusal = set.buildings().validate_square(set.blocks()).expect_err("a plan with slants");
    assert!(refusal.starts_with(&format!("plan {HOUSE} lays a slant")), "{refusal}");
    let mut without = set.buildings().clone();
    without.plans.remove(HOUSE);
    assert_eq!(without.validate_square(set.blocks()), Ok(()));
}

#[test]
fn no_generator_lays_a_shape() {
    let set = slate_set();
    let refusal = set.blocks().generated_id(SLATE).expect_err("a slant");
    assert!(refusal.contains("which only a building lays"), "{refusal}");
    let mut worldgen = set.worldgen();
    assert_eq!(worldgen.validate_against_blocks(&set.table()), Ok(()));
    let ladder = worldgen.ladder;
    let (facing, _) = set.blocks().in_id_order().nth(usize::from(ladder) - 1).expect("the roles' ladder");
    let refusal = set.blocks().generated_id(facing).expect_err("a ladder's facing");
    assert!(refusal.contains("which only a building lays"), "{refusal}");
    for id in [ladder, set.blocks().id(SLATE).expect("the set's slant")] {
        worldgen.surface = id;
        let refusal = worldgen.validate_against_blocks(&set.table()).expect_err("a surface of a shape");
        assert!(refusal.contains("which only a building lays"), "{refusal}");
    }
    assert_eq!(Voxel::bare(worldgen.surface).map(Voxel::mode), Some(RampMode::Default), "as a generator would lay it");
}
