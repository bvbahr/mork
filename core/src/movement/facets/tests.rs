use super::patches::{CALM, Patch, ROUGH, Store, chunk_of};
use super::*;
use crate::content::tests_support::base_shared;
use crate::world::block::Facing;
use crate::world::shape::SolidShape;

/// The squared tangent of 50 degrees in 65536ths.
const SQUARED_TANGENT: u32 = 93_080;
const LIMIT: Limit = Limit::new(SQUARED_TANGENT).expect("50 degrees");
/// Voxels along a chunk's edge: every ground here is laid so that what it tries lies on both sides of 16.
const CHUNK: i32 = 16;
const CHUNK_UNITS: i32 = CHUNK * VOXEL;
/// A tick of the fastest throw the step is held to, 64 m/s at 30 Hz.
const THROW: i32 = 64 * METRE / 30;

pub(super) struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 16
    }

    /// A number from 0 to under `n`.
    pub fn to(&mut self, n: i32) -> i32 {
        i32::try_from(self.next() % u64::try_from(n).expect("a positive bound")).expect("under the bound")
    }
}

/// How many times the suite's cases a run by hand asks for, and its seed in the place of the suite's.
#[allow(clippy::disallowed_methods, reason = "a longer run by hand picks its cases")]
fn by_hand(name: &str, otherwise: u64) -> u64 {
    std::env::var(name).ok().map_or(otherwise, |v| v.parse().expect("a number"))
}

pub(super) fn scale() -> i32 {
    i32::try_from(by_hand("MORK_FACET_SCALE", 1)).expect("a small factor")
}

pub(super) fn seed(suite: u64) -> u64 {
    by_hand("MORK_FACET_SEED", suite)
}

/// Every kind the base set has, by its box.
fn boxes() -> Vec<BodyBox> {
    let kinds = &base_shared().actors.kinds;
    let boxes: Vec<BodyBox> =
        kinds.values().map(|kind| BodyBox::new(kind.habitus.radius, kind.habitus.height)).collect();
    assert!(boxes.len() >= 4, "the player and the monsters: {boxes:?}");
    boxes
}

/// A store of the chunks from `from` to under `to`, with the depth at a corner, in voxels, as `depth` says of its place
/// in voxels.
pub(super) fn ground_of(from: [i32; 3], to: [i32; 3], depth: impl Fn([f64; 3]) -> f64) -> Store {
    let count = (0..3).map(|i| to[i] - from[i]).product::<i32>();
    let mut store = Store::new(usize::try_from(count).expect("a few chunks"));
    let cell = i32::try_from(CELL_VOXELS).expect("a few voxels");
    for y in from[1]..to[1] {
        for z in from[2]..to[2] {
            for x in from[0]..to[0] {
                let at = ChunkPos::new(x, y, z);
                #[allow(clippy::cast_possible_truncation, reason = "clamped to an i16")]
                let node = |n: [i32; 3]| {
                    let d = depth(n.map(|c| f64::from(c * cell)));
                    (d * 256.0).floor().clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16
                };
                store.insert(at, chunk_of(at, node));
            }
        }
    }
    store
}

/// Open ground two chunks each way from the origin.
pub(super) fn open_air() -> Store {
    ground_of([-1; 3], [3; 3], |_| -4.0)
}

/// Gathers what a box takes that goes `by` along `axis`, from chunk (0, 0, 0).
fn gathered(ground: &Store, body: &Aabb, axis: Axis, by: i32) -> Cells {
    let mut bounds = *body;
    let a = axis as usize;
    bounds.low[a] += by.min(0);
    bounds.high[a] += by.max(0);
    let mut cells = Cells::new(LIMIT);
    let held = cells.gather(ground, ChunkPos::new(0, 0, 0), &bounds).expect("a box of a few cells");
    assert_eq!(held, Gathered::Whole, "{bounds:?}");
    cells
}

/// Sweeps and says where the box is then, which is clear.
fn swept(ground: &Store, body: &Aabb, axis: Axis, by: i32) -> (Aabb, Sweep) {
    let cells = gathered(ground, body, axis, by);
    let sweep = cells.sweep(body, axis, by);
    let moved = body.moved(axis, sweep.moved);
    assert!(!cells.overlaps(&moved), "clear after {sweep:?} of {body:?}");
    (moved, sweep)
}

/// Whether the place, in units from chunk (0, 0, 0), is in the solid, by the words of the module's own rule and
/// without its arithmetic.
fn solid_at(ground: &Store, p: [i32; 3]) -> bool {
    let chunk = p.map(|c| c.div_euclid(CHUNK_UNITS));
    let held = ground.chunk(ChunkPos::new(chunk[0], chunk[1], chunk[2])).expect("asked where the ground is held");
    let within = p.map(|c| c.rem_euclid(CHUNK_UNITS));
    let number = |[x, y, z]: [i32; 3], side: i32| usize::try_from(x + side * (z + side * y)).expect("within");
    let cell = number(within.map(|c| c / CELL), 4);
    let in_cell = within.map(|c| c % CELL);
    let bit = number(in_cell.map(|c| c / VOXEL), 4);
    match held.mark(within.map(|c| usize::try_from(c / VOXEL).expect("within"))) {
        Some(Mark::Shaped(shape)) => return in_shape(shape, within.map(|c| c % VOXEL)),
        Some(Mark::Whole) => return true,
        _ => {}
    }
    if held.dug[cell] >> bit & 1 != 0 {
        return false;
    }
    // The depth: from the low corner towards the high one along the axes, the greatest coordinate's first.
    let depths = held.cell(cell).map(i64::from);
    let mut order = [0, 1, 2];
    order.sort_by_key(|&i| std::cmp::Reverse(in_cell[i]));
    let (mut corner, mut depth) = (0, depths[0] * i64::from(CELL));
    for i in order {
        let next = corner | 1 << i;
        depth += (depths[next] - depths[corner]) * i64::from(in_cell[i]);
        corner = next;
    }
    depth > 0
}

/// Whether a place, in units from its voxel's low corner, is in the shape.
fn in_shape(shape: SolidShape, p: [i32; 3]) -> bool {
    let toward = |way: Facing| match way.turns() {
        0 => p[2],
        1 => p[0],
        2 => VOXEL - p[2],
        _ => VOXEL - p[0],
    };
    let sixteenths = |n: i32| n * (VOXEL / 16);
    match shape {
        SolidShape::Slant(uphill) => p[1] < toward(uphill),
        SolidShape::Panel(backing) => toward(backing) > sixteenths(14),
        SolidShape::Post => [p[0], p[2]].iter().all(|&c| sixteenths(5) < c && c < sixteenths(11)),
    }
}

