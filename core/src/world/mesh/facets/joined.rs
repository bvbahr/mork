//! The far mesh of faceted ground: the near one's own surface with its faces joined, so that what a chunk shows from
//! afar has the shape it has near by and meets a chunk drawn at any other level edge to edge.
//!
//! Whole faces in one plane, of one block, are joined to the largest rectangles a scan finds, wherever they lie, and the
//! slopes of slants along their course only. Faces that natural ground crosses, cut sides and the ground itself go out as
//! they are near by. Then an edge of a joined face is split wherever another face's corner lies on it, and on the chunk's
//! border at every voxel, as the chunk beyond may be drawn near: so no corner lies on a longer edge, where the
//! rasteriser may leave a sliver open between the two.
//!
//! Faces are joined only where the lights of all their corners lie in one plane, sky and block light each. The blend
//! across the joined face is then what the faces' own blends are, to the point: from afar a face is drawn neither darker
//! than the sim (D-DN5S2O3ILYK6OQWP) nor brighter than near by.

use super::super::super::block::MorkBlockId;
use super::super::super::coords::{EDGE, VOLUME};
use super::super::super::light::{Gather, Heap, Store};
use super::super::{AXES, Field, JoinedCorner, Quad, RISE_ONE, SLOPE_WORD_BITS};
use crate::actors::arena::Full;

/// The sets of faces that are scanned each for itself: the whole ones by the way they face, then the slopes.
const SETS: usize = 7;
const SLOPES: usize = SETS - 1;

/// The corners of a face in the order a quad has them.
pub(super) const SQUARE: [[usize; 2]; 4] = [[0, 0], [1, 0], [1, 1], [0, 1]];

/// The places of a chunk's voxel lattice along one axis.
const NODES: usize = EDGE + 1;

const BLOCK_BITS: u32 = 6;
const HELD: u32 = 1 << (BLOCK_BITS + SLOPE_WORD_BITS);
const WIDE_SHIFT: u32 = BLOCK_BITS + SLOPE_WORD_BITS + 1;
const HIGH_SHIFT: u32 = WIDE_SHIFT + 4;
const _: () = assert!(HIGH_SHIFT + 4 <= u32::BITS && EDGE == 16, "a rectangle's two sides, less one, in 4 bits each");

/// One face held to be joined, or the rectangle it is the first of.
#[derive(Clone, Copy, Default)]
struct Held {
    /// The block; a slope's word; `HELD`; and once joined the rectangle's two sides, less one each. A scan meets no
    /// rectangle made before, as it goes the way that they grow.
    kind: u32,
    /// The lights of its corners, a byte each.
    light: u32,
}

/// The faces of one chunk that wait to be joined, blank between chunks, as each is taken out when it is drawn.
pub(in super::super) struct Faces<S: Store = Heap> {
    held: S::Buf<Held>,
}

impl<S: Store> Faces<S> {
    pub(in super::super) fn made_in(store: &S) -> Result<Self, Full> {
        Ok(Self { held: store.buf(SETS * VOLUME, Held::default())? })
    }
}

/// How the block and the sky light go over a face whose corners lie in one plane of each: the level at its first corner,
/// and how that changes a voxel along each side.
#[derive(Clone, Copy)]
pub(super) struct Lights([[i32; 3]; 2]);

impl Lights {
    fn level(lights: u32, corner: usize, kind: usize) -> i32 {
        (lights >> (8 * corner + 4 * kind) & 15) as i32
    }

    /// The planes of the corners' `lights`, a byte each in the order of `SQUARE`; none where a kind lies in none.
    pub(super) fn of(lights: u32) -> Option<Self> {
        let plane = |kind| {
            let [first, u, both, v] = std::array::from_fn(|corner| Self::level(lights, corner, kind));
            (both - u == v - first).then_some([first, u - first, v - first])
        };
        Some(Self([plane(0)?, plane(1)?]))
    }

