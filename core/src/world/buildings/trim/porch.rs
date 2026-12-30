//! A porch's roof over the posts that are blocks: sheets of tin from the wall to past the deck's edge, on spars from the
//! wall and a beam, which short posts and braces hold up from the blocks.
//!
//! The rules are the study's (D-PYB3BRO67XFTAJRG), but lower than it at the wall, as the eave lies closer over it here,
//! and higher over the posts: whoever steps up to the deck keeps clear of the tin's edge, and their eye of the beam.
//! A sheet hangs on the wall it begins at, a length of beam on the posts at both its ends, and a brace on its own post.

use super::super::outworks::{PORCH_DEPTH, PorchPlace};
use super::slab::{Side, Slab};
use super::{Cell, Chances, Frame, House, Laid, Paint, Pile, Reach, Tones, VOXEL};
use crate::world::shape::{PARTS, POST_ACROSS};

/// How high the tin's underside is over the posts' blocks at the wall. It falls by a fifth of the way out.
const TIN_HIGH: i32 = 90;
const FALL: i32 = 5;
/// How far the tin reaches past the deck, and past its ends.
const TIN_OUT: i32 = 13;
const TIN_PAST: i32 = 45;
/// The sheets lie in waves, so wide and so high, and each covers so many of the wall's blocks.
const WAVE: i32 = 64;
const WAVE_HIGH: i32 = 5;
const SHEET: i32 = 2;
/// The beam over the posts' blocks: its two edges, half its depth, and how far past the outer posts' middles it goes.
const BEAM: [i32; 2] = [36, 56];
const BEAM_DEEP: i32 = 8;
const BEAM_PAST: i32 = 45;
/// The longest length of beam that its corners' bits hold.
const BEAM_LONG: i32 = 6 * VOXEL;
/// A brace: how far along the beam and how far down the post it reaches, and half its width.
const BRACE: [i32; 2] = [58, 62];
const BRACE_HALF: i32 = 4;
/// A spar's half width and its height, and how far from the deck's ends the outer ones lie.
const SPAR: [i32; 2] = [6, 17];
const SPAR_IN: i32 = 38;
/// What tells a length of beam from what else is told by its place, and the porch's things from the others' numbers.
const RUN: u32 = 1 << 30;
/// The same of the tin from afar, over and under it.
const TIN_RUNS: [u32; 2] = [RUN | 1, RUN | 2];
const WHOLE: u32 = 1 << 25;

/// The middle of the row of posts, out from the wall.
const POSTS_OUT: i32 = PORCH_DEPTH * VOXEL - VOXEL / 2;

struct Porch<'a> {
    house: &'a House<'a>,
    wall: Frame,
    /// The wall's block behind the deck's first column from the left, level with the posts' first blocks.
    corner: Cell,
    wide: i32,
    /// The columns the posts stand in, from the left.
    posts: Vec<i32>,
    high: i32,
    things: u32,
    out: &'a mut Pile,
}

/// Lays the porch's roof of `house` into `out`, if it has a porch.
pub(super) fn lay(house: &House<'_>, out: &mut Pile) {
    let Some(PorchPlace { run, posts, high }) = house.library.porch_place(&house.placed) else {
        return;
    };
    let wall = Frame::facing(run.side);
    let (corner, wide) = (house.left_end(wall, run.from, run.to), run.to - run.from);
    let is_right = corner == house.wall_block(run.side, run.from);
    let mut posts: Vec<i32> = posts.iter().map(|&at| if is_right { at } else { wide - 1 - at }).collect();
    posts.sort_unstable();
    let mut porch = Porch { house, wall, corner, wide, posts, high, things: 0, out };
    porch.tin();
    porch.spars();
    porch.beams();
    porch.braces();
    porch.posts();
}

