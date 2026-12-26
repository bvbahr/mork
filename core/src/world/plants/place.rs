//! Deterministic, whole-number placement of plants (`rule.rs.txt`, `DESIGN.md` §2).

use super::{
    CELL, CELLS_PER_COLUMN, CELLS_PER_COLUMN_SIDE, CLEAR_OF_BUILT, ColumnPlants, Grow, LARGE_RADIUS, MOUTH,
    PLANT_SALT_KIND, PLANT_SALT_SPOT, PLANT_SALT_WOOD, Plant, PlantRules, SMALL_RADIUS,
};
use crate::world::coords::ColumnPos;
use crate::world::map::{List, Map, NODE, Q, SQUARE, value_noise};
use crate::world::worldgen::mix;

/// In 1024ths of a voxel rise per voxel run: 8 deg = 144, 25 deg = 477, 40 deg = 859, 50 deg = 1220.
const STEEP_8_DEG: i64 = 144;
const STEEP_25_DEG: i64 = 477;
const STEEP_40_DEG: i64 = 859;
const STEEP_50_DEG: i64 = 1220;

/// 2D draw delegates to `worldgen::mix` with vertical coordinate 0 (part of the world contract).
#[inline]
fn draw(seed: u64, salt: u64, at: [i64; 2]) -> u64 {
    mix(seed, salt, at[0] as i32, 0, at[1] as i32)
}

#[derive(Clone, Copy)]
struct Drawn {
    at: [i64; 2],
    large: bool,
    rank: (u64, i64, i64),
    want: i64,
    kind: i64,
    dead: i64,
    shift: [i64; 2],
    look: u16,
}

#[inline]
fn drawn(seed: u64, cell: [i64; 2]) -> Drawn {
    let h = draw(seed, PLANT_SALT_SPOT, cell);
    let k = draw(seed, PLANT_SALT_KIND, cell);
    let large = (k >> 40).is_multiple_of(8);
    let shift = |bits: u64| ((bits & 15) as i64 * 2 - 15) * 2;
    Drawn {
        at: [cell[0] * CELL * Q + (h & 2047) as i64, cell[1] * CELL * Q + ((h >> 11) & 2047) as i64],
        large,
        // The greater stands: large before small, then the drawn number, then cell x, then z.
        rank: ((u64::from(large) << 40) | ((h >> 24) & 0xff_ffff_ffff), cell[0], cell[1]),
        want: (k & 65535) as i64,
        kind: ((k >> 16) & 255) as i64,
        dead: ((k >> 24) & 255) as i64,
        shift: [shift(k >> 32), shift(k >> 36)],
        look: (k >> 48) as u16,
    }
}

fn stands_free(seed: u64, cell: [i64; 2]) -> Option<Drawn> {
    let me = drawn(seed, cell);
    for dz in -1..=1 {
        for dx in -1..=1 {
            if (dx, dz) == (0, 0) {
                continue;
            }
            let other = drawn(seed, [cell[0] + dx, cell[1] + dz]);
            let least = if me.large || other.large { 8 * Q } else { 4 * Q };
            let off = [other.at[0] - me.at[0], other.at[1] - me.at[1]];
            if other.rank > me.rank && off[0] * off[0] + off[1] * off[1] < least * least {
                return None;
            }
        }
    }
    Some(me)
}

/// Slow wood-cover noise in `0..=65280`, matching the map's own fields.
#[inline]
pub fn wood_field(seed: u64, x: i64, z: i64) -> i64 {
    (2 * value_noise(seed, PLANT_SALT_WOOD[0], x, z, 8) + value_noise(seed, PLANT_SALT_WOOD[1], x, z, 6)) / 3
}

/// Linear fade: 256 at or below `from`, 0 at or above `to`, floored toward zero.
#[inline]
fn fade(v: i64, from: i64, to: i64) -> i64 {
    (to - v).clamp(0, to - from) * 256 / (to - from)
}

/// Wood cover (`edge`, `thick`, `lone`) blends by `Map::shares` at `(x, z)`; `rock`, `steep`,
/// `dead`, `treeline` and kind lists come from `Map::nearest_country` at `(x + shift[0], z + shift[1])`.
fn grows(map: &Map, rules: &PlantRules, seed: u64, x: i64, z: i64, shift: [i64; 2]) -> (i64, Grow, usize) {
    let (shares, whole, _) = map.shares(seed, x, z);
    let nearest = map.nearest_country(seed, x + shift[0], z + shift[1]);
    let blend =
        |of: fn(&Grow) -> i64| shares.iter().zip(&rules.countries).map(|(&s, c)| s * of(&c.grow)).sum::<i64>() / whole;
    let mut g = rules.countries[nearest].grow;
    g.edge = blend(|g| g.edge);
    g.thick = blend(|g| g.thick);
    g.lone = blend(|g| g.lone);
    let ramp = ((wood_field(seed, x, z) - g.edge * Q) * 256 / (8 * Q)).clamp(0, 256);
    (g.lone + (g.thick - g.lone) * ramp / 256, g, nearest)
}

