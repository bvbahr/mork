//! The slates of a roof of slants with their ridge caps, gutters, barge boards and soffits.
//!
//! The rules are the study's (D-PYB3BRO67XFTAJRG): courses of slates two or three blocks wide with no joint over a
//! joint, each with its head under the course above and its foot on the one below, where its edge shows as a dark lip;
//! a gutter along the foot in lengths, of which one end has come loose; boards down the gables' edges, and others under
//! what hangs out past the walls.

use super::pipe::Gutter;
use super::{Cell, Chances, Frame, House, Laid, Paint, Pile, Place, Point, Reach, Tones, VOXEL};
use crate::content::Dir;
use crate::world::voxel::RampMode;
use std::collections::BTreeMap;

/// How far down the slope a course covers the head of the one below.
const LAP: i32 = 9;
/// How far a slate goes on up under the course above, and how high it lies there: from where a slate's lip is no longer
/// drawn, what one sees under its foot is the slate below and not the blocks.
const UNDER_NEXT: i32 = 24;
const UNDER_LIFT: i32 = 1;
/// How far a roof goes past its last blocks, at its foot and at its gables.
const EAVE: i32 = 13;
const VERGE: i32 = 9;
/// How much shorter than its neighbours a slate may lie, and how far each one's foot wanders.
const STEP: i32 = 7;
const STEP_SLIP: i32 = 3;
/// A slate's thickness along the slope and up, each of the two.
const THICK: i32 = 4;
/// The steps of tone from a slate's face to its lip and to its cut end.
const LIP: i8 = -5;
const CUT: i8 = -1;
/// A barge board's edges, out from the roof's last blocks and up from their slope.
const BOARD_OUT: [i32; 2] = [VERGE - 6, VERGE + 5];
const BOARD_UP: [i32; 2] = [-33, 14];
/// How far a gutter's middle lies past the slates' foot, half its width and half its height.
const GUTTER_OUT: i32 = 8;
const GUTTER_WIDE: i32 = 10;
const GUTTER_HIGH: i32 = 7;
/// How far the gutter and the ridge's caps go past the last blocks: a little past the boards.
const PAST_BOARDS: i32 = BOARD_OUT[1] + 2;
/// How far the loose end of a gutter hangs.
const LOOSE: i32 = 22;
/// How far under the blocks the boards lie: clear of the blocks' edges, which else show through them.
const BENEATH: i32 = 3;
/// How far a ridge cap reaches down each slope, and how high its fold and its edges lie over the slants' own.
const CAP_WING: i32 = 32;
const CAP_OVER: i32 = 12;

/// What the runs are of, the first part of a piece's place.
#[derive(Clone, Copy)]
enum Run {
    Slate,
    Barge,
    Gutter,
    Cap,
    /// From afar: the boards under the eaves, what closes a gable under its board, and the roof's edge over a gutter.
    Soffit,
    Verge,
    Edge,
}

/// The point `u` to the right and `v` down the slope of `slope` from the block's upper left corner that lies `h` over
/// the slant's slope, or where that would go on.
const fn on(slope: Frame, cell: Cell, u: i32, v: i32, h: i32) -> Point {
    slope.level(cell, u, v, VOXEL - v + h)
}

/// A stretch of blocks side by side in one course: the first, and how many.
#[derive(Clone, Copy)]
struct Course {
    first: Cell,
    long: i32,
}

struct Roof<'a> {
    house: &'a House<'a>,
    slope: Frame,
    out: &'a mut Pile,
    /// What tells the pieces of this slope from another's.
    id: i32,
}

