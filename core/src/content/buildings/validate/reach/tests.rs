use std::collections::{BTreeMap, BTreeSet};

use super::super::{MAX_BUILDING_ERRORS, validate_variant};
use super::*;
use crate::content::SharedContent;
use crate::content::tests_support::base_shared;
use crate::world::buildings::{ExpandedVariant, VariantKey, enumerate_stretches};

type Cell = (i32, i32, i32);

/// What each voxel of the grid is, asked of the variant one by one, with the open doors' leaves solid.
fn cells_one_by_one(ctx: &VariantCtx<'_>, doors: &[DoorInstance], dims: GridDims) -> BTreeMap<Cell, u8> {
    let leaves: BTreeSet<Cell> = (doors.iter())
        .flat_map(|door| (door.base_y..door.base_y + door.height).map(move |y| (door, y)))
        .flat_map(|(door, y)| door.leaf.map(|(x, z)| (x, y, z)))
        .collect();
    let mut cells = BTreeMap::new();
    for y in -1..dims.max_y {
        for z in dims.min_z..dims.max_z {
            for x in dims.min_x..dims.max_x {
                let block = ctx.vox(x, y, z);
                let solid = y < 0 || ctx.is_solid(block) || leaves.contains(&(x, y, z));
                let rung = y >= 0 && ctx.is_ladder(block);
                cells.insert((x, y, z), (u8::from(solid) * F_SOLID) | (u8::from(rung) * F_LADDER));
            }
        }
    }
    cells
}

/// The cells a 2×2×4 box is clear at, and of those the ones it stands at, by the rule as it is told.
fn boxes_one_by_one(cells: &BTreeMap<Cell, u8>, dims: GridDims) -> [BTreeSet<Cell>; 2] {
    let has = |cell: Cell, what| cells.get(&cell).is_some_and(|is| is & what != 0);
    let columns = |(x, z)| [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)];
    let (mut clear, mut stood) = (BTreeSet::new(), BTreeSet::new());
    for &(x, y, z) in cells.keys() {
        let whole = y >= 0 && y + 4 < dims.max_y && x + 1 < dims.max_x && z + 1 < dims.max_z;
        if !whole || columns((x, z)).iter().any(|&(x, z)| (y..y + 4).any(|y| has((x, y, z), F_SOLID))) {
            continue;
        }
        clear.insert((x, y, z));
        let bears = |&(x, z): &(i32, i32)| {
            has((x, y - 1, z), F_SOLID) || (has((x, y - 1, z), F_LADDER) && !has((x, y, z), F_LADDER))
        };
        let (on, off): (Vec<_>, Vec<_>) = columns((x, z)).into_iter().partition(bears);
        if on.len() >= 2 && off.iter().all(|&(x, z)| has((x, y - 2, z), F_SOLID)) {
            stood.insert((x, y, z));
        }
    }
    [clear, stood]
}

/// Every cell a body walks to from outside, a step at a time.
fn walked_one_by_one([clear, stood]: &[BTreeSet<Cell>; 2], ladders: Option<&LadderEdges>) -> BTreeSet<Cell> {
    let mut walked = BTreeSet::new();
    let mut next = vec![(-3, 0, -3)];
    while let Some((x, y, z)) = next.pop() {
        if !walked.insert((x, y, z)) {
            continue;
        }
        for (nx, nz) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
            let up = clear.contains(&(x, y + 1, z)).then_some((nx, y + 1, nz));
            let down = clear.contains(&(nx, y, nz)).then_some((nx, y - 1, nz));
            next.extend([Some((nx, y, nz)), up, down].into_iter().flatten().filter(|cell| stood.contains(cell)));
        }
        next.extend(ladders.and_then(|edges| edges.get(&(x, y, z))).into_iter().flatten());
    }
    walked
}

/// Checks the marks and the two walks in `scratch` against the grid's cells one by one, and gives what each walks to.
fn holds_one_by_one(
    what: &str,
    dims: GridDims,
    cells: &BTreeMap<Cell, u8>,
    ladders: &LadderEdges,
    scratch: &BfsScratch,
) -> [BTreeSet<Cell>; 2] {
    let boxes = boxes_one_by_one(cells, dims);
    let walked = [Some(ladders), None].map(|ladders| walked_one_by_one(&boxes, ladders));
    for (&cell, &is) in cells {
        let id = dims.idx(cell.0, cell.1, cell.2);
        let [clear, stood] = [0, 1].map(|i| boxes[i].contains(&cell));
        let want = is | (u8::from(clear) * F_CLEAR) | (u8::from(stood) * F_STAND);
        assert_eq!(scratch.flags[id], want, "{what} at {cell:?}");
        let by = [scratch.player_vis[id] == scratch.player_gen, scratch.zombie_vis[id] == scratch.zombie_gen];
        assert_eq!(by, [0, 1].map(|i| walked[i].contains(&cell)), "{what}: a player and a zombie at {cell:?}");
    }
    walked
}