/// Ground of random depths: roofs, pinches and pockets everywhere, with cubes and holes strewn in it.
fn foam(seed: u64) -> Store {
    foam_of(seed, || true)
}

/// The foam with one chunk in seven not held.
fn holed(seed: u64) -> Store {
    let mut r = Rng(seed.rotate_left(33) | 1);
    foam_of(seed, move || r.to(7) != 0)
}

/// The foam's chunks that `held` says yes to, asked once a chunk.
fn foam_of(seed: u64, mut held: impl FnMut() -> bool) -> Store {
    let mix = |p: [i32; 3]| {
        p.iter().fold(seed ^ 0x9e37_79b9_7f4a_7c15, |h, &v| {
            let h = (h ^ u64::from(v.cast_unsigned())).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            h ^ (h >> 31)
        })
    };
    let mut store = Store::new(64);
    for y in 0..4 {
        for z in 0..4 {
            for x in 0..4 {
                let at = ChunkPos::new(x, y, z);
                if held() {
                    store.insert(at, chunk_of(at, |n| i16::try_from(mix(n) % 1536).expect("small") - 1000));
                }
            }
        }
    }
    let mut r = Rng(seed | 1);
    // One voxel in twenty marked.
    for _ in 0..4 * 4 * 4 * CHUNK * CHUNK * CHUNK / 20 {
        let voxel = [0; 3].map(|_| r.to(4 * CHUNK));
        store.set_mark(voxel, Some(if r.to(2) == 0 { Mark::Nothing } else { Mark::Whole }));
    }
    store
}

/// The foam with rooms dug into it, of 2 to 6 voxels a side, where natural ground is met from the side it was cut.
pub(super) fn warren(seed: u64) -> Store {
    let mut store = foam(seed);
    let mut r = Rng(seed.rotate_left(17) | 1);
    for _ in 0..600 {
        let low = [0; 3].map(|_| r.to(4 * CHUNK));
        let size = [0; 3].map(|_| 2 + r.to(5));
        for x in 0..size[0] {
            for y in 0..size[1] {
                for z in 0..size[2] {
                    store.set_mark([low[0] + x, low[1] + y, low[2] + z], Some(Mark::Nothing));
                }
            }
        }
    }
    store
}

/// The warren with shapes among its marks: one in five voxels, some of them side by side as roofs' are.
pub(super) fn thicket(seed: u64) -> Store {
    let mut store = warren(seed);
    let shapes: Vec<SolidShape> = SolidShape::all().collect();
    let mut r = Rng(seed.rotate_left(9) | 1);
    for _ in 0..4 * 4 * 4 * CHUNK * CHUNK * CHUNK / 10 {
        let voxel = [0; 3].map(|_| r.to(4 * CHUNK));
        let mark = Mark::Shaped(shapes[usize::try_from(r.to(9)).expect("a few")]);
        store.set_mark(voxel, Some(mark));
        store.set_mark([voxel[0] + 1, voxel[1], voxel[2]], Some(mark));
    }
    store
}

/// What random sweeps did, so that a run can say that it tried what it claims to.
#[derive(Debug, Default)]
struct Tried {
    sweeps: u32,
    met: u32,
    across_a_border: u32,
    cube: u32,
    cut: u32,
    facet: u32,
}

/// Chains of random sweeps from random clear places in the space from `low` to `high`, in units.
fn roam(ground: &Store, body: BodyBox, low: [i32; 3], high: [i32; 3], chains: i32, r: &mut Rng, tried: &mut Tried) {
    let mut started = 0;
    while started < chains {
        let feet = std::array::from_fn(|i| low[i] + r.to(high[i] - low[i]));
        let mut at = body.at(feet);
        if (0..3).any(|i| at.low[i] < low[i] || at.high[i] > high[i]) || gathered(ground, &at, Axis::X, 0).overlaps(&at)
        {
            continue;
        }
        started += 1;
        // Half of the chains start on the ground under the place.
        if r.to(2) == 0 {
            let fall = (METRE * 6).min(at.low[1] - low[1]);
            if fall > 0 {
                at = swept(ground, &at, Axis::Y, -fall).0;
            }
        }
        for _ in 0..48 {
            let axis = [Axis::X, Axis::Y, Axis::Y, Axis::Z][usize::try_from(r.to(4)).expect("a few")];
            let far = match r.to(8) {
                0 => 1 + r.to(THROW),
                1 => 1 + r.to(64),
                _ => 1 + r.to(METRE / 4),
            };
            // Downwards more often than up, so that bodies lie on the ground and press on it.
            let by = if r.to(if axis == Axis::Y { 4 } else { 2 }) == 0 { far } else { -far };
            let a = axis as usize;
            let (min, max) = (at.low[a] + by.min(0), at.high[a] + by.max(0));
            if min < low[a] || max > high[a] {
                continue;
            }
            let cells = gathered(ground, &at, axis, by);
            let sweep = cells.sweep(&at, axis, by);
            let next = at.moved(axis, sweep.moved);
            let said = || format!("{at:?} {axis:?} by {by}: {sweep:?}");
            assert!(!cells.overlaps(&next), "clear after, {}", said());
            for _ in 0..4 {
                // Half of the places near the side that led.
                let mut p: [i32; 3] = std::array::from_fn(|i| next.low[i] + 1 + r.to(next.high[i] - next.low[i] - 1));
                if r.to(2) == 0 {
                    let depth = 1 + r.to(64);
                    p[a] = if by > 0 { next.high[a] - depth } else { next.low[a] + depth };
                }
                assert!(!solid_at(ground, p), "{p:?} is in the ground, {}", said());
            }
            assert_eq!(sweep.met.is_none(), sweep.moved == by, "{}", said());
            if let Some(face) = sweep.met {
                tried.met += 1;
                match face {
                    Face::Cube(_) => tried.cube += 1,
                    Face::Cut => tried.cut += 1,
                    Face::Facet(_) => tried.facet += 1,
                    Face::PlantSide(_, _) | Face::PlantTop => {
                        panic!("unexpected plant face on bare ground, {}", said())
                    }
                    Face::Unread => panic!("read past what was gathered, {}", said()),
                }
                let further = next.moved(axis, by.signum());
                assert!(cells.overlaps(&further), "stopped short, {}", said());
            }
            tried.sweeps += 1;
            let (first, last) = (min.div_euclid(CHUNK_UNITS), (max - 1).div_euclid(CHUNK_UNITS));
            tried.across_a_border += u32::from(first != last);
            at = next;
        }
    }
}

