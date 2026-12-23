use super::patches::{CALM, Patch, ROUGH, Store, chunk_of};
use super::*;
use crate::content::tests_support::base_shared;

/// The squared tangent of 50 degrees in 65536ths.
const LIMIT: Limit = Limit(93_080);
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
fn ground_of(from: [i32; 3], to: [i32; 3], depth: impl Fn([f64; 3]) -> f64) -> Store {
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
fn open_air() -> Store {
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
    if held.whole[cell] >> bit & 1 != 0 {
        return true;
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

/// Ground of random depths: roofs, pinches and pockets everywhere, with cubes and holes strewn in it.
fn foam(seed: u64) -> Store {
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
                store.insert(at, chunk_of(at, |n| i16::try_from(mix(n) % 1536).expect("small") - 1000));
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
fn warren(seed: u64) -> Store {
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
        .chain([foam(seed), warren(seed)].map(|ground| (ground, [VOXEL; 3], [(4 * CHUNK - 1) * VOXEL; 3])))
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