impl Porch<'_> {
    /// The block `a` columns to the right and `out` from the wall, `y` over the deck.
    const fn cell(&self, a: i32, y: i32, out: i32) -> Cell {
        Frame::beside(self.wall.out, Frame::beside(self.wall.right, self.corner, a, y), out, 0)
    }

    /// A piece that is a thing of its own.
    fn piece(&mut self, home: Cell, needs: Vec<Cell>, reach: Reach) -> Laid {
        self.things += 1;
        Laid { reach, ..Laid::new(home, needs, None, WHOLE + self.things, Tones::Board) }
    }

    /// The point `u` along the wall and `v` out from it, `y` over the posts' blocks.
    const fn at(&self, [u, v, y]: [i32; 3]) -> [i32; 3] {
        self.wall.level(self.corner, u, VOXEL + v, self.high * VOXEL + y)
    }

    /// Lays `slab`'s faces on `sides`, near by and from afar alike.
    fn faces(&self, piece: &mut Laid, slab: Slab, paint: Paint, sides: &[(Side, i8)]) {
        for &(side, tone) in sides {
            let face = slab.face(side, |point| self.at(point));
            piece.face(&face, paint, tone);
            piece.plate(None, face, paint, [tone; 2]);
        }
    }

    /// The wall's blocks among the columns `from..to` in the row the roof begins in.
    fn wall_blocks(&self, from: i32, to: i32) -> Vec<Cell> {
        let row = self.high + TIN_HIGH / VOXEL;
        (from..to).map(|a| self.cell(a, row, 0)).filter(|&cell| self.house.stands(cell)).collect()
    }

    fn tin(&mut self) {
        let edge = PORCH_DEPTH * VOXEL + TIN_OUT;
        let sheets = (self.wide + SHEET - 1) / SHEET;
        let mended = Chances::of([self.corner[0], self.corner[2], self.wide]).between(0, sheets - 1);
        for n in 0..sheets {
            let columns = [n * SHEET, ((n + 1) * SHEET).min(self.wide)];
            let needs = self.wall_blocks(columns[0], columns[1]);
            if needs.is_empty() {
                continue;
            }
            let ends = [
                columns[0] * VOXEL - if n == 0 { TIN_PAST } else { 0 },
                columns[1] * VOXEL + if n + 1 == sheets { TIN_PAST } else { 0 },
            ];
            let home = self.cell(columns[0], self.high + 1, PORCH_DEPTH / 2 + 1);
            let mut piece = self.piece(home, needs, Reach::All);
            let paint = if n == mended { Paint::Mended } else { Paint::Tin };
            let on = |u: i32, v: i32, over: i32| self.at([u, v, TIN_HIGH - v / FALL + over]);
            piece.face(&[on(ends[0], 0, 0), on(ends[1], 0, 0), on(ends[1], edge, 0), on(ends[0], edge, 0)], paint, -2);
            // Flat from afar.
            let [near, far] = ends.map(|u| [on(u, 0, 0), on(u, edge, 0)]);
            let [over, under] = TIN_RUNS.map(|run| Some((run, n)));
            piece.plate(over, [near[0], near[1], far[1], far[0]], paint, [0; 2]);
            piece.plate(under, [near[1], near[0], far[0], far[1]], paint, [-2; 2]);
            let waves = ((ends[1] - ends[0] + WAVE / 2) / WAVE).max(1);
            let crossing = |half: i32| ends[0] + (ends[1] - ends[0]) * half / (2 * waves);
            for wave in 0..waves {
                let [left, top, right] = [0, 1, 2].map(|half| crossing(2 * wave + half));
                piece.reach = Reach::All;
                for ([a, a_over], [b, b_over]) in [([left, 0], [top, WAVE_HIGH]), ([top, WAVE_HIGH], [right, 0])] {
                    let face = [on(a, 0, a_over), on(a, edge, a_over), on(b, edge, b_over), on(b, 0, b_over)];
                    piece.face(&face, paint, 0);
                }
                piece.reach = Reach::Edge;
                piece.face(&[on(top, edge, WAVE_HIGH), on(left, edge, 0), on(right, edge, 0)], paint, -1);
            }
            self.out.push(piece);
        }
    }

    /// The spars under the tin, from the wall to the beam, as many as there are posts.
    fn spars(&mut self) {
        let count = i32::try_from(self.posts.len()).expect("a porch's posts");
        let [half, high] = SPAR;
        let (back, front) = (0, POSTS_OUT - BEAM_DEEP);
        for n in 0..count {
            let middle = SPAR_IN + (self.wide * VOXEL - 2 * SPAR_IN) * n / (count - 1).max(1);
            let column = middle / VOXEL;
            let needs = self.wall_blocks(column, column + 1);
            if needs.is_empty() {
                continue;
            }
            let mut piece = self.piece(self.cell(column, self.high + 1, 2), needs, Reach::Fine);
            let slab = Slab { u: [middle - half, middle + half], v: [back, front], y: [-high, 0] };
            for (side, tone) in [(Side::Under, -2), (Side::Left, -1), (Side::Right, -1)] {
                let face = slab.face(side, |[u, v, y]| self.at([u, v, TIN_HIGH - v / FALL + y]));
                piece.face(&face, Paint::Timber, tone);
            }
            self.out.push(piece);
        }
    }

    /// The beam in lengths from post to post, or shorter ones where the posts are far apart. Each length hangs on both
    /// posts.
    fn beams(&mut self) {
        let middles: Vec<i32> = self.posts.iter().map(|&post| post * VOXEL + VOXEL / 2).collect();
        let last = middles.len().saturating_sub(2);
        let mut place = 0;
        for (n, posts) in middles.windows(2).enumerate() {
            let needs = [n, n + 1].map(|post| self.cell(self.posts[post], self.high - 1, PORCH_DEPTH)).to_vec();
            let from = posts[0] - if n == 0 { BEAM_PAST } else { 0 };
            let to = posts[1] + if n == last { BEAM_PAST } else { 0 };
            let lengths = (to - from + BEAM_LONG - 1) / BEAM_LONG;
            let cut = |at: i32| from + (to - from) * at / lengths;
            for length in 0..lengths {
                let u = [cut(length), cut(length + 1)];
                let home = self.cell(i32::midpoint(u[0], u[1]) / VOXEL, self.high, PORCH_DEPTH);
                let mut piece = self.piece(home, needs.clone(), Reach::All);
                piece.place = Some((RUN, place));
                let slab = Slab { u, v: [POSTS_OUT - BEAM_DEEP, POSTS_OUT + BEAM_DEEP], y: BEAM };
                self.faces(&mut piece, slab, Paint::Timber, &[(Side::Front, 0), (Side::Back, 0), (Side::Under, -2)]);
                for (side, by) in [(Side::Left, -1), (Side::Right, 1)] {
                    let end = slab.face(side, |point| self.at(point));
                    piece.end(&end, Paint::Timber, -1, Some((RUN, place + by)));
                    piece.plate(None, end, Paint::Timber, [-1; 2]);
                }
                self.out.push(piece);
                place += 1;
            }
        }
    }

    /// Each post's brace.
    fn braces(&mut self) {
        let last = self.posts.len().saturating_sub(1);
        // One post alone has no beam for a brace to go to.
        for (n, column) in self.posts.clone().into_iter().enumerate().filter(|_| last > 0) {
            let needs = vec![self.cell(column, self.high - 1, PORCH_DEPTH)];
            let mut piece = self.piece(self.cell(column, self.high, PORCH_DEPTH), needs, Reach::Fine);
            self.brace(&mut piece, column * VOXEL + VOXEL / 2, if n == last { -1 } else { 1 });
            self.out.push(piece);
        }
    }

    /// The brace from the post whose middle is at `post` to the beam, to the right (`way` 1) or to the left (-1).
    fn brace(&self, piece: &mut Laid, post: i32, way: i32) {
        let foot = [post, BEAM[0] - BRACE[1]];
        let head = [post + way * BRACE[0], BEAM[0]];
        // Its two edges, over and under it, and its two sides.
        let point = |[u, y]: [i32; 2], over: i32, out: i32| {
            self.at([u - way * over * BRACE_HALF, POSTS_OUT + out * 3 * BRACE_HALF / 2, y + over * BRACE_HALF])
        };
        let ring = [(1, 1), (-1, 1), (-1, -1), (1, -1)];
        for (n, tone) in (0..4).zip([0, -2, 0, 1]) {
            let [(over, out), (next_over, next_out)] = [ring[n], ring[(n + 1) % 4]];
            let mut face = [
                point(foot, over, out),
                point(foot, next_over, next_out),
                point(head, next_over, next_out),
                point(head, over, out),
            ];
            if way < 0 {
                face.reverse();
            }
            piece.face(&face, Paint::Timber, tone);
        }
    }

    /// What goes on from a post's blocks up to the beam.
    fn posts(&mut self) {
        let across = POST_ACROSS.map(|at| at * VOXEL / PARTS);
        for column in self.posts.clone() {
            let needs = vec![self.cell(column, self.high - 1, PORCH_DEPTH)];
            let mut piece = self.piece(self.cell(column, self.high, PORCH_DEPTH), needs, Reach::All);
            let slab = Slab {
                u: across.map(|at| column * VOXEL + at),
                v: across.map(|at| (PORCH_DEPTH - 1) * VOXEL + at),
                y: [0, BEAM[0]],
            };
            let sides = [(Side::Front, 0), (Side::Back, 0), (Side::Left, 0), (Side::Right, 0)];
            self.faces(&mut piece, slab, Paint::Timber, &sides);
            self.out.push(piece);
        }
    }
}
