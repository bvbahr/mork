//! What stands round and in the windows of the outer walls: panes set back in their openings behind bars, a frame, a
//! sill, a lintel and shutters; and the boards round the doorways.
//!
//! The rules are the study's (D-PYB3BRO67XFTAJRG). A pane takes the place of its block's own faces, and the frame, the
//! sill and the lintel hang on the wall round the opening, so each needs wall there. Four houses in five have shutters
//! at a window, and in under half of those one of the two hangs askew by its foot, where the wall has room for it.

use super::slab::{Side, Slab};
use super::{Cell, Frame, House, Laid, Paint, Pile, REACH, Reach, Tones, VOXEL};
use crate::content::Dir;
use std::collections::BTreeSet;

/// Where the glass lies, out from the inner face of its block.
const GLASS: i32 = 39;
/// The bars' front, and half their width: of those that stand, and of those that lie, a little behind.
const BAR_OUT: i32 = 51;
const RAIL_OUT: i32 = 50;
const BAR: i32 = 4;
/// The frame's front, at the sides and at the head and the foot, and how far it covers the opening.
const STILE_OUT: i32 = 54;
const HEAD_OUT: i32 = 55;
const FRAME: i32 = 12;
/// The sill: out from its block's inner face, up from the opening's floor at its foot, its back and its front, and
/// past the opening's sides.
const SILL_OUT: i32 = 90;
const SILL_UP: [i32; 3] = [-12, 5, 2];
const SILL_PAST: i32 = 15;
/// The lintel: how far out its face is, up from the opening's head, and past its sides.
const LINTEL_OUT: i32 = 72;
const LINTEL_UP: [i32; 2] = [-4, 27];
const LINTEL_PAST: i32 = 26;
/// A shutter: its two faces, how far from the opening it begins on its block, and what it leaves free over the
/// opening's floor and under its head.
const SHUTTER_OUT: [i32; 2] = [VOXEL + 1, VOXEL + 9];
const SHUTTER_FROM: i32 = 5;
const SHUTTER_FREE: i32 = 6;
/// A ledge across a shutter: half its height, and how far short of the shutter's sides it ends.
const LEDGE: i32 = 8;
const LEDGE_SHORT: i32 = 5;
/// A doorway's boards: what one covers of the wall beside it and of the opening, how far they stand off the wall, those
/// at the sides and the one at the head, how high that is and how far it goes past the opening.
const JAMB: [i32; 2] = [18, 1];
const JAMB_OUT: i32 = VOXEL + 9;
const HEADER_OUT: i32 = VOXEL + 11;
const HEADER_UP: [i32; 2] = [-1, 18];
const HEADER_PAST: i32 = 24;
/// The widest window that has shutters.
const WIDEST_SHUTTERED: i32 = 3;
/// Of a hundred houses: those whose window has shutters, and those where the one of each side hangs askew.
const SHUTTERED: u8 = 80;
const ASKEW: u8 = 18;
/// The sine and the cosine of the turn of one that does, in thousandths, and how far it moves off and down.
const TURN: [i32; 2] = [174, 985];
const FALLEN: [i32; 2] = [4, 6];
/// What tells a window's number from those of the roof's things.
const WHOLE: u32 = 1 << 24;
/// What tells a run of theirs from the roof's, in a piece's place.
const RUN: u32 = 1 << 31;
/// The same of a row of panes from afar, over the bits that the window's number and the row take.
const PANE_RUN: u32 = 1 << 30 | 1 << 29;
/// And of their backs.
const BACK_RUN: u32 = 1 << 31 | 1 << 29;
const ROW_BITS: u32 = 8;

/// A full rectangle of panes in one outer wall: its lower left block, and how many it is wide and high.
#[derive(Clone, Copy)]
struct Opening {
    low: Cell,
    wide: i32,
    high: i32,
}

struct Window<'a> {
    house: &'a House<'a>,
    wall: Frame,
    opening: Opening,
    whole: u32,
    out: &'a mut Pile,
}