/// Lays the trim of every slope of `house` into `out`.
pub(super) fn lay(house: &House<'_>, out: &mut Pile) {
    let mut slopes: BTreeMap<(usize, i32), BTreeMap<i32, Vec<Cell>>> = BTreeMap::new();
    let placed = &house.placed;
    let past = i32::from(placed.overhang);
    for y in i32::from(placed.top_y)..i32::from(placed.roof_max_y) {
        for z in -past..i32::from(placed.stretched_d) + past {
            for x in -past..i32::from(placed.stretched_w) + past {
                let cell = [x, y, z];
                let Some(uphill) = uphill(house, cell) else { continue };
                let level = y + Frame::along(uphill.opposite(), cell);
                slopes.entry((uphill.to_index(), level)).or_default().entry(y).or_default().push(cell);
            }
        }
    }
    for (id, ((way, _), rows)) in (0..).zip(slopes) {
        Roof { house, slope: Frame::facing(Dir::from_index(way).opposite()), out, id }.lay(rows);
    }
}

fn uphill(house: &House<'_>, cell: Cell) -> Option<Dir> {
    match house.voxel(cell)?.mode() {
        RampMode::Faced(facing) => Some(Dir::from_index(usize::from(facing.turns()))),
        _ => None,
    }
}

/// Cuts `long` blocks in lengths of two or three, none of one alone but where it is all there is, with as few joints
/// as may be over those of `under`; the joints' places, the two ends among them.
fn lengths(long: i32, under: &[i32], chances: &mut Chances) -> Vec<i32> {
    let mut best = (usize::MAX, Vec::new());
    for _ in 0..12 {
        let mut cuts = vec![0];
        let mut at = 0;
        while at < long {
            let left = long - at;
            let next = chances.between(2, 3);
            at += match left {
                ..=3 => left,
                4 => 2,
                _ => next,
            };
            cuts.push(at);
        }
        let over = cuts[1..cuts.len() - 1].iter().filter(|cut| under.contains(cut)).count();
        if over < best.0 {
            best = (over, cuts);
        }
        if over == 0 {
            break;
        }
    }
    best.1
}

/// The value at `at` on the way from `from` at 0 to `to` at `long`.
const fn between(from: i32, to: i32, at: i32, long: i32) -> i32 {
    from + (to - from) * at / long
}

/// One slate across its blocks: its ends' places from the first block's left, and at each end its foot's place down
/// the slope and how far it is lifted there.
struct Slate {
    ends: [i32; 2],
    foot: [i32; 2],
    lift: [i32; 2],
}

impl Slate {
    fn at(&self, u: i32) -> (i32, i32) {
        let (at, long) = (u - self.ends[0], self.ends[1] - self.ends[0]);
        (between(self.foot[0], self.foot[1], at, long), between(self.lift[0], self.lift[1], at, long))
    }
}

