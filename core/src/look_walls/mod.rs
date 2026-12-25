//! The look study's farmhouse and garage as real blocks on the yard (task/look-study, never merged): the cells the
//! study's own buildings hold, so that the pictures of blocks stand where the pictures of models did.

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
/// slanted farmhouse roofs (eave, ridge, and gable edge), removing cubes and slants over them.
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

/// The farmhouse origin in world voxels (`[51, -8.5, 159] m`).
const FARMHOUSE_BASE: [i32; 3] = [102, -17, 318];

/// The building's block at `v`, or `None` where it leaves the terrain alone or the content has no such block.
pub(crate) fn block(worldgen: &MorkWorldgen, v: VoxelPos) -> Option<MorkBlockId> {
    let walls = walls()?;
    let is_roof_trial = std::ptr::eq(walls, &cells::FARMHOUSE_STEPS) || std::ptr::eq(walls, &cells::FARMHOUSE_SLANTS);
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
    let extra = i32::from(
        roof_offset()
            && (std::ptr::eq(walls, &cells::FARMHOUSE_STEPS) || std::ptr::eq(walls, &cells::FARMHOUSE_SLANTS))
            && x < FARMHOUSE_BASE[0] + 8,
    );
    over.then_some(walls.low[1] + height - 1 + extra)
}
