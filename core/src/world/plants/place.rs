//! Deterministic, whole-number placement of plants (`rule.rs.txt`, `DESIGN.md` §2).

use super::{
    CELL, CELLS_PER_COLUMN, CELLS_PER_COLUMN_SIDE, CLEAR_OF_BUILT, ColumnPlants, Grow, LARGE_RADIUS, MOUTH,
    PLANT_SALT_KIND, PLANT_SALT_SPOT, PLANT_SALT_WOOD, Plant, PlantKind, PlantRules, SMALL_RADIUS,
};
use crate::content::Dir;
use crate::world::coords::ColumnPos;
use crate::world::ground::{BuiltBuilding, OutsideDoor, SquareView};
use crate::world::map::{List, Map, NODE, Q, SQUARE, value_noise};
use crate::world::worldgen::mix;

/// Millimetres per voxel (`0.5 m`).
const VOXEL_MM: i64 = 500;
/// Minimum horizontal clearance kept between any tree trunk or rock and the outer edge of an
/// exterior building entrance's landing/steps, in millimetres (`1.5 m`).
const ENTRANCE_CLEAR_MM: i64 = 1_500;
/// Smallest drawing scale applied to a plant mesh (`0.88` to `1.0`, `client/src/plants_scene.c`),
/// in percent. A smaller tree's crown starts lower than its scale-1 `crown_min_y_mm`.
pub(super) const MIN_PLANT_SCALE_PERCENT: i64 = 88;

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

/// The facet `at` lies on: ground height (256ths of a voxel), and how it rises along x and z (1024ths).
#[inline]
fn facet_with(mut foot_ground: impl FnMut(i64, i64) -> i64, at: [i64; 2]) -> (i64, [i64; 2]) {
    let [nx, nz] = at.map(|c| c.div_euclid(NODE * Q) * NODE);
    let [f, g] = at.map(|c| c.rem_euclid(NODE * Q));
    let a = foot_ground(nx, nz);
    let c = foot_ground(nx + NODE, nz + NODE);
    let (b, first, second) =
        if f >= g { (foot_ground(nx + NODE, nz), f, g) } else { (foot_ground(nx, nz + NODE), g, f) };
    let (u, v) = (b - a, c - b);
    (a + (u * first + v * second).div_euclid(NODE * Q), if f >= g { [u, v] } else { [v, u] })
}

/// What a rise of a metre to a metre counts as.
pub const RISE_ONE: i64 = NODE * Q;

/// How the facet `plant` stands on rises along x and z, in `RISE_ONE`ths. Its `steep` is this one's length.
pub fn plant_rise(map: &Map, list: &List, seed: u64, plant: &Plant) -> [i64; 2] {
    facet_with(|nx, nz| list.foot(map, seed, nx, nz).ground, plant.at).1
}