/// The grid is filled by letter; it is what the plan has at each voxel, turned and in a mirror image too.
#[test]
fn a_plan_s_grid_is_what_its_voxels_are_one_by_one() {
    let slate = SharedContent::load(&mork_test_support::content::compiled("trial-slate-house")).expect("the set");
    let mut scratch = BfsScratch::default();
    let (mut outworks, mut rungs, mut way) = (0, 0, 0_u8);
    for shared in [&base_shared(), &slate] {
        let (content, blocks) = (shared.buildings(), shared.blocks());
        let table = blocks.table();
        for (name, plan) in &content.plans {
            for layout in plan.layouts.keys() {
                let key = VariantKey {
                    plan: name.clone(),
                    layout: layout.clone(),
                    look: plan.looks.keys().next().expect("a look").clone(),
                    stretches: enumerate_stretches(plan).pop().expect("a size"),
                    mirror_x: way % 2 == 1,
                    turn: way / 2 % 4,
                };
                way += 3;
                let var = ExpandedVariant::build(key, plan, blocks).expect("expands");
                let ctx = VariantCtx { var: &var, table: &table, vlabel: var.key.label(), pname: name };
                let summary = validate_variant(&var, &content.capacities, &table).expect("a sound variant");
                let (doors, ladders) = (&summary.doors, &summary.ladders);
                let mut none = ErrorBag::new();
                check_reachability(&ctx, doors, &summary.gates, &summary.stairs, ladders, &mut scratch, &mut none);

                let dims = GridDims::new(var.out_w, var.out_d, var.roof_max_y);
                let edges = build_ladder_edges(ladders, var.storey_height, dims, &scratch.flags);
                let cells = cells_one_by_one(&ctx, doors, dims);
                let [player, zombie] = holds_one_by_one(&ctx.vlabel, dims, &cells, &edges, &scratch);
                outworks += u32::from(var.porch.is_some() && var.chimney.is_some());
                rungs += u32::from(player.len() > zombie.len());
            }
        }
    }
    assert!(outworks > 0 && rungs > 0 && way > 24, "{outworks} with outworks, {rungs} with ladders, {way} ways");
}

/// The boxes are marked by row and walked over by index; they are what the rule gives cell by cell, wherever things
/// lie: low ceilings, steps, rungs, and the grid's own edges.
#[test]
fn boxes_and_walks_are_what_the_rule_gives_cell_by_cell_wherever_things_lie() {
    let dims = GridDims::new(6, 4, 8);
    let mut random = 0x9e37_79b9_7f4a_7c15_u64;
    let mut below = |n: u64| {
        random = random.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (random >> 33) % n
    };
    let mut scratch = BfsScratch::default();
    let (mut far, mut up) = (0, 0);
    for grid in 0..60 {
        scratch.prepare(dims.total);
        let mut cells = BTreeMap::new();
        for y in -1..dims.max_y {
            for z in dims.min_z..dims.max_z {
                for x in dims.min_x..dims.max_x {
                    // A floor with steps on it, a ceiling with low spots, and little between them.
                    let one_in = match y {
                        -1 => 1,
                        0 => 5,
                        1 => 15,
                        5.. => 40,
                        _ => 200,
                    };
                    let start = x < -1 && z < -1;
                    let is = match below(one_in) {
                        0 if y < 0 || !start => F_SOLID,
                        1 if below(8) == 0 && !start => F_LADDER,
                        _ => 0,
                    };
                    scratch.flags[dims.idx(x, y, z)] = is;
                    cells.insert((x, y, z), is);
                }
            }
        }
        mark_boxes(dims, &mut scratch.flags, &mut scratch.under_box);
        let boxes = boxes_one_by_one(&cells, dims);
        // A ladder between two places a box is clear at, one of them stood on.
        let mut ladders = LadderEdges::new();
        let place = |of: &BTreeSet<Cell>, at: u64| of.iter().copied().nth(usize::try_from(at).expect("a place"));
        let ends = [&boxes[1], &boxes[0]].map(|of| place(of, below(of.len().max(1) as u64)));
        if let [Some(low), Some(high)] = ends {
            ladders.entry(low).or_default().push(high);
            ladders.entry(high).or_default().push(low);
        }
        let (player, zombie) = (scratch.next_player_gen(), scratch.next_zombie_gen());
        let BfsScratch { flags, player_vis, zombie_vis, reached, .. } = &mut scratch;
        walk_from_outside(dims, flags, Some(&ladders), player_vis, player, reached);
        walk_from_outside(dims, flags, None, zombie_vis, zombie, reached);
        let [_, zombie] = holds_one_by_one(&format!("grid {grid}"), dims, &cells, &ladders, &scratch);
        far += u32::from(zombie.len() > 20);
        up += u32::from(zombie.iter().any(|&(_, y, _)| y > 0));
    }
    assert!(far > 20 && up > 20, "{far} grids walked far over and {up} up a step");
}