/// The part of a patch that bodies roam: a margin in from its sides, from the chunk under it to the one over it.
fn inside(patch: &Patch) -> ([i32; 3], [i32; 3]) {
    let [x, y, z] = patch.origin;
    let low = [x + 4, y - 4, z + 4].map(|c| c * VOXEL);
    let high = [x + patches::WIDTH - 4, y + patch.height + 8, z + patches::WIDTH - 4].map(|c| c * VOXEL);
    (low, high)
}

/// The overlap and the sweep as plainly as they can be said, for the module's to answer as: every piece of the region
/// asked about, each contact sought by halves, the greatest depth by trying every place it can lie at. It shares no
/// arithmetic with what it checks. Of faces alike met at one distance the first is told, in the order of the cells (x
/// fastest, then y, then z), of the voxels in one (in the same order), and of the tetrahedra.
mod plain {
    use super::*;

    /// The axes of each tetrahedron, from the one its places lie furthest along to the one they lie least along.
    const ORDERS: [[usize; 3]; 6] = [[0, 1, 2], [0, 2, 1], [2, 0, 1], [1, 0, 2], [1, 2, 0], [2, 1, 0]];

    /// Something solid that shares volume with the region asked about, from chunk (0, 0, 0).
    enum Piece {
        Block(Face),
        Shape(SolidShape),
        /// The ground of the cell at `base`, cut to the box `of`.
        Ground {
            base: [i32; 3],
            nodes: [i64; 8],
        },
    }

    fn cells_of(bounds: &Aabb) -> Aabb {
        Aabb {
            low: bounds.low.map(|c| c.div_euclid(CELL) * CELL),
            high: bounds.high.map(|c| ((c - 1).div_euclid(CELL) + 1) * CELL),
        }
    }

    fn shared(a: &Aabb, b: &Aabb) -> Option<Aabb> {
        let out = Aabb {
            low: std::array::from_fn(|i| a.low[i].max(b.low[i])),
            high: std::array::from_fn(|i| a.high[i].min(b.high[i])),
        };
        (0..3).all(|i| out.low[i] < out.high[i]).then_some(out)
    }