/// Whole-number check (`D-276Z5EFVMZJ73CIW`) whether any placed building in `buildings` rejects a
/// plant of `kind` standing on natural ground `height` at `at` (both in `Q`ths of a voxel):
/// - trunk or rock 3D box overlapping a building's wider bounds (`bounds_min..bounds_max`, taking
///   in walls, overhang, foundation, landings and steps),
/// - tree crown 3D box overlapping those bounds (a crown may hang over a roof's edge only when its
///   bottom starts at or above `bounds_max[1]` so it does not go through the roof), or
/// - trunk or rock standing within `1.5 m` before any exterior entrance's landing/steps.
pub(super) fn building_yields_plant(
    buildings: &[BuiltBuilding],
    doors: &[OutsideDoor],
    at: [i64; 2],
    height: i64,
    kind: &PlantKind,
) -> bool {
    if buildings.is_empty() {
        return false;
    }
    let env = kind.shape.envelope();
    let px = at[0] * VOXEL_MM;
    let pz = at[1] * VOXEL_MM;
    let py = height * VOXEL_MM;
    let body_r = i64::from(kind.radius_mm.max(env.body_radius_mm)) * Q;
    let has_crown = env.crown_radius_mm > 0;
    let crown_r = if has_crown { i64::from(env.crown_radius_mm) * Q } else { 0 };
    let ent_margin = ENTRANCE_CLEAR_MM * Q + body_r;
    let coarse_r = body_r.max(crown_r).max(ent_margin);
    let y_lo = py + i64::from(env.min_y_mm) * Q;
    let y_hi = py + i64::from(env.max_y_mm.max(kind.height_mm)) * Q;
    let crown_min_y_mm = (i64::from(env.crown_min_y_mm) * MIN_PLANT_SCALE_PERCENT).div_euclid(100);
    let crown_lo = py + crown_min_y_mm * Q;

    for b in buildings {
        let bmin_x = i64::from(b.bounds_min[0]) * VOXEL_MM * Q;
        let bmax_x = i64::from(b.bounds_max[0]) * VOXEL_MM * Q;
        if px + coarse_r <= bmin_x || px - coarse_r >= bmax_x {
            continue;
        }
        let bmin_z = i64::from(b.bounds_min[2]) * VOXEL_MM * Q;
        let bmax_z = i64::from(b.bounds_max[2]) * VOXEL_MM * Q;
        if pz + coarse_r <= bmin_z || pz - coarse_r >= bmax_z {
            continue;
        }
        let bmin_y = i64::from(b.bounds_min[1]) * VOXEL_MM * Q;
        let bmax_y = i64::from(b.bounds_max[1]) * VOXEL_MM * Q;

        if px - body_r < bmax_x
            && px + body_r > bmin_x
            && pz - body_r < bmax_z
            && pz + body_r > bmin_z
            && y_lo < bmax_y
            && y_hi > bmin_y
        {
            return true;
        }
        if has_crown
            && px - crown_r < bmax_x
            && px + crown_r > bmin_x
            && pz - crown_r < bmax_z
            && pz + crown_r > bmin_z
            && crown_lo < bmax_y
            && y_hi > bmin_y
        {
            return true;
        }
        for acc in b.doors.of(doors) {
            let count = i64::from(acc.strip_count());
            let lat_lo = i64::from(acc.lat_min) * VOXEL_MM * Q;
            let lat_hi = i64::from(acc.lat_max()) * VOXEL_MM * Q;
            let (out_d, lat_d) = match acc.outward {
                Dir::Pz => {
                    let edge = (i64::from(acc.wall) + 1 + count) * VOXEL_MM * Q;
                    (pz - edge, (lat_lo - px).max(px - lat_hi).max(0))
                }
                Dir::Nz => {
                    let edge = (i64::from(acc.wall) - count) * VOXEL_MM * Q;
                    (edge - pz, (lat_lo - px).max(px - lat_hi).max(0))
                }
                Dir::Px => {
                    let edge = (i64::from(acc.wall) + 1 + count) * VOXEL_MM * Q;
                    (px - edge, (lat_lo - pz).max(pz - lat_hi).max(0))
                }
                Dir::Nx => {
                    let edge = (i64::from(acc.wall) - count) * VOXEL_MM * Q;
                    (edge - px, (lat_lo - pz).max(pz - lat_hi).max(0))
                }
            };
            if out_d >= -body_r && out_d < ent_margin && lat_d < ent_margin {
                let o = out_d.max(0);
                if o * o + lat_d * lat_d < ent_margin * ent_margin {
                    return true;
                }
            }
        }
    }
    false
}

fn eval_cell(
    map: &Map,
    rules: &PlantRules,
    built: SquareView<'_>,
    seed: u64,
    cell: [i64; 2],
    foot_ground: impl FnMut(i64, i64) -> i64,
) -> Option<Plant> {
    let me = stands_free(seed, cell)?;
    let [x, z] = me.at.map(|c| c.div_euclid(Q));
    let (tree, g, nearest) = grows(map, rules, seed, x, z, me.shift);
    let (height, [u, v]) = facet_with(foot_ground, me.at);
    let steep = (u * u + v * v).isqrt();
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
    if built.list.yields_spot(map, seed, me.at, keep, MOUTH * Q) {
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
    if building_yields_plant(built.buildings, built.doors, me.at, height, rules.kind(kind)) {
        return None;
    }
    Some(Plant { at: me.at, height, steep, kind, large: me.large, look: me.look })
}

/// Evaluates one 4 m cell directly against `built` (which must belong to `cell`'s map square).
pub fn plant_at_cell(map: &Map, rules: &PlantRules, built: SquareView<'_>, seed: u64, cell: [i64; 2]) -> Option<Plant> {
    debug_assert_eq!(
        cell.map(|c| (c * CELL).div_euclid(SQUARE)),
        built.list.square(),
        "cell {cell:?} does not lie in built's square {:?}",
        built.list.square()
    );
    eval_cell(map, rules, built, seed, cell, |nx, nz| built.list.foot(map, seed, nx, nz).ground)
}

/// Evaluates all four 4 m cells of `column`, skipping cells set in `removed_mask` and reusing any
/// shared 2 m ground lattice nodes across the column on the stack (zero allocation).
pub fn column_plants(
    map: &Map,
    rules: &PlantRules,
    built: SquareView<'_>,
    seed: u64,
    column: ColumnPos,
    removed_mask: u8,
) -> ColumnPlants {
    let voxel_origin = [i64::from(column.x) * 16, i64::from(column.z) * 16];
    debug_assert_eq!(
        voxel_origin.map(|v| v.div_euclid(SQUARE)),
        built.list.square(),
        "column {column:?} does not lie in built's square {:?}",
        built.list.square()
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
            plants[idx] = eval_cell(map, rules, built, seed, [cell_origin[0] + ox, cell_origin[1] + oz], |nx, nz| {
                let ix = ((nx - voxel_origin[0]) / NODE) as usize;
                let iz = ((nz - voxel_origin[1]) / NODE) as usize;
                let slot = &mut nodes[iz * 5 + ix];
                *slot.get_or_insert_with(|| built.list.foot(map, seed, nx, nz).ground)
            });
        }
    }
    ColumnPlants { plants }
}