/// Lays the trim of every window in an outer wall of `house` into `out`, and with `doors` that of every doorway.
pub(super) fn lay(house: &House<'_>, doors: bool, out: &mut Pile) {
    let mut whole = WHOLE;
    for way in 0..4 {
        if out.is_full() {
            return;
        }
        let wall = Frame::facing(Dir::from_index(way));
        for opening in openings(house, wall, |cell| house.is_pane(cell)) {
            if out.is_full() {
                return;
            }
            Window { house, wall, opening, whole, out: &mut *out }.lay();
            whole += 1;
        }
        let doorways = if doors { openings(house, wall, |cell| house.is_open(cell)) } else { Vec::new() };
        for opening in doorways {
            if out.is_full() {
                return;
            }
            Window { house, wall, opening, whole, out: &mut *out }.doorway();
            whole += 1;
        }
    }
}

/// The openings of the wall that `wall` is the frame of, from the lowest up: full rectangles of what `is_in` one. What
/// lies at a corner of the house is of two walls, and in none.
fn openings(house: &House<'_>, wall: Frame, is_in: impl Fn(Cell) -> bool) -> Vec<Opening> {
    let placed = &house.placed;
    let is_outer = |cell, way| house.is_outside(Frame::beside(way, cell, 1, 0));
    let sides = [wall.right, wall.right.opposite()];
    let mut panes: BTreeSet<(i32, i32, i32, Cell)> = BTreeSet::new();
    for y in 0..i32::from(placed.roof_max_y) {
        for z in 0..i32::from(placed.stretched_d) {
            for x in 0..i32::from(placed.stretched_w) {
                let cell = [x, y, z];
                if is_outer(cell, wall.out) && !sides.iter().any(|&way| is_outer(cell, way)) && is_in(cell) {
                    panes.insert((Frame::along(wall.out, cell), y, Frame::along(wall.right, cell), cell));
                }
            }
        }
    }
    let mut out = Vec::new();
    while let Some(&(plane, y, along, low)) = panes.first() {
        let at = |a: i32, up: i32| (plane, y + up, along + a, Frame::beside(wall.right, low, a, up));
        let (mut wide, mut high) = (1, 1);
        while panes.contains(&at(wide, 0)) {
            wide += 1;
        }
        while (0..wide).all(|a| panes.contains(&at(a, high))) {
            high += 1;
        }
        for (a, up) in (0..high).flat_map(|up| (0..wide).map(move |a| (a, up))) {
            panes.remove(&at(a, up));
        }
        out.push(Opening { low, wide, high });
    }
    out
}