    fn levels(self, [x, y]: [usize; 2]) -> [i32; 2] {
        self.0.map(|[first, along_u, along_v]| first + along_u * x as i32 + along_v * y as i32)
    }

    /// The light `x` and `y` voxels from the first corner.
    pub(super) fn at(self, at: [usize; 2]) -> u8 {
        let [block, sky] = self.levels(at);
        (block | sky << 4) as u8
    }

    /// Whether the face that lies `x` and `y` voxels from the first has `lights` that go on in the same planes.
    pub(super) fn go_on(self, [x, y]: [usize; 2], lights: u32) -> bool {
        SQUARE
            .into_iter()
            .enumerate()
            .all(|(corner, [u, v])| self.levels([x + u, y + v]) == [0, 1].map(|kind| Self::level(lights, corner, kind)))
    }
}

/// The corners of the voxel lattice that some face of the chunk has a corner on.
struct Lattice([u64; NODES.pow(3).div_ceil(64)]);

impl Lattice {
    fn bit([x, y, z]: [usize; 3]) -> (usize, u32) {
        let node = x + NODES * (z + NODES * y);
        (node / 64, node as u32 % 64)
    }

    fn mark(&mut self, at: [usize; 3]) {
        let (word, bit) = Self::bit(at);
        self.0[word] |= 1 << bit;
    }

    fn has(&self, at: [usize; 3]) -> bool {
        let (word, bit) = Self::bit(at);
        self.0[word] >> bit & 1 != 0
    }
}

/// Takes the near mesh's quads as they are made: holds those that are joined and lets the others through to `out`.
pub(super) struct Joiner<'a, S: Store, G> {
    faces: &'a mut Faces<S>,
    /// Tells the whole faces that are left out.
    is_bared: &'a dyn Fn(Quad) -> bool,
    /// Which sets hold any.
    any: [bool; SETS],
    corners: Lattice,
    out: &'a mut G,
}

impl<S: Store, G: Gather<Quad>> Gather<Quad> for Joiner<'_, S, G> {
    fn clear(&mut self) {
        self.out.clear();
    }

    fn push(&mut self, quad: Quad) {
        match quad.field() {
            Field::Face { .. } if (self.is_bared)(quad) => {}
            Field::Face { .. } => self.hold(quad.face(), quad.voxel(), 0, quad),
            Field::Slope { .. } if quad.is_slant() && quad.face() == 3 => {
                self.hold(SLOPES, quad.origin(), quad.0[3] & ((1 << SLOPE_WORD_BITS) - 1), quad);
            }
            Field::Slope { rises } => {
                self.mark_side(quad, rises);
                self.out.push(quad);
            }
            Field::Facet => {
                let cell = quad.facet_cell();
                for vert in quad.facet_verts().into_iter().filter(|vert| vert.iter().all(|at| at.is_multiple_of(64))) {
                    self.corners.mark([0, 1, 2].map(|k| cell[k] * 4 + usize::from(vert[k] / 64)));
                }
                self.out.push(quad);
            }
            Field::Ladder { .. } | Field::Joined { .. } => self.out.push(quad),
        }
    }
}

/// A rectangle of joined faces of one set, by its first face.
struct Rectangle {
    set: usize,
    voxel: [usize; 3],
    block: MorkBlockId,
    word: u32,
    /// How many faces it has along the set's two axes.
    sides: [usize; 2],
    light: u32,
}

impl<'a, S: Store, G: Gather<Quad>> Joiner<'a, S, G> {
    pub(super) fn new(faces: &'a mut Faces<S>, is_bared: &'a dyn Fn(Quad) -> bool, out: &'a mut G) -> Self {
        Self { faces, is_bared, any: [false; SETS], corners: Lattice([0; NODES.pow(3).div_ceil(64)]), out }
    }

    /// The axes a set's faces lie in layers across and span: a slope's as a face up.
    fn axes(set: usize) -> (usize, usize, usize) {
        if set == SLOPES { AXES[1] } else { AXES[set / 2] }
    }

