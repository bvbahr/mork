//! The look study's farmhouse and garage as real blocks on the yard (task/look-study, never merged): the cells the
//! study's own buildings hold, so that the pictures of blocks stand where the pictures of models did; and one of the
//! game's own houses in the farmhouse's place (task/roof-shape).

use crate::world::block::{AIR, MorkBlockId};
use crate::world::coords::VoxelPos;
use crate::world::worldgen::{MORK_LOOK_WALL_KINDS, MorkWorldgen};

mod cells;

/// The content keys of those kinds, in the order of the cells' codes (client/look/walls.mjs).
pub(crate) const NAMES: [&str; MORK_LOOK_WALL_KINDS] = [
    "mork.look-walls:plaster",
    "mork.look-walls:soiled_plaster",
    "mork.look-walls:stone",
    "mork.look-walls:soiled_stone",
    "mork.look-walls:brick",
    "mork.look-walls:timber",
    "mork.look-walls:concrete",
    "mork.look-walls:wash",
    "mork.look-walls:blue_paint",
    "mork.look-walls:slate",
    "mork.look-walls:slate_slant_pz",
    "mork.look-walls:slate_slant_px",
    "mork.look-walls:slate_slant_nz",
    "mork.look-walls:slate_slant_nx",
    "mork.look-walls:boards",
    "mork.look-walls:window",
    "mork.look-walls:game_plaster",
    "mork.look-walls:game_soiled_plaster",
    "mork.look-walls:game_wood",
    "mork.look-walls:game_soiled_stone",
    "mork.look-walls:game_brick",
    "mork.look-walls:game_wood_slant_pz",
    "mork.look-walls:game_wood_slant_px",
    "mork.look-walls:game_wood_slant_nz",
    "mork.look-walls:game_wood_slant_nx",
    "mork.natural-world:stone",
    "mork.structures:glass",
    "mork.structures:ladder_px",
];

/// One building's cells, a box of voxels from `low`: a digit a cell, x fastest, then z, then y; 0 leaves the
/// terrain, and `n` is `look_walls[n - 1]`.
struct Walls {
    low: [i32; 3],
    size: [i32; 3],
    cells: &'static [u8],
}

/// The building `MORK_LOOK_WALLS` names, under `MORK_LOOK_GENTLE=yard`: the two stand on one spot.
#[allow(clippy::disallowed_methods, reason = "the look study's stage alone, on a branch that is never merged")]
fn walls() -> Option<&'static Walls> {
    static WALLS: std::sync::LazyLock<Option<&'static Walls>> = std::sync::LazyLock::new(|| {
        std::env::var_os("MORK_LOOK_GENTLE").filter(|v| v == "yard")?;
        match std::env::var("MORK_LOOK_WALLS").ok()?.as_str() {
            "farmhouse" => Some(&cells::FARMHOUSE),
            "farmhouse-steps" => Some(&cells::FARMHOUSE_STEPS),
            "farmhouse-slants" => Some(&cells::FARMHOUSE_SLANTS),
            "farmhouse-slates" => Some(&cells::FARMHOUSE_SLATES),
            "house-today" => Some(&cells::HOUSE_TODAY),
            "house-slates" => Some(&cells::HOUSE_SLATES),
            "house-dressed" => Some(&cells::HOUSE_DRESSED),
            "house-study" => Some(&cells::HOUSE_STUDY),
            "garage" => Some(&cells::GARAGE),
            _ => None,
        }
    });
    *WALLS
}

/// `MORK_LOOK_ROOF_OFFSET=1`: shifts the farmhouse's roof and gables up by 1 voxel (0.5 m) so that
/// every roof course falls half a metre off the 1 m coarse cells (trial step 3).
#[allow(clippy::disallowed_methods, reason = "the look study's trial switch, on a branch that is never merged")]
fn roof_offset() -> bool {
    static OFFSET: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("MORK_LOOK_ROOF_OFFSET").is_some_and(|v| v != "0"));
    *OFFSET
}

