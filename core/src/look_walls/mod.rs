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

/// The building's block at `v`, or `None` where it leaves the terrain alone or the content has no such block.
pub(crate) fn block(worldgen: &MorkWorldgen, v: VoxelPos) -> Option<MorkBlockId> {
    let walls = walls()?;
    let [x, y, z] = [v.x - walls.low[0], v.y - walls.low[1], v.z - walls.low[2]];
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
    over.then_some(walls.low[1] + height - 1)
}
