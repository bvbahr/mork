//! What a porch and a chimney have to keep to (C10): the porch's door and posts and the chimney's gable for the plan
//! as it is written, and what they stand before in each variant.

use std::collections::{BTreeMap, BTreeSet};

use super::super::{Axis, BuildingPlan, ChimneyDef, Dir, LetterDef, MAX_PORCH_WIDTH, PorchDef, RoofDef};
use super::variant::VariantCtx;
use super::{ErrorBag, RoleContract, check_error};
use crate::world::block::AIR;

/// The least height of a porch's posts: what a body needs to walk under its roof.
const MIN_POST_HEIGHT: u8 = 4;
/// The least width of a chimney, of which one column is left over its shoulder.
const MIN_CHIMNEY_WIDTH: u16 = 3;

pub(super) fn validate_plan_outworks(
    plan_name: &str,
    plan: &BuildingPlan,
    letter_chars: &BTreeMap<char, &LetterDef>,
    roles_needed: &mut BTreeSet<(String, RoleContract)>,
    errors: &mut ErrorBag,
) {
    if let Some(porch) = &plan.porch {
        roles_needed.insert((porch.deck_role.clone(), RoleContract::SolidCube));
        roles_needed.insert((porch.post_role.clone(), RoleContract::Post));
        validate_porch(plan_name, plan, porch, letter_chars, errors);
    }
    if let Some(chimney) = &plan.chimney {
        roles_needed.insert((chimney.role.clone(), RoleContract::SolidCube));
        validate_chimney(plan_name, plan, chimney, errors);
    }
}

fn validate_porch(
    plan_name: &str,
    plan: &BuildingPlan,
    porch: &PorchDef,
    letter_chars: &BTreeMap<char, &LetterDef>,
    errors: &mut ErrorBag,
) {
    let mut refuse = |code, spot: &str, why: String| errors.push(check_error(code, plan_name, "static", spot, why));
    let mut letter = porch.door.chars();
    let is_door = letter.next().is_some_and(|ch| matches!(letter_chars.get(&ch), Some(LetterDef::Door { .. })));
    if !is_door || letter.next().is_some() {
        refuse("C02", "porch.door", format!("'{}' is no door letter of the plan", porch.door));
        return;
    }
    if !(MIN_POST_HEIGHT..=plan.storey_height).contains(&porch.height) {
        let (height, most) = (porch.height, plan.storey_height);
        refuse("C10", "porch.height", format!("posts {height} high, outside {MIN_POST_HEIGHT}..={most}"));
    }
    if porch.posts.is_empty() || !porch.posts.is_sorted_by(|a, b| a < b) {
        refuse("C10", "porch.posts", "posts must be one or more, in rising order".to_owned());
        return;
    }
    let grounds: BTreeSet<&String> = plan.layouts.values().filter_map(|layout| layout.storeys.first()).collect();
    for ground in grounds {
        let runs = plan.storeys[ground].outer_runs(&porch.door);
        let &[(_, from, to)] = runs.as_slice() else {
            let times = runs.len();
            refuse(
                "C10",
                "porch.door",
                format!("door '{}' stands {times} times in the outer walls of storey '{ground}', not once", porch.door),
            );
            continue;
        };
        let doorway = porch.before..porch.before + (to - from);
        let width = doorway.end + porch.after;
        if width > MAX_PORCH_WIDTH {
            refuse("C10", "porch.width", format!("a deck {width} wide is over {MAX_PORCH_WIDTH}"));
        }
        for &post in &porch.posts {
            if post >= width {
                refuse("C10", "porch.posts", format!("post {post} is past the deck's {width} columns"));
            } else if post + 1 >= doorway.start && post <= doorway.end {
                let (first, last) = (doorway.start, doorway.end - 1);
                let why = format!("post {post} is within one of the doorway's columns {first}..={last}");
                refuse("C10", "porch.posts", why);
            }
        }
    }
}