impl Window<'_> {
    /// The block `a` to the right of the opening's first, `y` over its lowest and `out` before the wall.
    const fn cell(&self, a: i32, y: i32, out: i32) -> Cell {
        Frame::beside(self.wall.out, Frame::beside(self.wall.right, self.opening.low, a, y), out, 0)
    }

    fn is_wall(&self, a: i32, y: i32) -> bool {
        self.house.is_wall(self.cell(a, y, 0))
    }

    /// Whether the wall there has nothing before it.
    fn is_flush(&self, a: i32, y: i32) -> bool {
        self.is_wall(a, y) && !self.house.stands(self.cell(a, y, 1))
    }

    /// A piece that comes and goes with the rest of its window or doorway.
    fn piece(&self, home: Cell, needs: Vec<Cell>, reach: Reach) -> Laid {
        let centre = self.cell(self.opening.wide / 2, self.opening.high / 2, 0);
        Laid { centre, reach, ..Laid::new(home, needs, None, self.whole, Tones::Board) }
    }

    /// Lays `slab`'s faces on `sides`, its places counted from the block at `cell`, each with its step of tone.
    fn faces(&self, piece: &mut Laid, cell: Cell, slab: Slab, paint: Paint, sides: &[(Side, i8)]) {
        for &(side, tone) in sides {
            piece.face(&slab.face(side, |[u, v, y]| self.wall.level(cell, u, v, y)), paint, tone);
        }
    }

    fn lay(mut self) {
        self.panes();
        self.bars();
        self.frame();
        self.sill();
        self.lintel();
        self.shutters();
    }

    fn panes(&mut self) {
        for (a, y) in self.opening.each() {
            if self.out.is_full() {
                return;
            }
            let cell = self.cell(a, y, 0);
            let mut piece = Laid { is_pane: true, is_cracked: true, ..self.piece(cell, vec![cell], Reach::All) };
            let at = |[u, y]: [i32; 2]| self.wall.level(cell, u, GLASS, y);
            let [low_left, low_right, high_right, high_left] = [[0, 0], [VOXEL, 0], [VOXEL, VOXEL], [0, VOXEL]].map(at);
            // The sky leans across it, and past the bars' reach it has their share of light.
            for (reach, paint) in [(Reach::Fine, Paint::Pane), (Reach::PastFine, Paint::PaneAfar)] {
                piece.reach = reach;
                piece.face(&[high_left, low_left, high_right], paint, 2);
                piece.face(&[low_left, low_right, high_right], paint, -1);
            }
            piece.reach = Reach::All;
            piece.face(&[high_right, low_right, low_left, high_left], Paint::Pane, 0);
            let row = (self.whole - WHOLE) << ROW_BITS | u32::try_from(y).expect("over the window's foot");
            let [front, back] = [PANE_RUN, BACK_RUN].map(|run| Some((run | row, a)));
            piece.plate(front, [high_left, low_left, low_right, high_right], Paint::PaneAfar, [2, -1]);
            // The glass's own faces go both ways, so the pane is seen from inside too, through a hole or a doorway.
            piece.plate(back, [low_left, high_left, high_right, low_right], Paint::Pane, [0; 2]);
            self.out.push(piece);
        }
    }

    /// The bars between the panes, a length for each pane beside one.
    fn bars(&mut self) {
        for (a, y) in self.opening.each() {
            if self.out.is_full() {
                return;
            }
            let cell = self.cell(a, y, 0);
            if a > 0 {
                let mut piece = self.piece(cell, vec![self.cell(a - 1, y, 0), cell], Reach::Fine);
                let slab = Slab { u: [-BAR, BAR], v: [GLASS, BAR_OUT], y: [0, VOXEL] };
                let sides = [(Side::Front, 0), (Side::Left, -1), (Side::Right, -1)];
                self.faces(&mut piece, cell, slab, Paint::Frame, &sides);
                self.out.push(piece);
            }
            if y > 0 {
                let mut piece = self.piece(cell, vec![self.cell(a, y - 1, 0), cell], Reach::Fine);
                let slab = Slab { u: [0, VOXEL], v: [GLASS, RAIL_OUT], y: [-BAR, BAR] };
                let sides = [(Side::Front, 0), (Side::Top, 0), (Side::Under, -2)];
                self.faces(&mut piece, cell, slab, Paint::Frame, &sides);
                self.out.push(piece);
            }
        }
    }

    /// The frame, on each side of the opening that is wall from end to end.
    fn frame(&mut self) {
        let Opening { wide, high, .. } = self.opening;
        for (a, beside, u, side) in
            [(0, -1, [0, FRAME], Side::Right), (wide - 1, wide, [VOXEL - FRAME, VOXEL], Side::Left)]
        {
            if !(0..high).all(|y| self.is_wall(beside, y)) {
                continue;
            }
            for y in 0..high {
                let cell = self.cell(a, y, 0);
                let mut piece = self.piece(cell, vec![cell, self.cell(beside, y, 0)], Reach::Small);
                let slab = Slab { u, v: [GLASS, STILE_OUT], y: [0, VOXEL] };
                self.faces(&mut piece, cell, slab, Paint::Frame, &[(Side::Front, 0), (side, -1)]);
                self.out.push(piece);
            }
        }
        for (y, beside, span, side) in
            [(0, -1, [0, FRAME], (Side::Top, 0)), (high - 1, high, [VOXEL - FRAME, VOXEL], (Side::Under, -2))]
        {
            if !(0..wide).all(|a| self.is_wall(a, beside)) {
                continue;
            }
            for a in 0..wide {
                let cell = self.cell(a, y, 0);
                let mut piece = self.piece(cell, vec![cell, self.cell(a, beside, 0)], Reach::Small);
                let slab = Slab { u: [0, VOXEL], v: [GLASS, HEAD_OUT], y: span };
                self.faces(&mut piece, cell, slab, Paint::Frame, &[(Side::Front, 0), side]);
                self.out.push(piece);
            }
        }
    }

    /// The lengths of a sill or a lintel in the row `y`, which goes `past` the opening on the sides where the wall
    /// goes on: each one's block and its two ends on it. None where the wall is not free from end to end.
    fn lengths(&self, y: i32, past: i32) -> Vec<(i32, [i32; 2])> {
        let wide = self.opening.wide;
        if !(0..wide).all(|a| self.is_flush(a, y)) {
            return Vec::new();
        }
        let ends = [(-1, [VOXEL - past, VOXEL]), (wide, [0, past])];
        let mut out: Vec<_> = (0..wide).map(|a| (a, [0, VOXEL])).collect();
        out.extend(ends.into_iter().filter(|&(a, _)| self.is_flush(a, y)));
        out.sort_unstable();
        out
    }

    /// Lays the lengths of a run along the row `y`, whose section has its corners at `section`, as how far out and up
    /// from the block's least corner each lies: the back's upper and lower, then the front's lower and upper.
    fn run(&mut self, y: i32, past: i32, (paint, reach): (Paint, Reach), section: [[i32; 2]; 4]) {
        let line = RUN | u32::try_from(self.out.len()).expect("a building's trim");
        for (a, u) in self.lengths(y, past) {
            let cell = self.cell(a, y, 0);
            let mut piece = self.piece(self.cell(a, y, 1), vec![cell], reach);
            piece.place = Some((line, a));
            let [l, r] = u.map(|u| section.map(|[v, y]| self.wall.level(cell, u, v, y)));
            piece.face(&[l[3], l[2], r[2], r[3]], paint, 0);
            piece.face(&[l[0], l[3], r[3], r[0]], paint, 0);
            piece.face(&[l[1], r[1], r[2], l[2]], paint, -2);
            piece.end(&l, paint, -1, Some((line, a - 1)));
            piece.end(&[r[3], r[2], r[1], r[0]], paint, -1, Some((line, a + 1)));
            self.out.push(piece);
        }
    }

    /// The boards round a doorway, on the wall beside it: one block's length each at the sides, and one over it.
    fn doorway(mut self) {
        let Opening { wide, high, .. } = self.opening;
        let [on_wall, over] = JAMB;
        for (a, u) in [(-1, [VOXEL - on_wall, VOXEL + over]), (wide, [-over, on_wall])] {
            for y in (0..high).filter(|&y| self.is_flush(a, y)).collect::<Vec<_>>() {
                let cell = self.cell(a, y, 0);
                let mut piece = self.piece(self.cell(a, y, 1), vec![cell], Reach::Small);
                let slab = Slab { u, v: [VOXEL, JAMB_OUT], y: [0, VOXEL] };
                self.faces(
                    &mut piece,
                    cell,
                    slab,
                    Paint::Frame,
                    &[(Side::Front, 0), (Side::Left, -1), (Side::Right, -1)],
                );
                self.out.push(piece);
            }
        }
        let [under, top] = HEADER_UP;
        let section = [[VOXEL, top], [VOXEL, under], [HEADER_OUT, under], [HEADER_OUT, top]];
        self.run(high, HEADER_PAST, (Paint::Frame, Reach::Small), section);
    }

    fn sill(&mut self) {
        let [under, back, front] = SILL_UP.map(|up| up + VOXEL);
        let section = [[HEAD_OUT, back], [HEAD_OUT, under], [SILL_OUT, under], [SILL_OUT, front]];
        self.run(-1, SILL_PAST, (Paint::Stone, Reach::Small), section);
    }

    fn lintel(&mut self) {
        let [under, over] = LINTEL_UP;
        let section = [[HEAD_OUT, over], [HEAD_OUT, under], [LINTEL_OUT, under], [LINTEL_OUT, over]];
        self.run(self.opening.high, LINTEL_PAST, (Paint::Stone, Reach::Wide), section);
    }

    fn shutters(&mut self) {
        let Opening { wide, high, .. } = self.opening;
        if wide > WIDEST_SHUTTERED {
            return;
        }
        // The houses where the left one hangs askew are the first of those with shutters, and the right one's the last.
        let sides = [
            (-1, -1, [0, ASKEW], [ASKEW, SHUTTERED]),
            (wide, 1, [SHUTTERED - ASKEW, SHUTTERED], [0, SHUTTERED - ASKEW]),
        ];
        for (a, off, askew, straight) in sides {
            let is_free = |a| (0..high).all(|y| self.is_flush(a, y));
            if !is_free(a) {
                continue;
            }
            if is_free(a + off) {
                self.shutter(a, off, straight, false);
                self.shutter(a, off, askew, true);
            } else {
                self.shutter(a, off, [0, SHUTTERED], false);
            }
        }
    }

    /// The shutter on the blocks `a` to the right, of which the opening is not on the side `off`.
    fn shutter(&mut self, a: i32, off: i32, odds: [u8; 2], is_askew: bool) {
        let high = self.opening.high;
        let foot = self.cell(a, 0, 0);
        let needs = (0..high).map(|y| self.cell(a, y, 0)).collect();
        let mut piece = Laid { odds, ..self.piece(self.cell(a, high / 2, 1), needs, Reach::All) };
        let mut ledges = Laid { odds, ..self.piece(piece.home, piece.needs.clone(), Reach::Fine) };
        let u = if off < 0 { [0, VOXEL - SHUTTER_FROM] } else { [SHUTTER_FROM, VOXEL] };
        let middle = [i32::midpoint(u[0], u[1]), high * VOXEL / 2];
        let at = |[u, v, y]: [i32; 3]| {
            if !is_askew {
                return self.wall.level(foot, u, v, y);
            }
            // Its head leans away from the opening.
            let ([sine, cosine], [du, dy]) = (TURN, [u - middle[0], y - middle[1]]);
            let u = middle[0] + (du * cosine + off * dy * sine) / 1000 + off * FALLEN[0];
            let y = middle[1] + (dy * cosine - off * du * sine) / 1000 - FALLEN[1];
            self.wall.level(foot, u, v, y)
        };
        let slab = Slab { u, v: SHUTTER_OUT, y: [SHUTTER_FREE, high * VOXEL - SHUTTER_FREE] };
        piece.plate(None, slab.face(Side::Front, at), Paint::Shutter, [0; 2]);
        for (side, tone) in [(Side::Front, 0), (Side::Left, -1), (Side::Right, -1), (Side::Top, 0), (Side::Under, -2)] {
            piece.face(&slab.face(side, at), Paint::Shutter, tone);
        }
        for y in [high * VOXEL / 6, high * VOXEL * 5 / 6] {
            let slab = Slab {
                u: [u[0] + LEDGE_SHORT, u[1] - LEDGE_SHORT],
                v: [SHUTTER_OUT[1], SHUTTER_OUT[1] + 1],
                y: [y - LEDGE, y + LEDGE],
            };
            ledges.face(&slab.face(Side::Front, at), Paint::Shutter, 2);
        }
        self.out.extend([piece, ledges]);
    }
}

impl Opening {
    /// Its blocks, as how far to the right and up each lies.
    fn each(self) -> impl Iterator<Item = (i32, i32)> {
        (0..self.high).flat_map(move |y| (0..self.wide).map(move |a| (a, y)))
    }
}

const _: () = assert!(SILL_OUT + SILL_PAST < REACH);
