//! What lies on a chimney's blocks: a cap over its top with two pots, and a coping on each shoulder where it narrows.

use super::super::outworks::{CHIMNEY_DEPTH, ChimneyPlace};
use super::slab::{Side, Slab};
use super::{Cell, Frame, House, Laid, Paint, Pile, Reach, Tones, VOXEL};

/// The cap: how far past the blocks, and its two edges from their top.
const CAP_PAST: i32 = 15;
const CAP: [i32; 2] = [-9, 14];
/// A pot: half its width and half that of its six sides; how high the two are, and how far each stands from the
/// middle, along the wall and out from it.
const POT: [i32; 2] = [20, 10];
const POTS: [([i32; 2], i32); 2] = [([-27, -8], 52), ([30, 14], 26)];
/// A coping: how far past the blocks, and how far over them at the shaft and at its low end, and under them.
const COPING_PAST: i32 = 5;
const COPING: [i32; 3] = [26, 6, -4];
/// What tells the chimney's things from the others' numbers.
const WHOLE: u32 = 1 << 26;

struct Chimney {
    wall: Frame,
    /// The wall's block behind the chimney's first column from the left, at the floor.
    corner: Cell,
    wide: i32,
}

/// Lays the trim of `house`'s chimney into `out`, if it has one.
pub(super) fn lay(house: &House<'_>, out: &mut Pile) {
    let Some(ChimneyPlace { run, shoulder }) = house.library.chimney_place(&house.placed) else {
        return;
    };
    let wall = Frame::facing(run.side);
    let chimney = Chimney { wall, corner: house.left_end(wall, run.from, run.to), wide: run.to - run.from };
    let mut top = shoulder;
    while house.stands(chimney.cell(1, top, 1)) {
        top += 1;
    }
    out.push(chimney.crown(top));
    if shoulder > 0 {
        out.extend([0, 1].map(|end| chimney.coping(shoulder, end)));
    }
}

impl Chimney {
    const fn cell(&self, a: i32, y: i32, out: i32) -> Cell {
        Frame::beside(self.wall.out, Frame::beside(self.wall.right, self.corner, a, y), out, 0)
    }

    /// The point `u` along the wall and `v` out from it, `y` over the floor.
    const fn at(&self, [u, v, y]: [i32; 3]) -> [i32; 3] {
        self.wall.level(self.corner, u, VOXEL + v, y)
    }

    /// The cap on the blocks under the row `top`, and the pots on it.
    fn crown(&self, top: i32) -> Laid {
        let columns = 1..self.wide - 1;
        let needs = columns.flat_map(|a| (1..=CHIMNEY_DEPTH).map(move |out| (a, out)));
        let needs = needs.map(|(a, out)| self.cell(a, top - 1, out)).collect();
        let mut piece = Laid::new(self.cell(self.wide / 2, top, 1), needs, None, WHOLE, Tones::Board);
        let over = top * VOXEL;
        let slab = Slab {
            u: [VOXEL - CAP_PAST, (self.wide - 1) * VOXEL + CAP_PAST],
            v: [-CAP_PAST, CHIMNEY_DEPTH * VOXEL + CAP_PAST],
            y: CAP.map(|up| over + up),
        };
        let sides =
            [(Side::Front, 0), (Side::Back, 0), (Side::Left, 0), (Side::Right, 0), (Side::Top, 1), (Side::Under, -2)];
        for (side, tone) in sides {
            piece.face(&slab.face(side, |point| self.at(point)), Paint::Stone, tone);
        }
        piece.reach = Reach::Wide;
        for ([along, out], high) in POTS {
            let middle = [self.wide * VOXEL / 2 + along, CHIMNEY_DEPTH * VOXEL / 2 + out];
            let [wide, half] = POT;
            let ring = |y: i32| {
                [[-wide, 0], [-half, 17], [half, 17], [wide, 0], [half, -17], [-half, -17]]
                    .map(|[u, v]| self.at([middle[0] + u, middle[1] + v, over + y]))
            };
            let [foot, rim] = [CAP[1], CAP[1] + high].map(ring);
            for n in 0..6 {
                let next = (n + 1) % 6;
                piece.face(&[rim[n], foot[n], foot[next], rim[next]], Paint::Mended, 0);
            }
            piece.face(&rim, Paint::Mended, -3);
        }
        piece
    }

    /// The coping on the shoulder at the left `end` (0) or the right one (1).
    fn coping(&self, shoulder: i32, end: usize) -> Laid {
        let column = [0, self.wide - 1][end];
        let needs = (1..=CHIMNEY_DEPTH).map(|out| self.cell(column, shoulder - 1, out)).collect();
        let mut piece = Laid::new(self.cell(column, shoulder, 1), needs, None, WHOLE + 1, Tones::Board);
        let [shaft, low, under] = COPING.map(|up| shoulder * VOXEL + up);
        // From the shaft down to its low end, which goes past the blocks.
        let us = [[VOXEL, -COPING_PAST], [(self.wide - 1) * VOXEL, self.wide * VOXEL + COPING_PAST]][end];
        let front = CHIMNEY_DEPTH * VOXEL + COPING_PAST;
        let [near, far] = [0, front].map(|v| {
            [[us[0], v, shaft], [us[1], v, low], [us[1], v, under], [us[0], v, under]].map(|point| self.at(point))
        });
        let faces = [
            (vec![near[0], near[1], far[1], far[0]], 0),
            (vec![far[0], far[1], far[2], far[3]], 0),
            (vec![near[1], near[2], far[2], far[1]], -1),
        ];
        for (mut face, tone) in faces {
            if end == 1 {
                face.reverse();
            }
            piece.face(&face, Paint::Stone, tone);
        }
        piece
    }
}
