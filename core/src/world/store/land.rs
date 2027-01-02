//! The land where no house has a say, from nothing but its height: who sets a body down asks how high it goes, and
//! not what each voxel of it is made of, which costs as much again.

use crate::movement::facets::CELL_VOXELS;
use crate::world::coords::{MAX_Y, MIN_Y};
use crate::world::ground::SquareView;
use crate::world::map::{Foot, Map, Q};

const CELL: i32 = CELL_VOXELS as i32;

/// The corners of the cells that a body no wider than a cell stands over, each once.
const CORNERS: usize = 9;

/// The feet of a range's cells, so that a corner that cells share is worked out once.
#[derive(Default)]
pub(super) struct Corners {
    known: [Option<([i32; 2], Foot)>; CORNERS],
    next: usize,
}

impl Corners {
    /// The foot at `node`, a corner of a cell of `sq`. Past `CORNERS` of them the oldest makes room.
    fn foot(&mut self, map: &Map, sq: SquareView<'_>, seed: u64, node: [i32; 2]) -> Foot {
        if let Some((_, foot)) = self.known.iter().flatten().find(|(at, _)| *at == node) {
            return *foot;
        }
        let foot = sq.past.foot(sq.list, map, seed, node[0].into(), node[1].into());
        self.known[self.next] = Some((node, foot));
        self.next = (self.next + 1) % CORNERS;
        foot
    }
}

/// The highest voxel of natural ground in the columns `low..=high`, which are of one cell of `sq`. `None` where the
/// land's height does not tell it: round a house, where a tunnel comes out, on a wall too sheer for the depths a cell
/// holds, and past the world's top or bottom.
pub(super) fn open_land_top(
    map: &Map,
    sq: SquareView<'_>,
    seed: u64,
    [low, high]: [[i32; 2]; 2],
    corners: &mut Corners,
) -> Option<i32> {
    let columns = || (low[1]..=high[1]).flat_map(move |z| (low[0]..=high[0]).map(move |x| [x, z]));
    if sq.buildings.iter().any(|house| columns().any(|[x, z]| house.contains_column(x, z))) {
        return None;
    }
    let cell = low.map(|at| at.div_euclid(CELL) * CELL);
    let feet = [[0, 0], [CELL, 0], [0, CELL], [CELL, CELL]]
        .map(|[x, z]| corners.foot(map, sq, seed, [cell[0] + x, cell[1] + z]));
    let ground = feet.map(|foot| foot.ground);
    let rise = ground.into_iter().fold(i64::MIN, i64::max) - ground.into_iter().fold(i64::MAX, i64::min);
    if rise > i64::from(i16::MAX) - i64::from(CELL) * Q {
        return None;
    }
    let mut highest = i32::MIN;
    for column in columns() {
        // A voxel is filled where the land goes over its middle.
        let eighths = land_at_middle(ground, [0, 1].map(|axis| i64::from(column[axis] - cell[axis])));
        let top = i32::try_from((eighths - 4 * Q - 1).div_euclid(8 * Q)).ok()?;
        let row = top.div_euclid(CELL) * CELL;
        let cut = |y: i32| {
            let y = i64::from(y);
            feet.iter().any(|foot| foot.has_bores() && foot.depth(y) < foot.ground - y * Q)
        };
        if !(MIN_Y..MAX_Y).contains(&top) || cut(row) || cut(row + CELL) {
            return None;
        }
        highest = highest.max(top);
    }
    Some(highest)
}