/// The refusals of a level's rooms that nobody walks to, by the rule as it is told: a room begins at its first cell, by
/// x and then z, and the rooms come in that order.
fn rooms_one_by_one(ctx: &VariantCtx<'_>, cells: &BTreeMap<Cell, u8>, dims: GridDims) -> Vec<String> {
    let [clear, _] = boxes_one_by_one(cells, dims);
    let inside = |(x, z)| (1..ctx.var.out_w - 1).contains(&x) && (1..ctx.var.out_d - 1).contains(&z);
    let mut flat: BTreeSet<(i32, i32)> = (clear.into_iter())
        .filter(|&(x, y, z)| y == 0 && [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)].into_iter().all(inside))
        .map(|(x, _, z)| (x, z))
        .collect();
    let mut refusals = Vec::new();
    while let Some(first) = flat.pop_first() {
        let (mut room, mut next) = (0, vec![first]);
        while let Some((x, z)) = next.pop() {
            room += 1;
            next.extend([(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)].into_iter().filter(|cell| flat.remove(cell)));
        }
        let why = format!("interior room ({room} cells) has no two-way path from outside (open door leaves solid)");
        refusals.push(ctx.err("C08", format!("hall room({},0,{})", first.0, first.1), why).to_string());
    }
    refusals
}

/// The first refusal is the one that is told, so the rooms' order is a part of the answer.
#[test]
fn rooms_nobody_walks_to_are_refused_in_the_order_of_their_first_cells() {
    let shared = base_shared();
    let (content, blocks) = (shared.buildings(), shared.blocks());
    let table = blocks.table();
    let (name, plan) = content.plans.first_key_value().expect("a plan");
    let key = VariantKey {
        plan: name.clone(),
        layout: plan.layouts.keys().next().expect("a layout").clone(),
        look: plan.looks.keys().next().expect("a look").clone(),
        stretches: enumerate_stretches(plan).pop().expect("a size"),
        mirror_x: false,
        turn: 0,
    };
    let var = ExpandedVariant::build(key, plan, blocks).expect("expands");
    let ctx = VariantCtx { var: &var, table: &table, vlabel: var.key.label(), pname: name };
    let dims = GridDims::new(var.out_w, var.out_d, 8);
    let mut random = 0x9e37_79b9_7f4a_7c15_u64;
    let mut scratch = BfsScratch::default();
    let (mut several, mut crossed) = (0, 0);
    for level in 0..40 {
        scratch.prepare(dims.total);
        let mut cells = BTreeMap::new();
        for z in dims.min_z..dims.max_z {
            for x in dims.min_x..dims.max_x {
                random = random.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                let pillar = (random >> 33).is_multiple_of(8);
                for y in -1..dims.max_y {
                    let is = if y < 0 || pillar { F_SOLID } else { 0 };
                    scratch.flags[dims.idx(x, y, z)] = is;
                    cells.insert((x, y, z), is);
                }
            }
        }
        mark_boxes(dims, &mut scratch.flags, &mut scratch.under_box);
        let gens = (scratch.next_player_gen(), scratch.next_zombie_gen());
        let mut errors = ErrorBag::new();
        let checked = check_level_rooms(&ctx, dims, (0, "hall", false), &scratch, gens, &mut errors);
        let wanted = rooms_one_by_one(&ctx, &cells, dims);
        assert_eq!(checked, wanted.len(), "level {level}");
        let told: Vec<String> = errors.into_vec().iter().map(ToString::to_string).collect();
        assert_eq!(told, wanted[..told.len()], "level {level}");
        assert!(told.len() == wanted.len() || told.len() == MAX_BUILDING_ERRORS, "level {level}: {} told", told.len());
        several += u32::from(told.len() > 1);
        // By z and then x the rooms would come in another order.
        let first_of = |why: &String| {
            let at = why.split_once("room(").and_then(|(_, at)| at.split_once(')')).expect("a room's first cell").0;
            let at: Vec<i32> = at.split(',').map(|c| c.parse().expect("a number")).collect();
            (at[2], at[0])
        };
        crossed += u32::from(!told.iter().map(first_of).is_sorted());
    }
    assert!(several > 20 && crossed > 10, "{several} levels of several rooms, {crossed} where the order tells");
}