    fn place(set: usize, layer: usize, [u, v]: [usize; 2]) -> usize {
        ((set * EDGE + layer) * EDGE + v) * EDGE + u
    }

    fn hold(&mut self, set: usize, voxel: [usize; 3], word: u32, quad: Quad) {
        let (axis, ua, va) = Self::axes(set);
        self.any[set] = true;
        self.faces.held[Self::place(set, voxel[axis], [voxel[ua], voxel[va]])] =
            Held { kind: HELD | word << BLOCK_BITS | u32::from(quad.block()), light: quad.0[2] };
    }

    /// Marks the corners of a slant's cut side.
    fn mark_side(&mut self, quad: Quad, rises: [u8; 4]) {
        let (_, ua, va) = AXES[quad.face() / 2];
        for ([u, v], rise) in SQUARE.into_iter().zip(rises) {
            let mut at = quad.origin();
            at[ua] += u;
            at[va] += v;
            at[1] = quad.origin()[1] + usize::from(rise) / RISE_ONE as usize;
            self.corners.mark(at);
        }
    }

    /// Joins what is held and draws it.
    pub(super) fn finish(mut self) {
        let any = self.any;
        let sets = || (0..SETS).filter(|&set| any[set]);
        for set in sets() {
            for (layer, u, v) in Self::squares() {
                self.join(set, layer, [u, v]);
            }
        }
        for set in sets() {
            for (layer, u, v) in Self::squares() {
                let held = std::mem::take(&mut self.faces.held[Self::place(set, layer, [u, v])]);
                if held.kind != 0 {
                    self.draw(&Self::rectangle(set, layer, [u, v], held));
                }
            }
        }
    }

    fn squares() -> impl Iterator<Item = (usize, usize, usize)> {
        (0..EDGE).flat_map(|layer| (0..EDGE).flat_map(move |u| (0..EDGE).map(move |v| (layer, u, v))))
    }

    /// Makes the face at `from` of `layer`, if one is held there, the first of the rectangle that reaches farthest along
    /// the second axis and then as far as it can along the first, and takes the others of it out.
    fn join(&mut self, set: usize, layer: usize, from: [usize; 2]) {
        let first = self.faces.held[Self::place(set, layer, from)];
        if first.kind == 0 {
            return;
        }
        let mut sides = [1, 1];
        if let Some(lights) = Lights::of(first.light) {
            let joins = |[x, y]: [usize; 2]| {
                let at = [from[0] + x, from[1] + y];
                if at.iter().any(|&at| at >= EDGE) {
                    return false;
                }
                let other = self.faces.held[Self::place(set, layer, at)];
                other.kind == first.kind && lights.go_on([x, y], other.light)
            };
            // A slope only along its course, which is the first axis, z, where it rises along x.
            let along_first = Quad::of_slope_word(first.kind >> BLOCK_BITS).0.direction().0 == 0;
            let [free_u, free_v] = if set == SLOPES { [along_first, !along_first] } else { [true, true] };
            while free_v && joins([0, sides[1]]) {
                sides[1] += 1;
            }
            while free_u && (0..sides[1]).all(|y| joins([sides[0], y])) {
                sides[0] += 1;
            }
        }
        for (x, y) in (0..sides[0]).flat_map(|x| (0..sides[1]).map(move |y| (x, y))) {
            self.faces.held[Self::place(set, layer, [from[0] + x, from[1] + y])] = Held::default();
        }
        let kind = first.kind | (sides[0] as u32 - 1) << WIDE_SHIFT | (sides[1] as u32 - 1) << HIGH_SHIFT;
        let joined = Held { kind, light: first.light };
        self.faces.held[Self::place(set, layer, from)] = joined;
        let rectangle = Self::rectangle(set, layer, from, joined);
        let [wide, high] = rectangle.spans();
        for [x, y] in SQUARE {
            self.corners.mark(rectangle.node([x * wide, y * high]));
        }
    }