/// `MORK_LOOK_ROOF_HOLES=1`: breaks the same three 1 m-wide through-holes in both the stepped and
/// slanted farmhouse roofs (eave, ridge, and gable edge), removing cubes and slants over them; and one in the roof and
/// one in the front wall of the game's house.
#[allow(clippy::disallowed_methods, reason = "the look study's trial switch, on a branch that is never merged")]
fn roof_holes() -> bool {
    static HOLES: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("MORK_LOOK_ROOF_HOLES").is_some_and(|v| v != "0"));
    *HOLES
}

/// Whether farmhouse-local voxel `(i, j, k)` lies in one of the three 1 m through-holes (eave,
/// ridge, or `-x` gable edge).
fn in_roof_hole(i: i32, j: i32, k: i32) -> bool {
    let in_xy = ((-4..=-3).contains(&i) && (4..=5).contains(&k))
        || ((0..=1).contains(&i) && (0..=1).contains(&k))
        || ((-8..=-7).contains(&i) && (2..=3).contains(&k));
    if !in_xy {
        return false;
    }
    let d = if k >= 0 { k } else { -1 - k };
    j >= (12 - d).max(8)
}

/// Whether the game's house's voxel `(i, j, k)` lies in one of its two holes, a metre wide: through the front slope of
/// its roof, and through its front wall, where that takes the left half of a window and the wall beside it.
fn in_house_hole(i: i32, j: i32, k: i32) -> bool {
    (3..=4).contains(&i) && (8..=9).contains(&k) && j >= 7 || (1..=2).contains(&i) && (2..=3).contains(&j) && k == 11
}

/// Whether `walls` is the game's house at one of its steps (client/look/house.mjs).
fn is_house(walls: &Walls) -> bool {
    [&cells::HOUSE_TODAY, &cells::HOUSE_SLATES, &cells::HOUSE_DRESSED, &cells::HOUSE_STUDY]
        .into_iter()
        .any(|house| std::ptr::eq(walls, house))
}

/// Whether `walls` is one of the farmhouses with a roof of blocks, which the roof trial's switches are for.
fn is_roof_trial(walls: &Walls) -> bool {
    [&cells::FARMHOUSE_STEPS, &cells::FARMHOUSE_SLANTS, &cells::FARMHOUSE_SLATES]
        .into_iter()
        .any(|roofed| std::ptr::eq(walls, roofed))
}

/// The farmhouse origin in world voxels (`[51, -8.5, 159] m`).
const FARMHOUSE_BASE: [i32; 3] = [102, -17, 318];

/// The game's house's origin in world voxels (`[47, -7.5, 156] m`).
const HOUSE_BASE: [i32; 3] = [94, -15, 312];

/// The building's block at `v`, or `None` where it leaves the terrain alone or the content has no such block.
pub(crate) fn block(worldgen: &MorkWorldgen, v: VoxelPos) -> Option<MorkBlockId> {
    let walls = walls()?;
    let is_roof_trial = is_roof_trial(walls);
    let mut vy = v.y;
    if roof_offset() && is_roof_trial && v.x < FARMHOUSE_BASE[0] + 8 && vy >= FARMHOUSE_BASE[1] + 8 {
        vy -= 1;
    }
    if roof_holes()
        && is_roof_trial
        && in_roof_hole(v.x - FARMHOUSE_BASE[0], vy - FARMHOUSE_BASE[1], v.z - FARMHOUSE_BASE[2])
    {
        return None;
    }
    if roof_holes() && is_house(walls) && in_house_hole(v.x - HOUSE_BASE[0], v.y - HOUSE_BASE[1], v.z - HOUSE_BASE[2]) {
        return None;
    }
    let [x, y, z] = [v.x - walls.low[0], vy - walls.low[1], v.z - walls.low[2]];
    let [width, height, depth] = walls.size;
    if !(0..width).contains(&x) || !(0..height).contains(&y) || !(0..depth).contains(&z) {
        return None;
    }
    let byte = walls.cells[usize::try_from((y * depth + z) * width + x).ok()?];
    let code = match byte {
        b'0'..=b'9' => usize::from(byte - b'0'),
        b'a'..=b'z' => 10 + usize::from(byte - b'a'),
        _ => return None,
    };
    worldgen.look_walls.get(code.checked_sub(1)?).copied().filter(|&id| id != AIR)
}