fn validate_chimney(plan_name: &str, plan: &BuildingPlan, chimney: &ChimneyDef, errors: &mut ErrorBag) {
    let mut refuse = |spot: &str, why: String| errors.push(check_error("C10", plan_name, "static", spot, why));
    let (axis, wall) = match chimney.side {
        Dir::Pz | Dir::Nz => (Axis::X, plan.width),
        Dir::Px | Dir::Nx => (Axis::Z, plan.depth),
    };
    for (name, layout) in &plan.layouts {
        // A gable stands across its ridge.
        if !matches!(layout.roof, RoofDef::Pitched { ridge_along, .. } if ridge_along != axis) {
            let side = chimney.side.name();
            refuse("chimney.side", format!("side '{side}' of layout '{name}' is no gable"));
        }
    }
    let [from, to] = chimney.span;
    if from + MIN_CHIMNEY_WIDTH > to || to > wall {
        let why = format!("columns {from}..{to} are fewer than {MIN_CHIMNEY_WIDTH} or past the wall's {wall}");
        refuse("chimney.span", why);
    }
    for (name, band) in &plan.stretches {
        if band.axis == axis && band.from < to && from < band.from + band.width {
            refuse("chimney.span", format!("stretch '{name}' goes through the chimney"));
        }
    }
}

/// What a variant's porch and chimney stand before: a deck keeps to its wall and to its one door, and behind a
/// chimney the wall is whole.
pub(super) fn check_outworks(ctx: &VariantCtx<'_>, errors: &mut ErrorBag) {
    let var = ctx.var;
    let wall_len = |side: Dir| if matches!(side, Dir::Pz | Dir::Nz) { var.stretched_w } else { var.stretched_d };
    let wall_cell = |side: Dir, along: i32| match side {
        Dir::Nz => (along, 0),
        Dir::Pz => (along, var.stretched_d - 1),
        Dir::Nx => (0, along),
        Dir::Px => (var.stretched_w - 1, along),
    };
    // The first door or gate in columns `from..to` of a side's ground storey, but for the letter `own`.
    let opening = |side: Dir, from: i32, to: i32, own: &str| {
        (from.max(0)..to.min(wall_len(side))).find(|&along| {
            let (sx, sz) = wall_cell(side, along);
            let cell = usize::try_from(sz * var.stretched_w + sx).expect("a cell of the wall");
            let letter = var.storeys[0][cell];
            let opens = matches!(var.letters.get(&letter), Some(LetterDef::Door { .. } | LetterDef::Gate { .. }));
            opens && !own.starts_with(letter)
        })
    };
    let deck = var.porch.as_ref().map(|porch| (porch.side, porch.from, porch.from + porch.width));
    if let (Some(porch), Some((side, from, to))) = (&var.porch, deck) {
        if from < 0 || to > wall_len(side) {
            let why = format!("the deck's columns {from}..{to} go past the wall's {}", wall_len(side));
            errors.push(ctx.err("C10", "porch.width", why));
        } else if let Some(along) = opening(side, from - 1, to + 1, &porch.def.door) {
            errors.push(ctx.err("C10", "porch.width", format!("the deck lies before another opening, at {along}")));
        }
    }
    let Some(chimney) = &var.chimney else { return };
    // Its whole foot, which stands under the floor also where the shoulder is at the floor.
    let [from, to] = var.chimney_span(chimney, -1);
    if deck.is_some_and(|(side, low, high)| side == chimney.side && low < to && from < high) {
        errors.push(ctx.err("C10", "chimney.span", "the chimney stands on the porch"));
    }
    if let Some(along) = opening(chimney.side, from - 1, to + 1, "") {
        errors.push(ctx.err("C10", "chimney.span", format!("the chimney stands in the way of the opening at {along}")));
        return;
    }
    let bare = (0..var.roof_max_y).find_map(|ly| {
        let [from, to] = var.chimney_span(chimney, ly);
        (from..to).map(|along| (wall_cell(chimney.side, along), ly)).find(|&((sx, sz), ly)| {
            let wall = var.block_at_stretched(sx, ly, sz, -var.slab_depth);
            wall.is_some_and(|id| id == AIR || !ctx.is_solid(id) || !ctx.is_opaque(id))
        })
    });
    if let Some(((sx, sz), ly)) = bare {
        let why = format!("the wall behind the chimney is open or has a window at ({sx},{ly},{sz})");
        errors.push(ctx.err("C10", "chimney.span", why));
    }
}