    fn rectangle(set: usize, layer: usize, from: [usize; 2], held: Held) -> Rectangle {
        let (axis, ua, va) = Self::axes(set);
        let mut voxel = [0; 3];
        [voxel[axis], voxel[ua], voxel[va]] = [layer, from[0], from[1]];
        Rectangle {
            set,
            voxel,
            block: (held.kind & ((1 << BLOCK_BITS) - 1)) as MorkBlockId,
            word: held.kind >> BLOCK_BITS & ((1 << SLOPE_WORD_BITS) - 1),
            sides: [WIDE_SHIFT, HIGH_SHIFT].map(|shift| (held.kind >> shift & 15) as usize + 1),
            light: held.light,
        }
    }

    /// Draws a rectangle with its two edges that run along its first span and its two others split where they must be.
    ///
    /// Its outline is cut into triangles that each share an edge with the one before, so that they pair up to quads: from
    /// the second corner of the near edge over the near side, then on between the two edges, then from the last corner but
    /// one of the far edge over the far side. No triangle has its three corners on one edge.
    fn draw(&mut self, rectangle: &Rectangle) {
        let spans = rectangle.spans();
        let corner = |at| rectangle.corner(at);
        let near = Edge::along(&self.corners, rectangle, 0, 0);
        let far = Edge::along(&self.corners, rectangle, 0, spans[1]);
        let left = Edge::along(&self.corners, rectangle, 1, 0);
        let right = Edge::along(&self.corners, rectangle, 1, spans[0]);
        let out = &mut *self.out;
        if [&near, &far, &left, &right].iter().all(|edge| edge.len == 2) {
            // The diagonal is the one a lone face has near by, whose lights may lie in no plane.
            let mut corners = SQUARE.map(|[x, y]| corner([x * spans[0], y * spans[1]]));
            if rectangle.is_turned() {
                corners.rotate_left(1);
            }
            out.push(rectangle.quad(corners));
            return;
        }
        let mut waits: Option<[JoinedCorner; 3]> = None;
        let mut triangle = |corners: [[usize; 2]; 3]| {
            let corners = corners.map(corner);
            match waits.take() {
                None => waits = Some(corners),
                Some(first) => out.push(rectangle.quad(paired(first, corners))),
            }
        };
        for side in left.places().windows(2) {
            triangle([[near.at[1], 0], [0, side[1]], [0, side[0]]]);
        }
        let (mut n, mut f) = (1, 0);
        while n + 1 < near.len || f + 2 < far.len {
            // The edge that is behind goes on, which keeps the triangles from growing thin.
            if f + 2 >= far.len || n + 1 < near.len && near.at[n + 1] <= far.at[f + 1] {
                triangle([[near.at[n], 0], [near.at[n + 1], 0], [far.at[f], spans[1]]]);
                n += 1;
            } else {
                triangle([[near.at[n], 0], [far.at[f + 1], spans[1]], [far.at[f], spans[1]]]);
                f += 1;
            }
        }
        for side in right.places().windows(2) {
            triangle([[far.at[f], spans[1]], [spans[0], side[0]], [spans[0], side[1]]]);
        }
        if let Some([a, b, c]) = waits {
            out.push(rectangle.quad([a, b, c, a]));
        }
    }
}

/// The places along one edge of a rectangle that it has corners at, both its ends among them.
struct Edge {
    at: [usize; NODES],
    len: usize,
}

impl Edge {
    /// The edge along span `along` of `rectangle` that lies at `across` on the other.
    fn along(corners: &Lattice, rectangle: &Rectangle, along: usize, across: usize) -> Self {
        let length = rectangle.spans()[along];
        let node = |at: usize| rectangle.node(if along == 0 { [at, across] } else { [across, at] });
        let (from, to) = (node(0), node(length));
        let on_border = (0..3).any(|k| from[k] == to[k] && from[k].is_multiple_of(EDGE));
        let mut edge = Self { at: [0; NODES], len: 0 };
        for at in (0..=length).filter(|&at| at == 0 || at == length || on_border || corners.has(node(at))) {
            edge.at[edge.len] = at;
            edge.len += 1;
        }
        edge
    }