/// The highest y the building may put anything at in the column, if it stands over it.
pub(crate) fn top(x: i32, z: i32) -> Option<i32> {
    let walls = walls()?;
    let [width, height, depth] = walls.size;
    let over = (walls.low[0]..walls.low[0] + width).contains(&x) && (walls.low[2]..walls.low[2] + depth).contains(&z);
    let extra = i32::from(roof_offset() && is_roof_trial(walls) && x < FARMHOUSE_BASE[0] + 8);
    over.then_some(walls.low[1] + height - 1 + extra)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::content::SharedContent;
    use crate::world::ChunkPos;
    use crate::world::coords::{AREA, EDGE, VOLUME, local_xyz};
    use crate::world::light::{LightVolume, NEIGHBOUR_COLUMNS, NEIGHBOURS, NO_TOP, neighbour_offset};
    use crate::world::mesh::{MAX_QUADS, Mesher, Quad};

    fn count_house(shared: &SharedContent, walls: &Walls) -> ((usize, usize, usize), (usize, usize, usize), usize) {
        let table = shared.table();
        let ids: Vec<MorkBlockId> = NAMES.iter().map(|name| shared.blocks.id(name).unwrap_or(AIR)).collect();
        let voxel_at = |vx: i32, vy: i32, vz: i32| -> MorkBlockId {
            let [x, y, z] = [vx - walls.low[0], vy - walls.low[1], vz - walls.low[2]];
            let [width, height, depth] = walls.size;
            if !(0..width).contains(&x) || !(0..height).contains(&y) || !(0..depth).contains(&z) {
                return AIR;
            }
            let Ok(idx) = usize::try_from((y * depth + z) * width + x) else {
                return AIR;
            };
            let byte = walls.cells[idx];
            let code = match byte {
                b'0'..=b'9' => usize::from(byte - b'0'),
                b'a'..=b'z' => 10 + usize::from(byte - b'a'),
                _ => return AIR,
            };
            code.checked_sub(1).and_then(|i| ids.get(i).copied()).unwrap_or(AIR)
        };
        let mut used = BTreeSet::new();
        for b in walls.cells {
            let code = match *b {
                b'1'..=b'9' => usize::from(*b - b'0'),
                b'a'..=b'z' => 10 + usize::from(*b - b'a'),
                _ => continue,
            };
            used.insert(NAMES[code - 1]);
        }
        let edge = i32::try_from(EDGE).expect("chunk edge fits i32");
        let xs = walls.low[0].div_euclid(edge)..=(walls.low[0] + walls.size[0] - 1).div_euclid(edge);
        let ys = walls.low[1].div_euclid(edge)..=(walls.low[1] + walls.size[1] - 1).div_euclid(edge);
        let zs = walls.low[2].div_euclid(edge)..=(walls.low[2] + walls.size[2] - 1).div_euclid(edge);
        // The dress draws these in the mesh's place up close.
        let window = shared.blocks.id("mork.look-walls:window").expect("the window is a block");
        let mut mesher = Mesher::new();
        let mut quads = Vec::with_capacity(MAX_QUADS);
        let mut stats = |level: usize| -> (usize, usize, usize) {
            let (mut total_quads, mut cut_sides, mut slopes) = (0, 0, 0);
            for cy in ys.clone() {
                for cz in zs.clone() {
                    for cx in xs.clone() {
                        let centre = ChunkPos::new(cx, cy, cz);
                        let mut volume = LightVolume::new();
                        volume.begin(centre, [&[NO_TOP; AREA]; NEIGHBOUR_COLUMNS]);
                        for n in 0..NEIGHBOURS {
                            let [dx, dy, dz] = neighbour_offset(n);
                            let base_x = (cx + dx) * edge;
                            let base_y = (cy + dy) * edge;
                            let base_z = (cz + dz) * edge;
                            let blocks = (0..VOLUME).map(|i| {
                                let (x, y, z) = local_xyz(i);
                                let [ox, oy, oz] = [x, y, z].map(|c| i32::try_from(c).expect("local coord fits i32"));
                                voxel_at(base_x + ox, base_y + oy, base_z + oz)
                            });
                            volume.lay(n, blocks, &table);
                        }
                        volume.flood(&table);
                        match level {
                            0 => mesher.mesh(&volume, &mut quads),
                            coarse => mesher.mesh_coarse(&volume, coarse, &mut quads),
                        }
                        total_quads += quads.iter().filter(|q| level > 0 || q.block() != window).count();
                        cut_sides += quads.iter().filter(|q: &&Quad| (5..=6).contains(&q.slant())).count();
                        slopes += quads.iter().filter(|q: &&Quad| q.is_slope()).count();
                    }
                }
            }
            (total_quads, cut_sides, slopes)
        };
        (stats(0), stats(1), used.len())
    }

    #[test]
    fn farmhouse_roof_counts_near_and_coarse() {
        let shared =
            SharedContent::load(&mork_test_support::content::compiled("look-day")).expect("look-day content loads");
        let (steps_near, steps_far, steps_kinds) = count_house(&shared, &cells::FARMHOUSE_STEPS);
        let (slants_near, slants_far, slants_kinds) = count_house(&shared, &cells::FARMHOUSE_SLANTS);
        eprintln!(
            "FARMHOUSE STEPS  near: quads={} tris={} nondeg={} | 1m: quads={} tris={} slopes={} | ids={steps_kinds}",
            steps_near.0,
            steps_near.0 * 2,
            steps_near.0 * 2 - steps_near.1,
            steps_far.0,
            steps_far.0 * 2,
            steps_far.2,
        );
        eprintln!(
            "FARMHOUSE SLANTS near: quads={} tris={} nondeg={} cuts={} slopes={} | 1m: quads={} tris={} nondeg={} cuts={} slopes={} | ids={slants_kinds}",
            slants_near.0,
            slants_near.0 * 2,
            slants_near.0 * 2 - slants_near.1,
            slants_near.1,
            slants_near.2,
            slants_far.0,
            slants_far.0 * 2,
            slants_far.0 * 2 - slants_far.1,
            slants_far.1,
            slants_far.2,
        );
        assert_eq!(steps_near.2, 0);
        assert_eq!(steps_far.2, 0);
        assert_eq!(slants_near.2, 192);
        assert!(slants_far.2 > 0, "1 m coarse mesh draws 1 m slopes for farmhouse-slants");
        assert_eq!(slants_kinds, steps_kinds + 2, "slants adds two slate_slant facing ids (nz, pz)");
    }
    #[test]
    fn house_counts_near_and_coarse_at_each_step() {
        let shared =
            SharedContent::load(&mork_test_support::content::compiled("look-day")).expect("look-day content loads");
        let steps = [
            ("HOUSE TODAY", &cells::HOUSE_TODAY),
            ("HOUSE SLATES", &cells::HOUSE_SLATES),
            ("HOUSE DRESSED", &cells::HOUSE_DRESSED),
            ("HOUSE STUDY", &cells::HOUSE_STUDY),
            ("FARMHOUSE SLATES", &cells::FARMHOUSE_SLATES),
        ]
        .map(|(name, walls)| {
            let (near, far, kinds) = count_house(&shared, walls);
            eprintln!(
                "{name:16} near: quads={} tris={} slopes={} | 1m: quads={} tris={} slopes={} | ids={kinds}",
                near.0,
                near.0 * 2 - near.1,
                near.2,
                far.0,
                far.0 * 2 - far.1,
                far.2,
            );
            [near.2, far.2]
        });
        assert_eq!(steps[0], [0, 0], "the roof of today is of whole blocks");
        assert!(steps[1..].iter().flatten().all(|slopes| *slopes > 0), "and slanted from then on, near and afar");
    }
}