/// The land's height at the middle of a cell's column, in `Q/8`ths of a voxel, of its heights at the cell's corners.
/// The cell bends along the diagonal from its first corner to its last.
fn land_at_middle([g00, g10, g01, g11]: [i64; 4], column: [i64; 2]) -> i64 {
    let [x, z] = column.map(|at| 2 * at + 1);
    if x >= z { 8 * g00 + (g10 - g00) * x + (g11 - g10) * z } else { 8 * g00 + (g01 - g00) * z + (g11 - g01) * x }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{ServerLocal, SharedContent};
    use crate::world::ground::TestSquares;
    use crate::world::light::NO_TOP;
    use crate::world::map::{SQUARE, square_of_voxel};
    use crate::world::store::ChunkStore;

    /// Over a village's square and one with a tunnel: a height told is the topmost voxel of ground that sampling finds,
    /// with the corners known from the cells before or not, and the land is told of most cells and not of all. Where
    /// not every block of the ground is asked for, the blocks are looked at.
    #[test]
    fn the_height_told_of_open_land_is_its_topmost_voxel() {
        let folder = mork_test_support::content::compiled("new-ground");
        let shared = SharedContent::load(&folder).expect("shared content loads");
        let local = ServerLocal::load(&folder, &shared).expect("server content loads");
        let (map, table) = (shared.map().expect("new-ground keeps the map"), shared.table());
        let seed = local.server.world.terrain_seed;
        let squares = TestSquares::new(map.clone(), seed);
        let wanted = [[-692, 316], [-477, 4204]].map(|[x, z]| square_of_voxel(x, z));
        let mut store = ChunkStore::new(seed, shared.worldgen(), &table, 1);
        squares.attach(&mut store, &wanted);
        let solid = |block| table.solid(block);
        let rock = |block| block == shared.worldgen().rock;
        let (mut told, mut bored, mut untold, mut other) = (0, 0, 0, 0);
        for square in wanted {
            let at = square.map(|n| i32::try_from(n * SQUARE).expect("a square near the middle"));
            let cells = i32::try_from(SQUARE).expect("a few thousand") / CELL;
            let mut corners = Corners::default();
            let spread = (0..cells * cells).step_by(61).map(|n| [at[0] + n % cells * CELL, at[1] + n / cells * CELL]);
            let spots = store.with_square(square, |_, built, _| built.list.road_spots().collect::<Vec<_>>());
            let spots = spots.expect("the square is there");
            let mouths = spots.windows(2).filter(|pair| pair[0].2 != pair[1].2);
            let mouths = mouths.map(|pair| pair[1].0.map(|n| i32::try_from(n).expect("near the middle")));
            // A tunnel's hill ends in a wall about its mouth, a few cells to each side.
            let round = |[x, z]: [i32; 2]| {
                let to = |mid: i32, n: i32| (mid.div_euclid(CELL) + n - 6) * CELL;
                (0..13 * 13).map(move |n| [to(x, n % 13), to(z, n / 13)])
            };
            let round_mouths = mouths.flat_map(round).filter(|&[x, z]| square_of_voxel(x, z) == square);
            for (n, low) in spread.chain(round_mouths).enumerate() {
                let part = [low, low.map(|from| from + CELL - 1)];
                let columns = (0..CELL * CELL).map(|i| [low[0] + i % CELL, low[1] + i / CELL]);
                let highest = |is: &dyn Fn(u16) -> bool| {
                    let tops = columns.clone().map(|[x, z]| store.land_top(x, z, is));
                    tops.reduce(|a, b| if a == NO_TOP || b == NO_TOP { NO_TOP } else { a.max(b) })
                };
                let of = |corners: &mut Corners| {
                    store
                        .with_square(square, |map, built, seed| open_land_top(map, built, seed, part, corners))
                        .expect("the square is there")
                };
                match of(&mut corners) {
                    Some(top) => {
                        assert_eq!(Some(top), highest(&solid), "the cell at {low:?}");
                        assert_eq!(of(&mut Corners::default()), Some(top), "the cell at {low:?} by itself");
                        let foot = store.with_square(square, |map, built, seed| {
                            built.list.foot(map, seed, low[0].into(), low[1].into())
                        });
                        bored += u32::from(foot.expect("the square is there").has_bores());
                        told += 1;
                    }
                    None => untold += 1,
                }
                if n % 29 == 0 {
                    let want = highest(&rock).filter(|&top| top != NO_TOP);
                    assert_eq!(store.land_top_over(part[0], part[1], rock), want, "the rock at {low:?}");
                    other += u32::from(want != highest(&solid));
                }
            }
        }
        assert!(told > 20 * untold && bored > 0 && untold > 0, "told {told}, over a bore {bored}, untold {untold}");
        assert!(other > 0, "no column's rock lies under other ground");
    }
}