    fn places(&self) -> &[usize] {
        &self.at[..self.len]
    }
}

impl Rectangle {
    /// Its two spans: along its set's two axes, or for slopes along the course and up.
    fn spans(&self) -> [usize; 2] {
        if self.set == SLOPES { [self.sides[0].max(self.sides[1]), 1] } else { self.sides }
    }

    /// Whether its spans begin at another corner than the first of its first face: those of a slope that falls as its axis
    /// rises, as they go up.
    fn is_turned(&self) -> bool {
        self.set == SLOPES && !Quad::of_slope_word(self.word).0.direction().1
    }

    /// The place on its set's two axes, from its first face's corner, of the point at `at` on its spans.
    fn on_axes(&self, [x, y]: [usize; 2]) -> [usize; 2] {
        if self.set != SLOPES {
            return [x, y];
        }
        let (axis, positive) = Quad::of_slope_word(self.word).0.direction();
        let uphill = if positive { y } else { 1 - y };
        if axis == 0 { [x, uphill] } else { [uphill, x] }
    }

    /// The place on the voxel lattice of the point at `at` on its spans.
    fn node(&self, at: [usize; 2]) -> [usize; 3] {
        let on_axes = self.on_axes(at);
        let (axis, ua, va) = if self.set == SLOPES { AXES[1] } else { AXES[self.set / 2] };
        let mut node = self.voxel;
        node[ua] += on_axes[0];
        node[va] += on_axes[1];
        node[axis] += if self.set == SLOPES { at[1] } else { self.set % 2 };
        node
    }

    fn corner(&self, at: [usize; 2]) -> JoinedCorner {
        let node = self.node(at);
        let numbers = if self.set == SLOPES {
            let (axis, _) = Quad::of_slope_word(self.word).0.direction();
            [node[2 - axis], node[1]]
        } else {
            let (_, ua, va) = AXES[self.set / 2];
            [node[ua], node[va]]
        };
        let on_axes = self.on_axes(at);
        let light = if let Some(lights) = Lights::of(self.light) {
            lights.at(on_axes)
        } else {
            // One face alone, which has no corners but its own.
            let k = SQUARE.iter().position(|&corner| corner == on_axes).expect("a corner of its own");
            (self.light >> (8 * k)) as u8
        };
        JoinedCorner { at: numbers, light }
    }

    /// Two of its triangles as a quad, `corners` given counter-clockwise in the plane of its spans, which for half of
    /// the ways a face can look is clockwise as it is seen.
    fn quad(&self, [a, b, c, d]: [JoinedCorner; 4]) -> Quad {
        let seen = |clockwise: bool| if clockwise { [a, d, c, b] } else { [a, b, c, d] };
        if self.set != SLOPES {
            let (axis, _, _) = AXES[self.set / 2];
            let positive = self.set % 2 == 1;
            let plane = self.voxel[axis] + usize::from(positive);
            return Quad::joined(self.set, plane, self.block, seen(!positive));
        }
        let (uphill, reached) = Quad::of_slope_word(self.word);
        let (axis, positive) = uphill.direction();
        let foot = [self.voxel[1], self.voxel[axis] + usize::from(!positive)];
        // The course's axis and up span the plane with its outer side before them for +x and -z.
        Quad::joined_slope(foot, self.block, (uphill, reached), seen((axis == 0) != positive))
    }
}

/// Two triangles that share an edge as a quad's corners, the edge from its first to its third.
fn paired(first: [JoinedCorner; 3], second: [JoinedCorner; 3]) -> [JoinedCorner; 4] {
    let alone = |of: [JoinedCorner; 3], other: [JoinedCorner; 3]| {
        of.iter().position(|corner| other.iter().all(|theirs| theirs.at != corner.at)).expect("they share one edge")
    };
    let k = alone(first, second);
    [first[(k + 2) % 3], first[k], first[(k + 1) % 3], second[alone(second, first)]]
}