impl Roof<'_> {
    fn place(&self, run: Run, line: i32, n: i32) -> Place {
        let line = u32::try_from(line).expect("a course of a building");
        ((self.id.cast_unsigned() << 24) | ((run as u32) << 20) | line, n)
    }

    fn lay(mut self, rows: BTreeMap<i32, Vec<Cell>>) {
        // The joints of the course below, by their place along the whole slope.
        let mut under = Vec::new();
        let right = self.slope.right;
        for (_, mut row) in rows {
            row.sort_by_key(|&cell| Frame::along(right, cell));
            let mut joints = Vec::new();
            for blocks in row.chunk_by(|&a, &b| b == Frame::beside(right, a, 1, 0)) {
                if self.out.is_full() {
                    return;
                }
                let course = Course { first: blocks[0], long: i32::try_from(blocks.len()).expect("a course") };
                let from = Frame::along(right, course.first);
                let below: Vec<i32> = under.iter().map(|joint| joint - from).collect();
                let cuts = self.course(course, &below);
                joints.extend(cuts[1..cuts.len() - 1].iter().map(|cut| cut + from));
                self.gable(course);
                self.soffits(course);
                self.caps(course);
            }
            under = joints;
        }
    }

    /// Whether the slope goes on below `cell`.
    fn goes_on(&self, cell: Cell) -> bool {
        uphill(self.house, Frame::beside(self.slope.out, cell, 1, -1)) == Some(self.slope.out.opposite())
    }

    /// How far the roof goes past the end of a course at `cell`, to the right or, with `by` -1, to the left: nothing
    /// against what stands there.
    fn past(&self, cell: Cell, by: i32, far: i32) -> i32 {
        if self.house.stands(Frame::beside(self.slope.right, cell, by, 0)) { 0 } else { far }
    }

    /// The slates of a course, and the gutter where it is the slope's lowest; the slates' joints.
    fn course(&mut self, course: Course, under: &[i32]) -> Vec<i32> {
        let Course { first, long } = course;
        let mut chances = Chances::of([self.id, first[1], Frame::along(self.slope.right, first)]);
        let cuts = lengths(long, under, &mut chances);
        let last = Frame::beside(self.slope.right, first, long - 1, 0);
        let is_lowest = !self.goes_on(first);
        let is_free = is_lowest && !self.house.stands(Frame::beside(self.slope.out, first, 1, 0));
        let foot = VOXEL
            + if is_free {
                EAVE
            } else if is_lowest {
                0
            } else {
                LAP
            };
        let mut joint = -self.past(first, -1, VERGE);
        let mut slates = Vec::with_capacity(cuts.len());
        let mut is_long = is_lowest || chances.between(0, 1) == 1;
        let mut slip = if is_lowest { 0 } else { chances.between(0, STEP_SLIP) };
        let mut lift = chances.between(5, 7);
        for cut in cuts.windows(2) {
            let from = joint;
            joint = if cut[1] == long {
                long * VOXEL + self.past(last, 1, VERGE)
            } else {
                cut[1] * VOXEL + chances.between(-2, 2)
            };
            // Beside its neighbour a slate lies flush with it or a step off, never a sliver.
            if !is_lowest && chances.between(0, 1) == 1 {
                is_long = !is_long;
            }
            let from_slip = slip;
            if !is_lowest {
                slip = (slip + chances.between(-2, 2)).clamp(0, STEP_SLIP);
            }
            let from_lift = std::mem::replace(&mut lift, chances.between(5, 7));
            let foot = foot - if is_long { 0 } else { STEP };
            slates.push(Slate { ends: [from, joint], foot: [foot + from_slip, foot + slip], lift: [from_lift, lift] });
        }
        for (n, cut) in cuts.windows(2).enumerate() {
            // The longer of two shows its side at their joint.
            let shows = [
                n > 0 && slates[n - 1].foot[1] < slates[n].foot[0],
                slates.get(n + 1).is_some_and(|next| next.foot[0] < slates[n].foot[1]),
            ];
            self.slate(first, [cut[0], cut[1]], &slates[n], shows, is_free, chances.between(0, 1) == 1);
        }
        if is_free {
            self.gutter(course, &mut chances);
        }
        cuts
    }

    /// Lays one slate, `shows` telling the ends that show beside the next slate's.
    fn slate(
        &mut self,
        first: Cell,
        [from, to]: [i32; 2],
        slate: &Slate,
        shows: [bool; 2],
        is_free: bool,
        is_folded: bool,
    ) {
        let whole = self.whole();
        let line = first[1];
        let along = Frame::along(self.slope.right, first);
        for n in from..to {
            let cell = Frame::beside(self.slope.right, first, n, 0);
            let place = |n| self.place(Run::Slate, line, along + n);
            let mut piece =
                Laid { is_cracked: true, ..Laid::new(cell, vec![cell], Some(place(n)), whole, Tones::Slate) };
            let start = n * VOXEL;
            let ends = [
                if n == from { slate.ends[0] } else { start },
                if n + 1 == to { slate.ends[1] } else { start + VOXEL },
            ];
            let above = Frame::beside(self.slope.out, cell, -1, 1);
            let (up, lift) =
                if uphill(self.house, above) == uphill(self.house, cell) { (UNDER_NEXT, UNDER_LIFT) } else { (0, 0) };
            let head = ends.map(|u| on(self.slope, cell, u - start, lift - up, 2 * lift));
            let edge = |thick: i32| {
                ends.map(|u| {
                    let (foot, lift) = slate.at(u);
                    on(self.slope, cell, u - start, foot + lift - thick, 2 * (lift - thick))
                })
            };
            let (over, below) = (edge(0), edge(THICK));
            if is_folded {
                piece.face(&[head[0], over[0], over[1], head[1]], Paint::Slate, 0);
            } else {
                piece.face(&[over[0], over[1], head[1], head[0]], Paint::Slate, 0);
            }
            // Under the lip at the eaves is no slate but the wall, which would show.
            piece.reach = if is_free { Reach::Wide } else { Reach::Edge };
            piece.face(&[over[0], below[0], below[1], over[1]], Paint::Slate, LIP);
            piece.reach = Reach::Edge;
            let next = |is_shown: bool, n| (!is_shown).then(|| place(n));
            piece.end(&[head[0], below[0], over[0]], Paint::Slate, CUT, next(n == from && shows[0], n - 1));
            piece.end(&[head[1], over[1], below[1]], Paint::Slate, CUT, next(n + 1 == to && shows[1], n + 1));
            piece.reach = Reach::All;
            if is_free {
                let blocks = ends.map(|u| on(self.slope, cell, u - start, VOXEL, 0));
                piece.face(&[blocks[0], blocks[1], below[1], below[0]], Paint::Under, 0);
            }
            self.out.push(piece);
        }
    }

    /// A number for a thing of one tone.
    fn whole(&self) -> u32 {
        u32::try_from(self.out.len()).expect("a building's trim")
    }

    /// The gutter along the foot of a slope's lowest course, in lengths; the first or the last of them hangs loose.
    fn gutter(&mut self, Course { first, long }: Course, chances: &mut Chances) {
        let cuts = lengths(long, &[], chances);
        let is_left = chances.between(0, 1) == 0;
        let last = Frame::beside(self.slope.right, first, long - 1, 0);
        let past = [self.past(first, -1, PAST_BOARDS), self.past(last, 1, PAST_BOARDS)];
        let line = first[1];
        for cut in cuts.windows(2) {
            let whole = self.whole();
            let is_loose = if is_left { cut[0] == 0 } else { cut[1] == long };
            let ends = [
                if cut[0] == 0 { -past[0] } else { cut[0] * VOXEL },
                if cut[1] == long { long * VOXEL + past[1] } else { cut[1] * VOXEL },
            ];
            let drop = |u: i32| {
                let fallen = if is_left { ends[1] - u } else { u - ends[0] };
                if is_loose { LOOSE * fallen / (ends[1] - ends[0]) } else { 0 }
            };
            for n in cut[0]..cut[1] {
                let cell = Frame::beside(self.slope.right, first, n, 0);
                let home = Frame::beside(self.slope.out, cell, 1, 0);
                let along = Frame::along(self.slope.right, cell);
                let place = |along| self.place(Run::Gutter, line, along);
                let mut piece = Laid::new(home, vec![cell], Some(place(along)), whole, Tones::Board);
                piece.reach = Reach::Wide;
                let start = n * VOXEL;
                let us =
                    [if n == cut[0] { ends[0] } else { start }, if n + 1 == cut[1] { ends[1] } else { start + VOXEL }];
                let at = |end: usize, side: i32, up: i32| {
                    let v = VOXEL + EAVE + GUTTER_OUT + side * GUTTER_WIDE;
                    let y = -EAVE - 6 + up * GUTTER_HIGH - drop(us[end]);
                    self.slope.level(cell, us[end] - start, v, y)
                };
                piece.face(&[at(0, 1, 1), at(0, 1, -1), at(1, 1, -1), at(1, 1, 1)], Paint::Gutter, 0);
                // From afar none hangs loose, and a plate goes on from the slope in place of the slates' foot.
                let level = |end: usize, up: i32| {
                    let v = VOXEL + EAVE + GUTTER_OUT + GUTTER_WIDE;
                    self.slope.level(cell, us[end] - start, v, -EAVE - 6 + up * GUTTER_HIGH)
                };
                let foot = |end: usize| self.slope.level(cell, us[end] - start, VOXEL, 0);
                let front = [level(0, 1), level(0, -1), level(1, -1), level(1, 1)];
                piece.plate(Some(place(along)), front, Paint::Gutter, [0; 2]);
                let edge = Some(self.place(Run::Edge, line, along));
                piece.plate(edge, [foot(0), level(0, 1), level(1, 1), foot(1)], Paint::Slate, [0; 2]);
                piece.face(&[at(1, -1, 1), at(1, -1, -1), at(0, -1, -1), at(0, -1, 1)], Paint::Gutter, 0);
                piece.face(&[at(0, -1, -1), at(1, -1, -1), at(1, 1, -1), at(0, 1, -1)], Paint::Gutter, -1);
                // As dark as the slates' lip over it: from afar the two share a row of pixels.
                piece.face(&[at(0, -1, 1), at(0, 1, 1), at(1, 1, 1), at(1, -1, 1)], Paint::Slate, LIP);
                // A loose length shows its end at the joint too.
                let next = |by, is_joint: bool| (!(is_joint && is_loose)).then(|| place(along + by));
                piece.end(
                    &[at(0, -1, 1), at(0, -1, -1), at(0, 1, -1), at(0, 1, 1)],
                    Paint::Gutter,
                    -1,
                    next(-1, n == cut[0]),
                );
                piece.end(
                    &[at(1, 1, 1), at(1, 1, -1), at(1, -1, -1), at(1, -1, 1)],
                    Paint::Gutter,
                    -1,
                    next(1, n + 1 == cut[1]),
                );
                self.out.push(piece);
            }
        }
        let gutter = Gutter {
            slope: self.slope,
            first,
            long,
            end: if is_left { 1 } else { -1 },
            out: VOXEL + EAVE + GUTTER_OUT,
            under: -EAVE - 6 - GUTTER_HIGH,
        };
        gutter.pipe(self.house, self.whole(), self.out);
    }

    /// The barge boards at both ends of a course, and what covers the cut sides of its last blocks.
    fn gable(&mut self, Course { first, long }: Course) {
        let last = Frame::beside(self.slope.right, first, long - 1, 0);
        for (side, by, cell) in [(0, -1, first), (1, 1, last)] {
            let home = Frame::beside(self.slope.right, cell, by, 0);
            if self.house.stands(home) {
                continue;
            }
            // Two blocks a board, as they lie from the ridge down.
            let whole = 1 << 20 | (self.id.cast_unsigned() << 12) | (side << 10) | (cell[1] / 2).cast_unsigned();
            let place = |up| self.place(Run::Barge, side.cast_signed(), cell[1] + up);
            let mut piece = Laid::new(home, vec![cell], Some(place(0)), whole, Tones::Board);
            let edge = if by < 0 { 0 } else { VOXEL };
            let long = VOXEL + if self.goes_on(cell) { 0 } else { EAVE + 6 };
            // As one looks at the board from beside the roof, `near` lies left.
            let (near, far) = if by < 0 { (0, long) } else { (long, 0) };
            let at = |out: usize, v: i32, up: usize| on(self.slope, cell, edge + by * BOARD_OUT[out], v, BOARD_UP[up]);
            let front = [at(1, near, 1), at(1, near, 0), at(1, far, 0), at(1, far, 1)];
            piece.face(&front, Paint::Boards, 0);
            // The runs go up the slope.
            let upward = |[a, b, c, d]: [Point; 4]| if by < 0 { [c, d, a, b] } else { [a, b, c, d] };
            piece.plate(Some(place(0)), upward(front), Paint::Boards, [0; 2]);
            if self.has_soffit(cell) {
                // Behind the board and under it, down to the soffit, or the blocks' steps would show there.
                let goes_on = self.goes_on(cell);
                let at = |v: i32, is_low: bool| match is_low {
                    false => on(self.slope, cell, edge + by, v, 0),
                    true if goes_on => on(self.slope, cell, edge + by, v, -VOXEL - BENEATH),
                    true => self.slope.level(cell, edge + by, v, -BENEATH),
                };
                let (near, far) = if by < 0 { (0, VOXEL) } else { (VOXEL, 0) };
                let run = goes_on.then(|| self.place(Run::Verge, side.cast_signed(), cell[1]));
                let band = [at(near, false), at(near, true), at(far, true), at(far, false)];
                piece.plate(run, upward(band), Paint::Under, [0; 2]);
            }
            piece.reach = Reach::Fine;
            piece.face(&[at(0, far, 1), at(0, far, 0), at(0, near, 0), at(0, near, 1)], Paint::Boards, -1);
            piece.face(&[at(0, near, 1), at(1, near, 1), at(1, far, 1), at(0, far, 1)], Paint::Boards, 0);
            piece.face(&[at(0, far, 0), at(1, far, 0), at(1, near, 0), at(0, near, 0)], Paint::Boards, -1);
            let (left, right) = if by < 0 { (1, 0) } else { (0, 1) };
            let upper = [at(right, 0, 1), at(right, 0, 0), at(left, 0, 0), at(left, 0, 1)];
            let lower = [at(left, long, 1), at(left, long, 0), at(right, long, 0), at(right, long, 1)];
            piece.end(&upper, Paint::Boards, -1, Some(place(1)));
            piece.end(&lower, Paint::Boards, -1, Some(place(-1)));
            self.out.push(piece);
            let mut cover = Laid::new(home, vec![cell], None, whole, Tones::Board);
            let u = edge + by;
            let [a, b, c] =
                [on(self.slope, cell, u, VOXEL, 0), on(self.slope, cell, u, 0, 0), on(self.slope, cell, u, 0, -VOXEL)];
            cover.face(&if by < 0 { [b, c, a] } else { [a, c, b] }, Paint::Under, 0);
            self.out.push(cover);
        }
    }

    /// Whether boards lie under the block at `cell`, as it hangs out past the walls.
    fn has_soffit(&self, cell: Cell) -> bool {
        self.house.is_outside(cell) && !self.house.stands(Frame::beside(self.slope.right, cell, 0, -1))
    }

    /// The boards under the blocks of a course that hang out past the walls: level at the roof's foot, and else along
    /// the slope, over the steps that the blocks make there.
    fn soffits(&mut self, Course { first, long }: Course) {
        let whole = self.whole();
        for n in 0..long {
            let cell = Frame::beside(self.slope.right, first, n, 0);
            let home = Frame::beside(self.slope.right, cell, 0, -1);
            if !self.has_soffit(cell) {
                continue;
            }
            let is_level = !self.goes_on(cell);
            let ends = [
                if n == 0 { -self.past(cell, -1, VERGE) } else { 0 },
                if n + 1 == long { VOXEL + self.past(cell, 1, VERGE) } else { VOXEL },
            ];
            let mut needs = vec![cell];
            if !is_level {
                needs.push(Frame::beside(self.slope.out, cell, 1, -1));
            }
            let mut piece = Laid::new(home, needs, None, whole, Tones::Board);
            let low = |u: i32, v: i32| {
                if is_level {
                    self.slope.level(cell, u, v, -BENEATH)
                } else {
                    on(self.slope, cell, u, v, -VOXEL - BENEATH)
                }
            };
            piece.face(&[low(ends[0], 0), low(ends[1], 0), low(ends[1], VOXEL), low(ends[0], VOXEL)], Paint::Under, 0);
            let run = is_level.then(|| self.place(Run::Soffit, first[1], Frame::along(self.slope.right, cell)));
            let plate = [low(ends[0], VOXEL), low(ends[0], 0), low(ends[1], 0), low(ends[1], VOXEL)];
            piece.plate(run, plate, Paint::Under, [0; 2]);
            // Up to the block's underside, which would show over the board from the side.
            for (by, u, is_open) in [(-1, -1, ends[0] < 0), (1, VOXEL + 1, ends[1] > VOXEL)] {
                if is_open {
                    let foot =
                        if is_level { self.slope.level(cell, u, VOXEL, 0) } else { on(self.slope, cell, u, VOXEL, 0) };
                    let mut side = [low(u, 0), low(u, VOXEL), foot, self.slope.level(cell, u, 0, 0)];
                    if by > 0 {
                        side.reverse();
                    }
                    piece.face(&side, Paint::Under, 0);
                }
            }
            self.out.push(piece);
        }
    }

    /// The caps over a course at the ridge, where another slope's lies back to back with it: once for the two.
    fn caps(&mut self, Course { first, long }: Course) {
        let uphill_way = self.slope.out.opposite();
        let back = |cell| Frame::beside(uphill_way, cell, 1, 0);
        let is_first_of_two = matches!(self.slope.out, Dir::Pz | Dir::Px);
        if !is_first_of_two || uphill(self.house, back(first)) != Some(self.slope.out) {
            return;
        }
        let mut chances = Chances::of([self.id, -1, long]);
        let cuts = lengths(long, &[], &mut chances);
        let last = Frame::beside(self.slope.right, first, long - 1, 0);
        for cut in cuts.windows(2) {
            let whole = self.whole();
            // Each lies on the one before it.
            let ends = [
                if cut[0] == 0 { -self.past(first, -1, PAST_BOARDS) } else { cut[0] * VOXEL - 3 },
                if cut[1] == long { long * VOXEL + self.past(last, 1, PAST_BOARDS) } else { cut[1] * VOXEL },
            ];
            let high = |u: i32| CAP_OVER + between(1, 0, u - ends[0], ends[1] - ends[0]);
            for n in cut[0]..cut[1] {
                let cell = Frame::beside(self.slope.right, first, n, 0);
                let place = |n| self.place(Run::Cap, 0, n);
                let home = Frame::beside(self.slope.right, cell, 0, 1);
                let mut piece = Laid::new(home, vec![cell, back(cell)], Some(place(n)), whole, Tones::Slate);
                let start = n * VOXEL;
                let us =
                    [if n == cut[0] { ends[0] } else { start }, if n + 1 == cut[1] { ends[1] } else { start + VOXEL }];
                let at = |end: usize, side: i32, over: i32| {
                    self.slope.level(cell, us[end] - start, side * CAP_WING, VOXEL - side.abs() * CAP_WING + over)
                };
                let [top, edge] =
                    [[0, 1].map(|end| at(end, 0, high(us[end]))), [0, 1].map(|end| at(end, 1, high(us[end])))];
                let far = [0, 1].map(|end| at(end, -1, high(us[end])));
                let foot = |end, side| at(end, side, 0);
                piece.face(&[top[0], edge[0], edge[1], top[1]], Paint::Slate, 0);
                piece.face(&[top[1], far[1], far[0], top[0]], Paint::Slate, 0);
                piece.reach = Reach::Fine;
                piece.face(&[edge[0], foot(0, 1), foot(1, 1), edge[1]], Paint::Slate, LIP);
                piece.face(&[far[1], foot(1, -1), foot(0, -1), far[0]], Paint::Slate, LIP);
                let next = |is_end: bool, n| (!is_end).then(|| place(n));
                let ridge = [foot(0, 0), foot(1, 0)];
                let left = next(n == cut[0], n - 1);
                piece.end(&[top[0], far[0], foot(0, -1), ridge[0]], Paint::Slate, CUT, left);
                piece.end(&[top[0], ridge[0], foot(0, 1), edge[0]], Paint::Slate, CUT, left);
                let right = next(n + 1 == cut[1], n + 1);
                piece.end(&[top[1], ridge[1], foot(1, -1), far[1]], Paint::Slate, CUT, right);
                piece.end(&[top[1], edge[1], foot(1, 1), ridge[1]], Paint::Slate, CUT, right);
                self.out.push(piece);
            }
        }
    }
}