/// The facet `at` lies on: ground height (256ths of a voxel) and steepness (1024ths).
#[inline]
fn facet_with(mut foot_ground: impl FnMut(i64, i64) -> i64, at: [i64; 2]) -> (i64, i64) {
    let [nx, nz] = at.map(|c| c.div_euclid(NODE * Q) * NODE);
    let [f, g] = at.map(|c| c.rem_euclid(NODE * Q));
    let a = foot_ground(nx, nz);
    let c = foot_ground(nx + NODE, nz + NODE);
    let (b, first, second) =
        if f >= g { (foot_ground(nx + NODE, nz), f, g) } else { (foot_ground(nx, nz + NODE), g, f) };
    let (u, v) = (b - a, c - b);
    (a + (u * first + v * second).div_euclid(NODE * Q), (u * u + v * v).isqrt())
}

fn eval_cell(
    map: &Map,
    rules: &PlantRules,
    list: &List,
    seed: u64,
    cell: [i64; 2],
    foot_ground: impl FnMut(i64, i64) -> i64,
) -> Option<Plant> {
    let me = stands_free(seed, cell)?;
    let [x, z] = me.at.map(|c| c.div_euclid(Q));
    let (tree, g, nearest) = grows(map, rules, seed, x, z, me.shift);
    let (height, steep) = facet_with(foot_ground, me.at);
    let line_fade = match g.treeline {
        Some([from, to]) => fade(height, from * Q, to * Q),
        None => 256,
    };
    // `fade` floors toward zero, so `256 - fade(steep, 144, 477)` rounds the rising rock ramp UP.
    let tree = tree * fade(steep, STEEP_25_DEG, STEEP_40_DEG) * line_fade / 256;
    let rocks =
        if steep >= STEEP_50_DEG { 0 } else { g.rock * 256 + g.steep * (256 - fade(steep, STEEP_8_DEG, STEEP_25_DEG)) };
    let rocks = rocks * (65536 - tree) / 65536;
    if me.want >= tree + rocks {
        return None;
    }

    let keep = (CLEAR_OF_BUILT + if me.large { LARGE_RADIUS } else { SMALL_RADIUS }) * Q;
    if list.yields_spot(map, me.at, keep, MOUTH * Q) {
        return None;
    }

    let lists = &rules.countries[nearest];
    let size = usize::from(me.large);
    let kind = if me.want >= tree {
        lists.rocks[size].pick(me.kind)
    } else if me.dead < g.dead {
        lists.dead
    } else {
        lists.trees[size].pick(me.kind)
    };
    Some(Plant { at: me.at, height, steep, kind, large: me.large, look: me.look })
}

/// Evaluates one 4 m cell directly against `list` (which must belong to `cell`'s map square).
pub fn plant_at_cell(map: &Map, rules: &PlantRules, list: &List, seed: u64, cell: [i64; 2]) -> Option<Plant> {
    debug_assert_eq!(
        cell.map(|c| (c * CELL).div_euclid(SQUARE)),
        list.square(),
        "cell {cell:?} does not lie in list's square {:?}",
        list.square()
    );
    eval_cell(map, rules, list, seed, cell, |nx, nz| list.foot(map, seed, nx, nz).ground)
}

/// Evaluates all four 4 m cells of `column`, skipping cells set in `removed_mask` and reusing any
/// shared 2 m ground lattice nodes across the column on the stack (zero allocation).
pub fn column_plants(
    map: &Map,
    rules: &PlantRules,
    list: &List,
    seed: u64,
    column: ColumnPos,
    removed_mask: u8,
) -> ColumnPlants {
    let voxel_origin = [i64::from(column.x) * 16, i64::from(column.z) * 16];
    debug_assert_eq!(
        voxel_origin.map(|v| v.div_euclid(SQUARE)),
        list.square(),
        "column {column:?} does not lie in list's square {:?}",
        list.square()
    );
    let mut nodes = [None::<i64>; 25];
    let mut plants = [None; CELLS_PER_COLUMN];
    let cell_origin = [i64::from(column.x) * CELLS_PER_COLUMN_SIDE, i64::from(column.z) * CELLS_PER_COLUMN_SIDE];
    for oz in 0..2_i64 {
        for ox in 0..2_i64 {
            let idx = (oz * 2 + ox) as usize;
            if (removed_mask & (1u8 << idx)) != 0 {
                continue;
            }
            plants[idx] = eval_cell(map, rules, list, seed, [cell_origin[0] + ox, cell_origin[1] + oz], |nx, nz| {
                let ix = ((nx - voxel_origin[0]) / NODE) as usize;
                let iz = ((nz - voxel_origin[1]) / NODE) as usize;
                let slot = &mut nodes[iz * 5 + ix];
                *slot.get_or_insert_with(|| list.foot(map, seed, nx, nz).ground)
            });
        }
    }
    ColumnPlants { plants }
}
