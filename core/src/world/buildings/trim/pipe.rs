//! The pipe that takes the water of a gutter down the wall: an elbow back under the eave, and a length on each block.

use super::{Cell, Frame, House, Laid, Paint, Pile, Point, Reach, Tones, VOXEL};

/// Half a pipe's width, how far its middle stands off the wall, and how far from its block's middle, to the side where
/// the wall ends.
const HALF: i32 = 6;
const OFF: i32 = 12;
const ASIDE: i32 = 15;
/// How far an elbow goes straight down from the gutter, and how much it falls of each four it goes back.
const DROP: i32 = 16;
const SLOPE: [i32; 2] = [3, 4];
/// Where it ends, over the house's floor.
const FOOT: i32 = 16;

/// The gutter it hangs from: its course's first block and how many it has, the end where it is held fast, 1 for the
/// right and -1 for the left, and its middle's place out from the wall and its underside from the course's floor.
pub(super) struct Gutter {
    pub slope: Frame,
    pub first: Cell,
    pub long: i32,
    pub end: i32,
    pub out: i32,
    pub under: i32,
}

impl Gutter {
    /// The wall's block `by` rows from the course, behind its block `n`.
    const fn wall(&self, n: i32, by: i32) -> Cell {
        Frame::beside(self.slope.out, Frame::beside(self.slope.right, self.first, n, by), -1, 0)
    }

    /// Whether the wall behind the block `n` and one to each side of it is whole down to the floor, with nothing
    /// before it: a window's shutters and a porch keep their room.
    fn is_free(&self, house: &House<'_>, n: i32) -> bool {
        let is_whole = |n: i32, y: i32| {
            let cell = self.wall(n, y - self.first[1]);
            let before = Frame::beside(self.slope.out, cell, 1, 0);
            house.is_outside(cell) || (house.is_wall(cell) && !house.stands(before))
        };
        let has_deck = |n| house.stands(Frame::beside(self.slope.out, self.wall(n, -1 - self.first[1]), 1, 0));
        !house.is_outside(self.wall(n, 0))
            && (n - 1..=n + 1).all(|n| !has_deck(n) && (0..self.first[1]).all(|y| is_whole(n, y)))
    }

    /// Lays its pipe into `out` as the thing `whole`, on the first free wall from its fast end, of the two last.
    pub fn pipe(&self, house: &House<'_>, whole: u32, out: &mut Pile) {
        let from_end = (0..self.long).map(|n| if self.end > 0 { self.long - 1 - n } else { n });
        let mut walls = from_end.filter(|&n| !house.is_outside(self.wall(n, 0))).take(2);
        let Some(n) = walls.find(|&n| self.is_free(house, n)) else {
            return;
        };
        let eave = Frame::beside(self.slope.right, self.first, n, 0);
        let u = VOXEL / 2 + self.end * ASIDE;
        let ring = |[off, y]: [i32; 2]| {
            [[-HALF, HALF], [HALF, HALF], [HALF, -HALF], [-HALF, -HALF]]
                .map(|[along, by]| self.slope.level(eave, u + along, off + by, y))
        };
        let bend = self.under - DROP;
        let foot = bend - (self.out - OFF) * SLOPE[0] / SLOPE[1];
        let path = [[self.out, self.under + 2], [self.out, bend], [OFF, foot]].map(ring);
        // The row the bend at the wall lies in, from the course's.
        let row = foot.div_euclid(VOXEL);
        let lay = |home: Cell, needs: Vec<Cell>| Laid {
            reach: Reach::Small,
            ..Laid::new(home, needs, None, whole, Tones::Board)
        };
        let mut elbow = lay(Frame::beside(self.slope.right, self.first, n, -1), vec![eave, self.wall(n, row)]);
        for pair in path.windows(2) {
            for side in 0..4 {
                elbow.face(&length(pair[0], pair[1], side), Paint::Gutter, 0);
            }
        }
        out.push(elbow);
        for by in -self.first[1]..=row {
            let rows = [(by * VOXEL).max(FOOT - self.first[1] * VOXEL), ((by + 1) * VOXEL).min(foot)];
            let cell = self.wall(n, by);
            let mut piece = lay(Frame::beside(self.slope.out, cell, 1, 0), vec![cell]);
            let [low, high] = rows.map(|y| ring([OFF, y]));
            // Its back is to the wall.
            for side in [0, 1, 3] {
                piece.face(&length(high, low, side), Paint::Gutter, 0);
            }
            out.push(piece);
        }
    }
}

/// The side `n` of a length of pipe between two rings of corners, the upper first.
fn length(high: [Point; 4], low: [Point; 4], n: usize) -> [Point; 4] {
    let next = (n + 1) % 4;
    [high[n], low[n], low[next], high[next]]
}