    fn pieces(ground: &Store, region: &Aabb) -> Vec<(Piece, Aabb)> {
        let mut out = Vec::new();
        if (0..3).any(|i| region.high[i] <= region.low[i]) {
            return out;
        }
        let cells = cells_of(region);
        let cube = |low: [i32; 3], edge: i32| Aabb { low, high: low.map(|c| c + edge) };
        for z in (cells.low[2]..cells.high[2]).step_by(CELL as usize) {
            for y in (cells.low[1]..cells.high[1]).step_by(CELL as usize) {
                for x in (cells.low[0]..cells.high[0]).step_by(CELL as usize) {
                    let base = [x, y, z];
                    let chunk = base.map(|c| c.div_euclid(CHUNK_UNITS));
                    let Some(held) = ground.chunk(ChunkPos::new(chunk[0], chunk[1], chunk[2])) else {
                        out.push((Piece::Block(Face::Unread), cube(base, CELL)));
                        continue;
                    };
                    let [i, j, k] = base.map(|c| c.rem_euclid(CHUNK_UNITS) / CELL);
                    let cell = usize::try_from(i + 4 * (k + 4 * j)).expect("within");
                    let nodes = held.cell(cell).map(i64::from);
                    let solid = nodes.iter().all(|&d| d > 0);
                    if held.dug[cell] | held.whole[cell] == 0 {
                        let piece = if solid { Piece::Block(Face::Cut) } else { Piece::Ground { base, nodes } };
                        out.push((piece, cube(base, CELL)));
                        continue;
                    }
                    for k in 0..4 {
                        for j in 0..4 {
                            for i in 0..4 {
                                let at = cube([x + i * VOXEL, y + j * VOXEL, z + k * VOXEL], VOXEL);
                                let bit = i + 4 * (k + 4 * j);
                                let within = [i, j, k].map(|c| usize::try_from(c).expect("within"));
                                let of_chunk = std::array::from_fn(|a| {
                                    within[a]
                                        + usize::try_from(base[a].rem_euclid(CHUNK_UNITS) / VOXEL).expect("within")
                                });
                                if shared(&at, region).is_none() {
                                } else if let Some(Mark::Shaped(shape)) = held.mark(of_chunk) {
                                    out.push((Piece::Shape(shape), at));
                                } else if held.whole[cell] >> bit & 1 != 0 {
                                    let voxel = at.low.map(|c| c / VOXEL);
                                    out.push((Piece::Block(Face::Cube(voxel)), at));
                                } else if held.dug[cell] >> bit & 1 == 0 {
                                    let piece =
                                        if solid { Piece::Block(Face::Cut) } else { Piece::Ground { base, nodes } };
                                    out.push((piece, at));
                                }
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// Whether the shape in the voxel `of` shares volume with `region`: a slant if the corner of the shared box that is
    /// deepest under its slope is under it, a board if the box is on neither side of it.
    fn in_shape(shape: SolidShape, of: &Aabb, region: &Aabb) -> bool {
        let Some(part) = shared(of, region) else { return false };
        let corners = [0, 1, 2, 3].map(|n| [n & 1, n >> 1].map(|side| side == 1));
        if let SolidShape::Slant(uphill) = shape {
            return corners.iter().any(|&[x, z]| {
                let at = [if x { part.high[0] } else { part.low[0] }, 0, if z { part.high[2] } else { part.low[2] }];
                let along = match uphill.turns() {
                    0 => at[2] - of.low[2],
                    1 => at[0] - of.low[0],
                    2 => of.high[2] - at[2],
                    _ => of.high[0] - at[0],
                };
                along > part.low[1] - of.low[1]
            });
        }
        let sixteenth = VOXEL / 16;
        let (mut low, mut high) = (of.low, of.high);
        match shape {
            SolidShape::Panel(way) if way.turns() == 0 => low[2] = high[2] - 2 * sixteenth,
            SolidShape::Panel(way) if way.turns() == 1 => low[0] = high[0] - 2 * sixteenth,
            SolidShape::Panel(way) if way.turns() == 2 => high[2] = low[2] + 2 * sixteenth,
            SolidShape::Panel(_) => high[0] = low[0] + 2 * sixteenth,
            _ => {
                for i in [0, 2] {
                    (low[i], high[i]) = (of.low[i] + 5 * sixteenth, of.low[i] + 11 * sixteenth);
                }
            }
        }
        shared(&Aabb { low, high }, region).is_some()
    }

    /// The face a way along `axis` meets of a shape: a slant's slope from above and from its foot, else a side.
    fn face_of(shape: SolidShape, axis: Axis, up: bool, voxel: [i32; 3]) -> Face {
        let SolidShape::Slant(uphill) = shape else { return Face::Cube(voxel) };
        let (way, slope) = match uphill.turns() {
            0 => ((Axis::Z, true), [0, -1024, 1024]),
            1 => ((Axis::X, true), [1024, -1024, 0]),
            2 => ((Axis::Z, false), [0, -1024, -1024]),
            _ => ((Axis::X, false), [-1024, -1024, 0]),
        };
        if (axis, up) == way || (axis, up) == (Axis::Y, false) { Face::Facet(slope) } else { Face::Cube(voxel) }
    }

    /// The longest way under `length` before `reaches`, which stays true once it is, or 0.
    fn halved(length: i32, reaches: impl Fn(i32) -> bool) -> i32 {
        let (mut clear, mut hit) = (0, length);
        while hit - clear > 1 {
            let middle = clear + (hit - clear) / 2;
            if reaches(middle) {
                hit = middle;
            } else {
                clear = middle;
            }
        }
        clear
    }

    /// How the depth grows along x, y and z in a tetrahedron, in depth a cell's edge.
    fn grows(nodes: &[i64; 8], [a, b, c]: [usize; 3]) -> [i64; 3] {
        let mut out = [0; 3];
        out[a] = nodes[1 << a] - nodes[0];
        out[b] = nodes[(1 << a) | (1 << b)] - nodes[1 << a];
        out[c] = nodes[7] - nodes[(1 << a) | (1 << b)];
        out
    }

    /// Whether the depth is above zero somewhere on the part of `clip`, in the cell at `base`, that the tetrahedron
    /// holds: the greatest of a plane over such a part is at a place whose coordinates are all among the box's bounds.
    fn fills(nodes: &[i64; 8], base: [i32; 3], order: [usize; 3], clip: &Aabb) -> bool {
        // A plane is nowhere higher than at its nodes, and open cells are most of what is asked.
        if nodes.iter().all(|&d| d <= 0) {
            return false;
        }
        let low: [i32; 3] = std::array::from_fn(|i| clip.low[i] - base[i]);
        let high: [i32; 3] = std::array::from_fn(|i| clip.high[i] - base[i]);
        let bounds = [low[0], low[1], low[2], high[0], high[1], high[2]];
        let grows = grows(nodes, order);
        let along = |i: usize| bounds.into_iter().filter(move |&c| low[i] <= c && c <= high[i]);
        along(0).any(|x| {
            along(1).any(|y| {
                along(2).any(|z| {
                    let p = [x, y, z];
                    let [a, b, c] = order;
                    let depth = (0..3).fold(nodes[0] * i64::from(CELL), |sum, i| sum + grows[i] * i64::from(p[i]));
                    p[a] >= p[b] && p[b] >= p[c] && depth > 0
                })
            })
        })
    }

    /// Whether that part has a volume: only then is there a place a quarter of a unit or more inside every side, with
    /// its coordinates apart in the tetrahedron's order. The lowest such place is tried.
    fn roomy(base: [i32; 3], [a, b, c]: [usize; 3], clip: &Aabb) -> bool {
        let quarters = |of: i32, i: usize| 4 * i64::from(of - base[i]);
        let mut under = i64::MIN;
        [c, b, a].into_iter().all(|i| {
            under = quarters(clip.low[i], i).max(under) + 1;
            under < quarters(clip.high[i], i)
        })
    }

    fn rank(face: Face) -> u8 {
        match face {
            Face::Cube(_) => 5,
            Face::Cut | Face::PlantTop => 4,
            Face::Facet([x, y, z]) => {
                let square = |c: i32| i64::from(c) * i64::from(c);
                if y < 0 && (square(x) + square(z)) * 65536 <= i64::from(SQUARED_TANGENT) * square(y) {
                    3
                } else if y < 0 {
                    2
                } else {
                    1
                }
            }
            Face::PlantSide(_, _) => 1,
            Face::Unread => 0,
        }
    }

    pub(super) fn overlaps(ground: &Store, bounds: &Aabb, body: &Aabb) -> bool {
        let extent = cells_of(bounds);
        (0..3).any(|i| body.low[i] < extent.low[i] || body.high[i] > extent.high[i])
            || pieces(ground, body).iter().any(|(piece, of)| match *piece {
                Piece::Block(_) => true,
                Piece::Shape(shape) => in_shape(shape, of, body),
                Piece::Ground { base, nodes } => {
                    let clip = shared(of, body).expect("a piece shares volume with the region");
                    ORDERS.iter().any(|&order| fills(&nodes, base, order, &clip))
                }
            })
    }

    /// The answer, and whether another face alike was met at the same distance.
    pub(super) fn sweep(ground: &Store, bounds: &Aabb, body: &Aabb, axis: Axis, by: i32) -> (Sweep, bool) {
        let a = axis as usize;
        let (up, want) = (by > 0, by.saturating_abs());
        if want == 0 {
            return (Sweep { moved: 0, met: None }, false);
        }
        let extent = cells_of(bounds);
        let face = if up { body.high[a] } else { body.low[a] };
        let across = (0..3).all(|i| i == a || (body.low[i] >= extent.low[i] && body.high[i] <= extent.high[i]));
        let room = if !across || face < extent.low[a] || face > extent.high[a] {
            0
        } else if up {
            extent.high[a] - face
        } else {
            face - extent.low[a]
        };
        let (mut distance, mut met, mut tied) = (want, None::<Face>, false);
        let mut take = |at: i32, face: Face| {
            let better = met.map(rank).is_none_or(|other| rank(face) > other);
            if at < distance || (at == distance && better) {
                tied = false;
                (distance, met) = (at, Some(face));
            } else if at == distance && met.is_some_and(|other| rank(other) == rank(face) && other != face) {
                tied = true;
            }
        };
        if room < want {
            take(room, Face::Unread);
        }
        let length = want.min(room);
        // What the box has entered when it has gone `gone`.
        let entered = |gone: i32| {
            let mut part = *body;
            (part.low[a], part.high[a]) = if up { (face, face + gone) } else { (face - gone, face) };
            part
        };
        let slab = entered(length);
        for (piece, of) in pieces(ground, &slab) {
            match piece {
                Piece::Block(face_of) => {
                    let at = if up { of.low[a] - face } else { face - of.high[a] }.max(0);
                    if at < want {
                        take(at, face_of);
                    }
                }
                Piece::Shape(shape) => {
                    let reaches = |gone: i32| in_shape(shape, &of, &entered(gone));
                    if reaches(length) {
                        take(halved(length, reaches), face_of(shape, axis, up, of.low.map(|c| c / VOXEL)));
                    }
                }
                Piece::Ground { base, nodes } => {
                    for order in ORDERS {
                        // Only what shares a volume with the ground's side of the tetrahedron is told its plane.
                        let reaches = |gone: i32| {
                            shared(&of, &entered(gone))
                                .is_some_and(|part| fills(&nodes, base, order, &part) && roomy(base, order, &part))
                        };
                        if !reaches(length) {
                            continue;
                        }
                        let clear = halved(length, reaches);
                        // In the side of the voxel or the cell, with ground right there, it is a cut.
                        let side = if up { of.low[a] } else { of.high[a] };
                        let cut = (if up { face + clear } else { face - clear }) == side && {
                            let mut at_side = shared(&of, &slab).expect("a piece shares volume with the region");
                            (at_side.low[a], at_side.high[a]) = (side, side);
                            fills(&nodes, base, order, &at_side)
                        };
                        let grows = grows(&nodes, order).map(|g| i32::try_from(g).expect("a difference of depths"));
                        take(clear, if cut { Face::Cut } else { Face::Facet(grows) });
                    }
                }
            }
        }
        (Sweep { moved: if up { distance } else { -distance }, met }, tied)
    }
}

/// What the comparisons with the plain answers tried.
#[derive(Debug, Default)]
struct Compared {
    sweeps: u32,
    met: u32,
    tied: u32,
    unread: u32,
    across_a_border: u32,
}

/// Chains of sweeps from random places of the space from `low` to `high`, in the ground or out of it, each answered as
/// the plain sweep answers. The short ways are those a walk makes.
fn compare(ground: &Store, body: BodyBox, low: [i32; 3], high: [i32; 3], chains: i32, r: &mut Rng, t: &mut Compared) {
    // Gathered into again and again, as a body's steps do, so that nothing of an earlier gathering may linger.
    let mut cells = Cells::new(LIMIT);
    for _ in 0..chains {
        let feet = std::array::from_fn(|i| low[i] + r.to(high[i] - low[i]));
        let mut at = body.at(feet);
        // Most chains start at rest on what is under the place.
        if r.to(4) != 0 {
            let mut bounds = at;
            bounds.low[1] -= 6 * METRE;
            cells.gather(ground, ChunkPos::new(0, 0, 0), &bounds).expect("a fall of a few cells");
            at = at.moved(Axis::Y, cells.sweep(&at, Axis::Y, -6 * METRE).moved);
        }
        for _ in 0..24 {
            let axis = [Axis::X, Axis::Y, Axis::Y, Axis::Z][usize::try_from(r.to(4)).expect("a few")];
            let far = match r.to(8) {
                0 => 1 + r.to(THROW),
                1 => 1 + r.to(64),
                2 => 1,
                3 => 1 + r.to(METRE / 4),
                _ if axis == Axis::Y => METRE / 16,
                _ => METRE / 10,
            };
            let by = if r.to(if axis == Axis::Y { 4 } else { 2 }) == 0 { far } else { -far };
            let a = axis as usize;
            // Mostly what the sweep takes; else a walker's reach about the feet, or less than the sweep asks for.
            let mut bounds = at;
            match r.to(8) {
                0 => {
                    let cell =
                        [at.low[0] + body.radius, at.low[1], at.low[2] + body.radius].map(|c| c.div_euclid(CELL));
                    bounds.low = [cell[0] - 1, cell[1] - 2, cell[2] - 1].map(|c| c * CELL);
                    bounds.high = [cell[0] + 2, cell[1] + 3, cell[2] + 2].map(|c| c * CELL);
                }
                1 => {}
                _ => {
                    bounds.low[a] += by.min(0);
                    bounds.high[a] += by.max(0);
                }
            }
            cells.gather(ground, ChunkPos::new(0, 0, 0), &bounds).expect("a box of a few cells");
            let found = cells.sweep(&at, axis, by);
            let (answer, tied) = plain::sweep(ground, &bounds, &at, axis, by);
            let said = || format!("{at:?} {axis:?} by {by}, gathered {bounds:?}");
            assert_eq!(found, answer, "{}", said());
            let next = at.moved(axis, found.moved);
            for probe in [next, next.moved(axis, by.signum()), at] {
                assert_eq!(cells.overlaps(&probe), plain::overlaps(ground, &bounds, &probe), "{probe:?}: {}", said());
            }
            t.sweeps += 1;
            t.met += u32::from(found.met.is_some());
            t.tied += u32::from(tied);
            t.unread += u32::from(found.met == Some(Face::Unread));
            let (min, max) = (at.low[a] + by.min(0), at.high[a] + by.max(0));
            t.across_a_border += u32::from(min.div_euclid(CHUNK_UNITS) != (max - 1).div_euclid(CHUNK_UNITS));
            if (0..3).all(|i| next.low[i] >= low[i] && next.high[i] <= high[i]) {
                at = next;
            }
        }
    }
}

#[test]
fn the_sweep_and_the_overlap_answer_as_the_plain_ones() {
    let seed = seed(23);
    let mut r = Rng(seed);
    let mut tried = Compared::default();
    let chains = 24 * scale();
    let foam_space = ([VOXEL; 3], [(4 * CHUNK - 1) * VOXEL; 3]);
    let grounds: Vec<(Store, [i32; 3], [i32; 3])> = [ROUGH, CALM]
        .iter()
        .flat_map(|patch| {
            let (low, high) = inside(patch);
            [false, true].map(|strewn| (patch.store(strewn), low, high))
        })
        .chain(
            [foam(seed), warren(seed), holed(seed), thicket(seed)].map(|ground| (ground, foam_space.0, foam_space.1)),
        )
        .collect();
    for body in boxes() {
        for (ground, low, high) in &grounds {
            compare(ground, body, *low, *high, chains, &mut r, &mut tried);
        }
    }
    println!("seed {seed}: {tried:?}");
    let share = tried.sweeps / 100;
    assert!(tried.met > share * 10 && tried.across_a_border > share * 3, "{tried:?}");
    assert!(tried.tied > share / 5 && tried.unread > share, "{tried:?}");
}

#[test]
fn a_box_is_clear_after_every_random_sweep() {
    let seed = seed(11);
    let mut r = Rng(seed);
    let mut tried = Tried::default();
    let chains = 40 * scale();
    let grounds: Vec<(Store, [i32; 3], [i32; 3])> = [ROUGH, CALM]
        .iter()
        .flat_map(|patch| {
            let (low, high) = inside(patch);
            [false, true].map(|strewn| (patch.store(strewn), low, high))
        })
        .chain(
            [foam(seed), warren(seed), thicket(seed)].map(|ground| (ground, [VOXEL; 3], [(4 * CHUNK - 1) * VOXEL; 3])),
        )
        .collect();
    for body in boxes() {
        for (ground, low, high) in &grounds {
            roam(ground, body, *low, *high, chains, &mut r, &mut tried);
        }
    }
    println!("seed {seed}: {tried:?}");
    // So that the run tried what it claims to.
    let share = tried.sweeps / 100;
    assert!(tried.met > share * 10 && tried.across_a_border > share * 5, "{tried:?}");
    assert!(tried.cube > share && tried.cut > share / 5 && tried.facet > share * 5, "{tried:?}");
}

#[test]
fn a_throw_at_a_thin_wall_ends_on_the_near_side() {
    // A wall one voxel thick: of marked voxels, last in a chunk, first in the next, and amid one; and of the ground
    // itself, round the corners on a chunk's border.
    let marked = |x: i32| {
        let mut ground = open_air();
        for y in 0..CHUNK {
            for z in 0..CHUNK {
                ground.set_mark([x, y, z], Some(Mark::Whole));
            }
        }
        (ground, x * VOXEL, (x + 1) * VOXEL)
    };
    let natural = || {
        // Nodes every four voxels: 1 at x = 16 and -7 on both sides leave a voxel of ground about it.
        let ground = ground_of([-1; 3], [3; 3], |p| 1.0 - (p[0] - 16.0).abs() * 2.0);
        (ground, 16 * VOXEL - VOXEL / 2, 16 * VOXEL + VOXEL / 2)
    };
    for (ground, near, far) in [marked(15), marked(16), marked(24), natural()] {
        for body in boxes() {
            for toward in [1, -1] {
                let gap = METRE / 4;
                let face = if toward > 0 { near - gap } else { far + gap };
                let at = body.at([face - toward * body.radius, 4 * VOXEL, 4 * VOXEL + 1]);
                let end = at.moved(Axis::X, toward * THROW);
                let cells = gathered(&ground, &at, Axis::X, toward * THROW);
                assert!(!cells.overlaps(&end), "the throw ends wholly past the wall: {end:?}");
                let (stopped, sweep) = swept(&ground, &at, Axis::X, toward * THROW);
                assert_eq!(sweep.moved, toward * gap, "{body:?} toward {toward} at {near}: {sweep:?}");
                assert_eq!(if toward > 0 { stopped.high[0] } else { stopped.low[0] }, face + toward * gap);
            }
        }
    }
}

#[test]
fn a_fall_past_a_hanging_voxel_ends_on_it() {
    // Amid a chunk, and on the corner where eight meet.
    for voxel in [[5, 5, 5], [16, 16, 16]] {
        let mut ground = open_air();
        ground.set_mark(voxel, Some(Mark::Whole));
        let body = BodyBox::new(0.3, 1.8);
        let top = (voxel[1] + 1) * VOXEL;
        let gap = METRE / 10;
        let at = body.at([voxel[0] * VOXEL, top + gap, voxel[2] * VOXEL]);
        let under = at.moved(Axis::Y, -3 * METRE);
        assert!(under.high[1] < voxel[1] * VOXEL, "the fall ends wholly under the voxel");
        assert!(!gathered(&ground, &at, Axis::Y, -3 * METRE).overlaps(&under));
        let (stopped, sweep) = swept(&ground, &at, Axis::Y, -3 * METRE);
        assert_eq!((stopped.low[1], sweep.met), (top, Some(Face::Cube(voxel))));
    }
}

#[test]
fn a_dug_rooms_floor_is_a_cut_whatever_the_depth_does_behind_it() {
    // A room of 3 by 5 by 3 voxels, its floor at `floor`, its middle along x at `middle`.
    type Field = fn(f64, f64) -> f64;
    let fields: [(&str, Field); 4] = [
        ("solid", |_, _| 100.0),
        ("steep", |x, y| x * 2.7475 - y + 1.0),
        ("upright", |x, _| x + 1.0),
        ("facing down", |x, y| y + x * 0.8 + 1.0),
    ];
    for (name, field) in fields {
        for [low_x, floor, low_z] in [[5, 8, 5], [15, 16, 15], [15, 8, 3], [3, 16, 3]] {
            let middle = f64::from(low_x) + 1.5;
            let mut ground = ground_of([-1; 3], [3; 3], |p| field(p[0] - middle, p[1] - f64::from(floor)));
            for x in low_x..low_x + 3 {
                for y in floor..floor + 5 {
                    for z in low_z..low_z + 3 {
                        ground.set_mark([x, y, z], Some(Mark::Nothing));
                    }
                }
            }
            let body = BodyBox::new(0.3, 1.8);
            let lift = METRE / 5;
            let feet = [low_x * VOXEL + 3 * VOXEL / 2, floor * VOXEL + lift, low_z * VOXEL + 3 * VOXEL / 2];
            let (on, sweep) = swept(&ground, &body.at(feet), Axis::Y, -METRE);
            let said = format!("{name}, floor {floor} from x {low_x}: {sweep:?}");
            assert_eq!((on.low[1], sweep.met), (floor * VOXEL, Some(Face::Cut)), "{said}");
            if name == "solid" {
                let (by_wall, sweep) = swept(&ground, &on, Axis::X, METRE);
                assert_eq!((by_wall.high[0], sweep.met), ((low_x + 3) * VOXEL, Some(Face::Cut)), "{said}");
            }
        }
    }
}

#[test]
fn a_depth_of_zero_is_open_to_marks_and_bodies_alike() {
    let body = BodyBox::new(0.35, 1.8);
    // A plane of the ground at a voxel's middle or face, on each side of a chunk's border, lying and standing. Solid is
    // what is under it, or before it along x.
    for halves in [29, 31, 32, 33] {
        let plane = f64::from(halves) / 2.0;
        let edge = halves * VOXEL / 2;
        for axis in [Axis::Y, Axis::X] {
            let a = axis as usize;
            let ground = ground_of([-1; 3], [3; 3], |p| plane - p[a]);
            for voxel in 12..20_i32 {
                for across in [3, 15, 16] {
                    let mut at: [i32; 3] = [across; 3];
                    at[a] = voxel;
                    let [x, y, z] = at.map(|c| c.div_euclid(CHUNK));
                    let chunk = ground.chunk(ChunkPos::new(x, y, z)).expect("held");
                    let within = at.map(|c| usize::try_from(c.rem_euclid(CHUNK)).expect("within"));
                    assert_eq!(chunk.filled(within), 2 * voxel + 1 < halves, "{axis:?} voxel {voxel} of {halves}/2");
                }
            }
            for side in [15 * VOXEL + VOXEL / 2, CHUNK_UNITS] {
                let mut feet = [side; 3];
                // The box's face that is turned to the ground is its low one, on the plane.
                feet[a] = edge + if a == 1 { 0 } else { body.radius };
                let touching = body.at(feet);
                let cells = gathered(&ground, &touching, axis, -1);
                assert!(!cells.overlaps(&touching), "touching is clear: {axis:?} {halves}/2");
                assert!(cells.overlaps(&touching.moved(axis, -1)), "a unit further is not");
                let (on, sweep) = swept(&ground, &touching.moved(axis, METRE / 3), axis, -METRE);
                assert_eq!((on, sweep.met.is_some()), (touching, true), "{axis:?} {halves}/2");
            }
        }
    }
}

#[test]
fn of_faces_met_at_one_distance_the_one_that_bears_best_is_told() {
    // Level natural ground at voxel 16, with a voxel of it under part of the box made whole, or dug away with the one
    // under it left.
    let body = BodyBox::new(0.3, 1.8);
    let top = CHUNK_UNITS;
    let at = body.at([8 * VOXEL, top + METRE / 8, 8 * VOXEL]);
    let level = || ground_of([-1; 3], [3; 3], |p| 16.0 - p[1]);
    let (_, sweep) = swept(&level(), &at, Axis::Y, -METRE);
    assert!(matches!(sweep.met, Some(Face::Facet([_, y, _])) if y < 0), "{sweep:?}");
    let mut with_cube = level();
    with_cube.set_mark([8, 15, 8], Some(Mark::Whole));
    let (on, sweep) = swept(&with_cube, &at, Axis::Y, -METRE);
    assert_eq!((on.low[1], sweep.met), (top, Some(Face::Cube([8, 15, 8]))));
}

#[test]
fn a_box_already_in_the_ground_leaves_it_and_goes_no_deeper() {
    // As ground made whole about somebody's feet leaves them: a quarter of a metre in.
    let body = BodyBox::new(0.3, 1.8);
    let ground = ground_of([-1; 3], [3; 3], |p| 16.0 - p[1]);
    let at = body.at([8 * VOXEL, CHUNK_UNITS - METRE / 4, 8 * VOXEL]);
    for (by, far) in [(METRE, METRE), (-METRE, 0)] {
        let sweep = gathered(&ground, &at, Axis::Y, by).sweep(&at, Axis::Y, by);
        assert_eq!(sweep.moved, far, "asked for {by}: {sweep:?}");
    }
}

/// Sweeps in one cell whose depths at the corners are `nodes`, in the order of `ChunkGround::cell`, a box whose sides
/// are given in eighths of the cell and units, and says how far it got and against what.
fn met_in_one_cell(nodes: [i16; 8], low: [i32; 3], high: [i32; 3], axis: Axis, by: i32) -> (i32, Option<Face>) {
    let ground = ground_of([-1; 3], [2; 3], |p| {
        let corner = (0..3).map(|i| usize::from(p[i] >= 4.0) << i).sum::<usize>();
        f64::from(nodes[corner]) / 256.0
    });
    let at = Aabb { low, high };
    let (_, sweep) = swept(&ground, &at, axis, by);
    (sweep.moved, sweep.met)
}

/// An eighth of a cell.
const E: i32 = CELL / 8;

// In the four below, tetrahedra are only touched where the box meets the ground, along an edge or at a point, and
// their plane would be told ahead of the plane of those it enters.

#[test]
fn a_fall_is_not_told_the_floor_it_only_touches_beside_a_steep_slope() {
    // 1 - 4y - 10 max(z - x, 0), and the box on the side where z is over x.
    let nodes = [1, 1, -3, -3, -9, 1, -13, -3];
    let met = met_in_one_cell(nodes, [E, 4 * E, 4 * E], [4 * E, 8 * E, 7 * E], Axis::Y, -4 * E);
    assert_eq!(met, (-2 * E, Some(Face::Facet([10, -4, -10]))));
}

#[test]
fn a_level_way_is_not_told_the_plane_it_only_passes_along() {
    // -2 + 4x + 4 max(z - y, 0): a wall, and the box on the side where y is over z.
    let nodes = [-2, 2, -2, 2, 2, 6, -2, 2];
    let met = met_in_one_cell(nodes, [0, 4 * E, 0], [2 * E, 8 * E, 4 * E], Axis::X, 4 * E);
    assert_eq!(met, (2 * E, Some(Face::Facet([4, 0, 0]))));
}

#[test]
fn a_way_that_goes_on_into_a_tetrahedron_is_not_told_it_from_where_it_only_touched() {
    // 4x - 4y - 8 max(z - x, 0). The box meets the ground half way into the cell, and a unit further on is where it
    // starts to share volume with the side where x is over z.
    let nodes = [0, 4, -4, 0, -8, 4, -12, 0];
    let low = [0, 4 * E - 2, 4 * E + 1];
    let met = met_in_one_cell(nodes, low, [2 * E, 8 * E, 8 * E], Axis::X, 4 * E);
    assert_eq!(met, (2 * E, Some(Face::Facet([12, -4, -8]))));
}

#[test]
fn a_way_is_not_told_the_plane_it_touches_at_one_point() {
    // -2 + 4x on the side where z is over x, and a slope over the tetrahedron whose places fall from x to y to z, which
    // the box meets only at its corner on the cell's diagonal.
    let nodes = [-2, 6, -2, 2, -2, 2, -2, 2];
    let low = [0, 4 * E - 2, 4 * E + 1];
    let met = met_in_one_cell(nodes, low, [2 * E, 8 * E, 8 * E], Axis::X, 4 * E);
    assert_eq!(met, (2 * E, Some(Face::Facet([4, 0, 0]))));
}

#[test]
fn the_largest_limit_ranks_the_steepest_change_of_depth() {
    let most = Limit::MOST_SQUARED_TANGENT;
    assert_eq!(Limit::new(most + 1), None);
    // From all the depth there is to all the open, up a cell.
    let (solid, open) = (i16::MAX, i16::MIN);
    let nodes = [solid, solid, open, open, solid, solid, open, open];
    let ground = ground_of([-1; 3], [2; 3], |p| f64::from(nodes[usize::from(p[1] >= 4.0) << 1]) / 256.0);
    let at = Aabb { low: [E, 5 * E, E], high: [4 * E, 8 * E, 4 * E] };
    let mut cells = Cells::new(Limit::new(most).expect("the largest"));
    let held = cells.gather(&ground, ChunkPos::new(0, 0, 0), &Aabb { low: [E, E, E], ..at });
    assert_eq!(held, Ok(Gathered::Whole));
    // Depth 32767 - 65535 y / CELL is not above zero from 1_048_560 on.
    let met = Some(Face::Facet([0, -65535, 0]));
    assert_eq!(cells.sweep(&at, Axis::Y, -4 * E), Sweep { moved: 1_048_560 - 5 * E, met });
}

#[test]
fn what_was_not_gathered_stops_a_sweep_and_is_told_apart() {
    let body = BodyBox::new(0.3, 1.8);
    let origin = ChunkPos::new(0, 0, 0);
    let mut cells = Cells::new(LIMIT);
    let at = body.at([METRE, METRE, METRE]);
    let ground = open_air();
    assert_eq!(cells.gather(&ground, origin, &at), Ok(Gathered::Whole));
    // A box of one cell by two by one was gathered, from the origin: a sweep past it stops at its end.
    for (axis, by, moved) in [
        (Axis::X, 8 * METRE, 2 * METRE - at.high[0]),
        (Axis::Z, -8 * METRE, -at.low[2]),
        (Axis::Y, 8 * METRE, 4 * METRE - at.high[1]),
    ] {
        assert_eq!(cells.sweep(&at, axis, by), Sweep { moved, met: Some(Face::Unread) }, "{axis:?}");
    }
    let outside = at.moved(Axis::X, 2 * METRE);
    assert!(cells.overlaps(&outside), "what was not gathered is solid");
    assert_eq!(cells.sweep(&outside, Axis::Y, -METRE), Sweep { moved: 0, met: Some(Face::Unread) });

    // Eight cells by four by three.
    let too_large = Aabb { low: [0; 3], high: [16 * METRE, 8 * METRE, 4 * METRE + 1] };
    assert_eq!(cells.gather(&ground, origin, &too_large), Err(TooLarge));
    assert!(cells.overlaps(&at), "nothing is held after a refusal");
    // Four cells each way.
    let just = Aabb { low: [-4 * METRE; 3], high: [4 * METRE; 3] };
    assert_eq!(cells.gather(&ground, origin, &just), Ok(Gathered::Whole), "64 cells");

    // Chunk (1, 0, 0) is not held: it is solid to a body, and said not to be ground.
    let one = ground_of([0; 3], [1; 3], |_| -4.0);
    let near = body.at([CHUNK_UNITS - METRE, METRE, METRE]);
    let mut bounds = near;
    bounds.high[0] += 2 * METRE;
    assert_eq!(cells.gather(&one, origin, &bounds), Ok(Gathered::Partly));
    assert!(!cells.overlaps(&near));
    let gap = CHUNK_UNITS - near.high[0];
    assert_eq!(cells.sweep(&near, Axis::X, 2 * METRE), Sweep { moved: gap, met: Some(Face::Unread) });
    assert!(cells.overlaps(&near.moved(Axis::X, gap + 1)));
}

#[test]
fn a_box_is_rounded_to_the_nearest_unit() {
    // 0.35 m is 367001.6 units and 1.8 m is 1887436.75 in the f32 that content gives.
    assert_eq!(BodyBox::new(0.35, 1.8), BodyBox { radius: 367_002, height: 1_887_437 });
}

#[test]
fn the_ground_reaches_into_a_voxel_as_far_as_its_highest_point_there() {
    // The surface is `at` voxels along an axis from the chunk's low side and rises by `rise` in one across it, the
    // ground on its low side or its high side.
    let reach = |axis: usize, up: i32, at: f64, rise: f64, voxel: i32| {
        let across = (axis + 1) % 3;
        let ground = ground_of([0; 3], [1; 3], |p| f64::from(up) * (at + rise * (p[across] - 5.0) - p[axis]));
        let (mut place, mut toward) = ([5; 3], [0; 3]);
        (place[axis], toward[axis]) = (usize::try_from(voxel).expect("in the chunk"), up);
        ground.chunk(ChunkPos::new(0, 0, 0)).expect("held").reach_into(place, toward)
    };
    for axis in 0..3 {
        for (up, at, rise, voxel, wanted) in [
            (1, 6.25, 0.0, 6, 0.25),
            (1, 6.25, 0.5, 6, 0.75),
            (1, 6.25, 1.0, 6, 1.0),
            (1, 6.25, 0.0, 5, 1.0),
            (1, 6.25, 0.0, 7, 0.0),
            (-1, 6.25, 0.0, 6, 0.75),
            (-1, 6.25, 0.5, 6, 0.75),
            (-1, 6.25, 0.0, 7, 1.0),
            (-1, 6.25, 0.0, 5, 0.0),
        ] {
            let got = reach(axis, up, at, rise, voxel);
            assert!((got - wanted).abs() < 1e-6, "axis {axis}, {up}, {at} + {rise}, voxel {voxel}: {got} for {wanted}");
        }
    }
}
