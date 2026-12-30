//! The light natural ground is drawn in, soft and never darker than the sim's: held against a flood of its own over whole
//! scenes, so that what a chunk's neighbourhood does not tell it shows.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ops::Range;

use super::shapes::{Works, built_and_dug, leaning, under_a_thin_crust};
use super::*;

/// The chunks of the scenes: two by two that meet over a corner, and the ones under and over them.
const CHUNKS: [ChunkPos; 8] = [
    ChunkPos::new(0, 0, 0),
    ChunkPos::new(1, 0, 0),
    ChunkPos::new(0, 0, 1),
    ChunkPos::new(1, 0, 1),
    ChunkPos::new(0, 1, 0),
    ChunkPos::new(1, 1, 0),
    ChunkPos::new(0, 1, 1),
    ChunkPos::new(1, 1, 1),
];

/// How far past the light of a voxel ground may still be lit by it, along each axis.
const REACH: i32 = 2;

type Point = [i32; 3];

fn of(block: MorkBlockId) -> Voxel {
    Voxel::new(block, RampMode::Off).expect("fits")
}

/// The first voxel of a `Grid` along each axis, a chunk before the scenes, and how many it has.
const GRID_FROM: i32 = -16;
const GRID_SIDE: i32 = 64;

/// Something of each voxel in and about the scenes.
struct Grid<T>(Vec<T>);

impl<T: Copy + Default> Grid<T> {
    fn new() -> Self {
        Self(vec![T::default(); (GRID_SIDE * GRID_SIDE * GRID_SIDE) as usize])
    }

    fn index(at: Point) -> Option<usize> {
        let [x, y, z] = at.map(|c| c - GRID_FROM);
        let inside = [x, y, z].iter().all(|c| (0..GRID_SIDE).contains(c));
        inside.then_some((x + GRID_SIDE * (z + GRID_SIDE * y)) as usize)
    }

    /// Past the grid there is nothing.
    fn get(&self, at: Point) -> T {
        Self::index(at).map_or(T::default(), |n| self.0[n])
    }

    fn set(&mut self, at: Point, to: T) {
        self.0[Self::index(at).expect("the grid holds the scene and its light")] = to;
    }

    fn iter(&self) -> impl Iterator<Item = (Point, T)> {
        let place = |n: i32| [n % GRID_SIDE, n / GRID_SIDE / GRID_SIDE, n / GRID_SIDE % GRID_SIDE];
        self.0.iter().enumerate().map(move |(n, &of)| (place(n as i32).map(|c| c + GRID_FROM), of))
    }
}

/// Lamps on ground, and the light the sim floods from them: a level less at each step over open voxels.
struct Lit {
    solid: Grid<bool>,
    levels: Grid<u8>,
}

impl Lit {
    fn of(land: &Land<'_>) -> Self {
        let (mut solid, mut levels, mut queue) = (Grid::new(), Grid::new(), VecDeque::new());
        for pos in (-1..=2).flat_map(|y| (-1..=2).flat_map(move |z| (-1..=2).map(move |x| ChunkPos::new(x, y, z)))) {
            for (n, block) in land.chunk(pos).blocks.iter().map(|voxel| voxel.block()).enumerate() {
                let at = pos.voxel(n);
                let at = [at.x, at.y, at.z];
                if land.table.opaque(block) {
                    solid.set(at, true);
                } else if block == LAMP {
                    levels.set(at, LAMP_LEVEL);
                    queue.push_back(at);
                }
            }
        }
        while let Some(at) = queue.pop_front() {
            let level = levels.get(at) - 1;
            for beside in ADJ.map(|way| [0, 1, 2].map(|k| at[k] + way[k])) {
                if level > levels.get(beside) && !solid.get(beside) {
                    levels.set(beside, level);
                    queue.push_back(beside);
                }
            }
        }
        Self { solid, levels }
    }

    fn level(&self, at: Point) -> u8 {
        self.levels.get(at)
    }

    /// The level ground in the voxel at `at` is seen in: its own, or where the ground shuts it, that over it.
    fn seen(&self, [x, y, z]: Point) -> u8 {
        self.level(if self.solid.get([x, y, z]) { [x, y + 1, z] } else { [x, y, z] })
    }

    /// The most that ground in the voxels within `past` of the point `at`, in 1/64 voxels, is seen in.
    fn most(&self, at: Point, past: i32) -> u8 {
        let [x, y, z] = at.map(|c| (c - 1).div_euclid(64) - past..=c.div_euclid(64) + past);
        y.flat_map(|y| {
            let x = x.clone();
            z.clone().flat_map(move |z| x.clone().map(move |x| [x, y, z]))
        })
        .map(|at| self.seen(at))
        .max()
        .unwrap_or(0)
    }
}

/// A corner of a facet: its place, in 1/64 voxels, and the blocks' light there.
type Corner = (Point, u8);

/// The triangles of ground that face up, of all chunks, at each of `levels`.
fn ground<const LEVELS: usize>(land: &Land<'_>, levels: [usize; LEVELS]) -> [Vec<[Corner; 3]>; LEVELS] {
    land.mesh_levels(&CHUNKS, levels).map(|scene| facing_up(&scene))
}

fn facing_up(scene: &SceneMesh) -> Vec<[Corner; 3]> {
    natural(scene).into_iter().filter(|(_, out)| out[1] > 0).map(|(corners, _)| corners).collect()
}

/// The triangles of natural ground of all chunks, each with the way it faces.
fn natural(scene: &SceneMesh) -> Vec<([Corner; 3], [i64; 3])> {
    assert_eq!(scene.allocs, 0, "a mesh allocates nothing");
    let mut out = Vec::new();
    for (chunk, quads) in &scene.per_chunk {
        for &quad in quads.iter().filter(|quad| quad.is_facet() && !quad.facet_cut()) {
            let at = world_triangles(*chunk, &[quad])[0];
            let [a, b] = [1, 2].map(|k| [0, 1, 2].map(|axis| i64::from(at[k][axis] - at[0][axis])));
            let corners = std::array::from_fn(|k| (at[k], quad.facet_lights()[k] & 15));
            let across = |k: usize| a[(k + 1) % 3] * b[(k + 2) % 3] - a[(k + 2) % 3] * b[(k + 1) % 3];
            out.push((corners, [0, 1, 2].map(across)));
        }
    }
    assert!(!out.is_empty(), "there is ground");
    out
}

/// Points of the triangle `corners`, `parts` along each side, in voxels, and the light drawn at each: its corners' and
/// its sides' too with `all`.
#[allow(clippy::float_arithmetic)]
fn drawn(corners: [Corner; 3], parts: i32, all: bool) -> impl Iterator<Item = ([f64; 3], f64)> {
    let least = i32::from(!all);
    let shares = (least..=parts).flat_map(move |a| (least..=parts - a - least).map(move |b| [a, b, parts - a - b]));
    shares.map(move |shares| {
        let blend = |of: &dyn Fn(Corner) -> f64| {
            (0..3).map(|k| of(corners[k]) * f64::from(shares[k])).sum::<f64>() / f64::from(parts)
        };
        let at = [0, 1, 2].map(|k| blend(&|corner: Corner| f64::from(corner.0[k])) / 64.0);
        (at, blend(&|corner: Corner| f64::from(corner.1)))
    })
}

/// A hillside with dips and humps through all the chunks.
fn hills(seed: i32) -> impl Fn(i32, i32, i32) -> i16 {
    move |x, y, z| {
        let (x, z) = (x + 4 * seed, z + 8 * seed);
        let bump = [5, 9, 14, 6, 2, 11, 3][(x / 4 * 3 + z / 4 * 5).rem_euclid(7) as usize];
        let height = 10 * Q + x * Q / 5 + z * Q / 7 + bump * Q / 6;
        (height - y * Q).clamp(-30_000, 30_000) as i16
    }
}

/// A hillside that rises by more than a voxel a voxel, with ledges.
fn steep(seed: i32) -> impl Fn(i32, i32, i32) -> i16 {
    move |x, y, z| {
        let bump = [0, 7, 3, 9, 1, 5][(x / 4 * 5 + z / 4 * 3 + seed).rem_euclid(6) as usize];
        let height = -12 * Q + x * Q * 5 / 4 + z * Q * (seed % 4) / 8 + bump * Q / 2;
        (height - y * Q).clamp(-30_000, 30_000) as i16
    }
}

/// The first voxel over the hill at `x`, `z` that has nothing of the ground in it.
fn over(depth: &impl Fn(i32, i32, i32) -> i16, x: i32, z: i32) -> i32 {
    let clear = |y: i32| {
        [0, 4]
            .iter()
            .all(|dx| [0, 4].iter().all(|dz| depth(x.div_euclid(4) * 4 + dx, y, z.div_euclid(4) * 4 + dz) <= 0))
    };
    (0..32).find(|&y| clear(y)).expect("the hill ends")
}

/// Where the lamps of the scenes stand: by a border, by a corner of four chunks, and in a chunk's middle.
const LAMPS: [[i32; 2]; 5] = [[14, 7], [17, 24], [15, 15], [16, 17], [8, 8]];

/// Every point of the ground has one light, whichever chunk and cell draws it, near by and far away, so none shows a
/// seam. Nor is one under the sim or lit from farther than `REACH`, and the blend between them is not under the sim.
#[allow(clippy::float_arithmetic)]
fn is_lit_softly_and_alike(scenes: Range<usize>) {
    // A facet is looked at in steps of half a voxel and less.
    const PARTS: i32 = 8;
    let mut softened = 0;
    for (seed, [x, z]) in LAMPS.into_iter().enumerate().skip(scenes.start).take(scenes.len()) {
        let depth = hills(seed as i32);
        let y = over(&depth, x, z);
        let lamp = |vx, vy, vz| ([vx, vy, vz] == [x, y, z]).then(|| of(LAMP));
        let land = Land::grass(&depth, &lamp);
        let sim = Lit::of(&land);
        let mut lights: BTreeMap<Point, u8> = BTreeMap::new();
        for (level, corners) in ground(&land, [0, 1, 2]).into_iter().enumerate() {
            for corners in corners {
                for (at, light) in corners {
                    let one = *lights.entry(at).or_insert(light);
                    assert_eq!(light, one, "two lights at {at:?}, scene {seed}, level {level}");
                    let (least, most) = (sim.most(at, 0), sim.most(at, REACH));
                    assert!((least..=most).contains(&light), "{light} at {at:?}, not {least} to {most}, scene {seed}");
                    softened += usize::from(light > least);
                }
                for (at, drawn) in drawn(corners, PARTS, false) {
                    // On a voxel's side, rounding says which voxel it is.
                    if at.iter().any(|c| (c - c.round()).abs() < 0.03) {
                        continue;
                    }
                    let seen = f64::from(sim.seen(at.map(|c| c.floor() as i32)));
                    assert!(drawn > seen - 0.05, "{drawn} at {at:?}, under {seen}, scene {seed}, level {level}");
                }
            }
        }
    }
    assert!(softened > 100, "only {softened} corners are over the sim");
}

#[test]
fn ground_is_lit_softly_never_under_the_sim_and_alike_from_each_chunk() {
    is_lit_softly_and_alike(0..LAMPS.len() / 2);
}

#[test]
fn more_ground_is_lit_softly_never_under_the_sim_and_alike_from_each_chunk() {
    is_lit_softly_and_alike(LAMPS.len() / 2..LAMPS.len());
}

/// So it is on steep ground, which shuts a point's voxels up to well over it on one side: the facets round the point still
/// find the same open ones.
#[test]
fn steep_ground_has_one_light_at_a_point() {
    let mut lit = 0;
    for (seed, [x, z]) in (0..4).zip(LAMPS) {
        let depth = steep(seed);
        let y = over(&depth, x, z);
        let lamp = |vx, vy, vz| ([vx, vy, vz] == [x, y, z]).then(|| of(LAMP));
        let land = Land::grass(&depth, &lamp);
        let sim = Lit::of(&land);
        let mut lights: BTreeMap<Point, u8> = BTreeMap::new();
        for (at, light) in ground(&land, [0, 1]).into_iter().flatten().flatten() {
            let one = *lights.entry(at).or_insert(light);
            assert_eq!(light, one, "two lights at {at:?}, scene {seed}");
            assert!(light >= sim.most(at, 0), "{light} at {at:?}, under the sim, scene {seed}");
            lit += usize::from(light > 0);
        }
    }
    assert!(lit > 1000, "only {lit} corners are lit");
}

/// A hill with a tunnel through it along z, whose walls lean out over its floor.
fn tunnel(seed: i32) -> impl Fn(i32, i32, i32) -> i16 {
    let hill = steep(seed);
    move |x, y, z| {
        let from_middle = [x - 16, y - 12 - seed].map(|c| c * c).iter().sum::<i32>() - 64;
        i32::from(hill(x, y, z)).min(from_middle * Q / 16).clamp(-30_000, 30_000) as i16
    }
}

/// A tunnel's floor, walls and roof have one light where they meet, never under the sim, so that none shows a line along
/// the wall. Ground that leans out may be a level off from what does not where a crust is so thin that both its sides are at
/// a point. Over a sharp lip, as where the roof ends at the hillside, a point has two sides and may have two lights.
#[test]
fn a_tunnel_has_one_light_at_a_point_all_round() {
    let (mut hung, mut joined, mut parted) = (0, 0, 0);
    for (seed, [y, z]) in (0..4).zip([[8, 7], [9, 15], [12, 16], [18, 24]]) {
        let depth = tunnel(seed);
        let lamp = |vx, vy, vz| ([vx, vy, vz] == [15, y, z]).then(|| of(LAMP));
        let land = Land::grass(&depth, &lamp);
        let sim = Lit::of(&land);
        let mut lights: BTreeMap<Point, Vec<(u8, [i64; 3])>> = BTreeMap::new();
        for scene in land.mesh_levels(&CHUNKS, [0, 1]) {
            for (corners, out) in natural(&scene) {
                for (at, light) in corners {
                    assert!(light >= sim.most(at, 0), "{light} at {at:?}, under the sim, scene {seed}");
                    lights.entry(at).or_default().push((light, out));
                    hung += usize::from(out[1] < 0 && light > 0);
                }
            }
        }
        for (at, facets) in lights {
            for &(light, out) in &facets {
                let along = |a: [i64; 3], b: [i64; 3]| (0..3).map(|k| a[k] * b[k]).sum::<i64>();
                // By less than 60 degrees.
                let turns = |other| {
                    let dot = i128::from(along(out, other));
                    dot > 0 && 4 * dot * dot > i128::from(along(out, out)) * i128::from(along(other, other))
                };
                for &(one, other) in facets.iter().filter(|&&(_, other)| turns(other)) {
                    let off = u8::from((out[1] < 0) != (other[1] < 0));
                    assert!(light.abs_diff(one) <= off, "{light} and {one} at {at:?}, scene {seed}");
                    parted += usize::from(light != one);
                    joined += usize::from(light > 0 && out[1] >= 0 && other[1] < 0);
                }
            }
        }
    }
    assert!(hung > 1000 && joined > 100, "only {hung} corners hang in the light, and {joined} meet others");
    assert!(parted * 50 < joined, "{parted} of {joined} are a level off");
}

/// The underside of a lip is lit no darker than the sim, by a lamp in the voxel over it too, whether its cell is split or
/// not, and where blocks shut all that is under it: at each point, in the voxel the facet lies in there.
#[allow(clippy::float_arithmetic)]
fn lights_a_lip_s_underside<const LEANS: usize>(leans: [i32; LEANS]) {
    let (mut hung, mut under) = (0, Vec::new());
    for (below, eye) in leans.into_iter().flat_map(|below| [[8, 8, 9], [7, 7, 9], [9, 9, 8]].map(|eye| (below, eye))) {
        let depth = |x: i32, y: i32, _: i32| {
            let wall = 8 * (x - 8) - 1 + if y < 8 { below } else { -16 } * (y - 8);
            (wall * Q / 8).clamp(-30_000, 30_000) as i16
        };
        for (split, shut) in [(false, false), (true, false), (true, true)] {
            let built = |x: i32, y: i32, z: i32| match [x, y, z] {
                at if at == eye => Some(of(LAMP)),
                [11, 4, 10] if split => Some(of(WALL)),
                [6..=9, y, _] if shut && y < eye[1] => Some(of(WALL)),
                _ => None,
            };
            let land = Land::grass(&depth, &built);
            let sim = Lit::of(&land);
            for (corners, _) in natural(&land.mesh(&CHUNKS, 0)).into_iter().filter(|(_, out)| out[1] < 0) {
                for (at, drawn) in drawn(corners, 8, false) {
                    if at.iter().any(|c| (c - c.round()).abs() < 0.03) {
                        continue;
                    }
                    let seen = f64::from(sim.seen(at.map(|c| c.floor() as i32)));
                    hung += usize::from(seen > 0.0);
                    if drawn < seen - 0.05 {
                        under.push(format!(
                            "{drawn} at {at:?}, under {seen}, 8:{below} by {eye:?}, split {split}, shut {shut}"
                        ));
                    }
                }
            }
        }
    }
    assert!(hung > 1000, "only {hung} points hang in the light");
    assert!(under.is_empty(), "{} of {hung}, as {}", under.len(), under[0]);
}

#[test]
fn a_lip_s_underside_is_never_under_the_sim() {
    lights_a_lip_s_underside([1]);
}

#[test]
fn a_lip_s_underside_farther_out_is_never_under_the_sim() {
    lights_a_lip_s_underside([3, 8]);
}

/// Ground that players built on and dug in is never under the sim by a lamp that stands there.
#[test]
#[allow(clippy::float_arithmetic)]
fn ground_built_on_and_dug_is_never_under_the_sim_by_a_standing_lamp() {
    let mut lit = 0;
    for Works { name, depth, built, eye } in built_and_dug() {
        let built = |x: i32, y: i32, z: i32| if [x, y, z] == eye { Some(of(LAMP)) } else { built(x, y, z) };
        let land = Land::grass(&depth, &built);
        let sim = Lit::of(&land);
        for (corners, _) in natural(&land.mesh(&[ChunkPos::new(0, 0, 0)], 0)) {
            for (at, drawn) in drawn(corners, 6, false) {
                if at.iter().all(|c| (c - c.round()).abs() > 0.01) {
                    let seen = f64::from(sim.seen(at.map(|c| c.floor() as i32)));
                    assert!(drawn > seen - 0.05, "{name} at {at:?}: {drawn} for {seen}");
                    lit += usize::from(seen > 0.0);
                }
            }
        }
    }
    assert!(lit > 5000, "only {lit} points are lit");
}

/// Ground that hangs under a lit tunnel is lit through a crust one voxel thick only where the sim lights it: at the voxel
/// right under a lit one, and only where the ground's surface is in that voxel. A shut one that merely lies beside a point,
/// behind the crust, does not show on the other side. The sim lights at least `least_lit` corners of these scenes.
fn keeps_a_tunnel_s_light_in<const LEANS: usize>(leans: [i32; LEANS], least_lit: usize) {
    let (mut dark, mut lit, mut wrong) = (0, 0, Vec::new());
    for ((lean, off), corners) in leans
        .into_iter()
        .flat_map(|lean| [0, 3, 5].map(|off| (lean, off)))
        .flat_map(|scene| [false, true].map(|corners| (scene, corners)))
    {
        let depth = leaning(true, lean, off);
        let dug = under_a_thin_crust(&depth, corners);
        let eye = *dug.iter().nth(dug.len() / 2).expect("it is dug");
        let mut holes = Grid::new();
        for &at in &dug {
            holes.set(at, true);
        }
        let built =
            |x: i32, y: i32, z: i32| holes.get([x, y, z]).then(|| if [x, y, z] == eye { of(LAMP) } else { of(AIR) });
        let land = Land::grass(&depth, &built);
        let sim = Lit::of(&land);
        let open: Vec<Point> = sim.levels.iter().filter(|&(_, level)| level > 0).map(|(at, _)| at).collect();
        assert!(open.len() > 8 && open.iter().all(|&at| holes.get(at)), "the tunnel is shut");
        let ground = natural(&land.mesh(&CHUNKS, 0));
        let mut within = Grid::new();
        for (corners, _) in &ground {
            // All of a facet in one voxel is told by any point of it.
            let one_voxel = (0..3).all(|k| {
                let ends = corners.map(|corner| corner.0[k]);
                let (low, high) = ends.iter().fold((i32::MAX, i32::MIN), |(low, high), &c| (low.min(c), high.max(c)));
                low < high && low.div_euclid(64) == (high - 1).div_euclid(64)
            });
            for (at, _) in drawn(*corners, if one_voxel { 3 } else { 24 }, false) {
                within.set(at.map(|c| c.floor() as i32), true);
            }
        }
        for (at, light) in ground.iter().flat_map(|(corners, _)| corners) {
            let [low, high] = [-1, 0].map(|by| at.map(|c| (c + by).div_euclid(64)));
            let sims = (0..8)
                .map(|n| [n & 1, n >> 1 & 1, n >> 2].map(|n| n == 1))
                .map(|up| std::array::from_fn(|k| if up[k] { high[k] } else { low[k] }))
                .filter(|&voxel| within.get(voxel))
                .map(|voxel| sim.seen(voxel))
                .max()
                .unwrap_or(0);
            dark += usize::from(sims == 0);
            lit += usize::from(sims > 0);
            if *light > sims {
                wrong.push(format!("{light} for {sims} at {at:?}, lean {lean} off {off} corners {corners}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {dark} dark and {lit} lit, as {}", wrong.len(), wrong[0]);
    assert!(dark > 10_000 && lit >= least_lit, "{dark} dark, {lit} lit");
}

#[test]
fn a_tunnel_s_light_does_not_come_through_a_thin_upright_crust() {
    // The sim lights no corner of these scenes, so this shows only that dark ground stays dark, not that lit ground is
    // lit right.
    keeps_a_tunnel_s_light_in([0], 0);
}

#[test]
fn a_tunnel_s_light_does_not_come_through_a_thin_crust_that_leans_out_little() {
    // Here too the sim lights no corner: only dark ground is looked at.
    keeps_a_tunnel_s_light_in([1, 2], 0);
}

#[test]
fn a_tunnel_s_light_does_not_come_through_a_thin_crust_that_leans_out() {
    keeps_a_tunnel_s_light_in([4, 8], 1000);
}

#[test]
fn a_tunnel_s_light_does_not_come_through_a_thin_crust_that_nearly_lies() {
    keeps_a_tunnel_s_light_in([16, 40], 1000);
}

/// What is split for its light meets what is not: the ground stays closed round a lamp, on whole ground and where a hole is
/// dug beside it, through the borders of chunks near by and far away.
#[test]
fn ground_split_for_its_light_stays_closed() {
    for (seed, [x, z]) in LAMPS.into_iter().enumerate() {
        let depth = hills(seed as i32);
        let y = over(&depth, x, z);
        for dug in [false, true] {
            let lamp = |vx: i32, vy: i32, vz: i32| {
                let hole =
                    dug && (x + 2..x + 5).contains(&vx) && (z - 1..z + 2).contains(&vz) && (y - 5..=y).contains(&vy);
                if [vx, vy, vz] == [x, y, z] { Some(of(LAMP)) } else { hole.then(|| of(AIR)) }
            };
            let [near, far] = Land::grass(&depth, &lamp).mesh_levels(&CHUNKS, [0, 1]);
            let quads = |scene: &SceneMesh| scene.per_chunk.iter().map(|(_, quads)| quads.len()).sum::<usize>();
            let unlit = mesh_scene(
                &CHUNKS,
                &depth,
                &|_, _, _| GRASS,
                &|vx, vy, vz| lamp(vx, vy, vz).filter(|v| v.block() == AIR),
                0,
            );
            assert!(quads(&near) > quads(&unlit), "the lamp splits nothing, scene {seed}");
            // Chunks near by beside ones far away, by turns.
            let mixed = near.per_chunk.iter().zip(&far.per_chunk).enumerate();
            let mixed =
                mixed.flat_map(|(n, (near, far))| world_triangles(near.0, if n % 3 == 0 { &near.1 } else { &far.1 }));
            for (tris, how) in [(near.tris.clone(), "near"), (far.tris.clone(), "far"), (mixed.collect(), "mixed")] {
                let tris: Vec<_> = tris.into_iter().collect();
                let found = check_closed(&tris, [0; 3], [32 * 64; 3]);
                let open: Vec<_> = found.where_open.iter().map(|&(a, b, _)| (a, b)).collect();
                assert!(only_hairlines(&open), "scene {seed}, dug {dug}, {how}: {open:?}");
            }
        }
    }
}

/// Flat ground at height 8.
fn flat(_: i32, y: i32, _: i32) -> i16 {
    ((8 - y) * Q).clamp(-30_000, 30_000) as i16
}

/// Light does not come through a wall a voxel thick: past it the ground is as dark as if there were no lamp, though the
/// lamp stands right by it. A way opened in the wall lets it through, and shut again it is as if there had been none,
/// each meshed on what the last one left.
#[test]
fn ground_behind_a_wall_is_lit_only_while_a_way_is_open() {
    let used = (&mut Mesher::new(), &mut LightVolume::new());
    let mut meshed = |open: bool| {
        let walled = |x: i32, y: i32, z: i32| match [x, y, z] {
            [14, 8, 7] => Some(of(LAMP)),
            [15, 8..=9, 7..=8] if open => Some(of(AIR)),
            [15, _, _] if y >= 8 => Some(of(WALL)),
            _ => None,
        };
        let used = (&mut *used.0, &mut *used.1);
        let tris = facing_up(&Land::grass(&flat, &walled).mesh_again(used, &CHUNKS, [0])[0]);
        let sides = [true, false].map(|past| {
            let corners =
                tris.iter().filter(move |t| t.iter().all(|c| if past { c.0[0] >= 16 * 64 } else { c.0[0] <= 15 * 64 }));
            corners.flatten().map(|corner| corner.1).max().expect("ground on both sides")
        });
        (sides, tris)
    };
    let (shut, opened, again) = (meshed(false), meshed(true), meshed(false));
    assert_eq!(shut.0, [0, LAMP_LEVEL]);
    assert_eq!(opened.0, [LAMP_LEVEL - 1, LAMP_LEVEL], "one gets to the lamp's own voxel's side through the way");
    assert!(again.1 == shut.1, "as it was before");
}

/// Light does not come past the corner of a shut room either, where the voxels in it and out of it meet in an edge alone:
/// the ground on each side has its own side's light, and no less, and one light whichever chunk draws it.
#[test]
#[allow(clippy::float_arithmetic)]
fn light_does_not_pass_a_shut_corner() {
    // In a chunk, and where the ground outside is of the next chunk along x, and along both.
    for [x, z] in [[6, 6], [15, 7], [15, 15]] {
        for (gap, beyond) in [(false, false), (false, true), (true, false)] {
            let room = |vx: i32, vy: i32, vz: i32| match [vx - x, vy - 8, vz - z] {
                [0, 0, 0] => Some(of(LAMP)),
                [4, 0, 1] if beyond => Some(of(LAMP)),
                [1, 0, 0] if gap => None,
                [0, 1, 0] | [-1 | 1, 0, 0] | [0, 0, -1 | 1] => Some(of(WALL)),
                _ => None,
            };
            let what = format!("lamp at {x} {z}, gap {gap}, a lamp beyond {beyond}");
            let land = Land::grass(&flat, &room);
            let sim = Lit::of(&land);
            let (mut inside, mut outside) = (BTreeSet::new(), BTreeMap::new());
            for corners in ground(&land, [0]).into_iter().flatten() {
                let middle = [0, 2].map(|k| corners.iter().map(|c| c.0[k]).sum::<i32>().div_euclid(3 * 64));
                if sim.solid.get([middle[0], 8, middle[1]]) {
                    continue;
                }
                for (at, light) in corners {
                    if middle == [x, z] {
                        inside.insert(light);
                    } else {
                        let one = *outside.entry(at).or_insert(light);
                        assert_eq!(light, one, "two lights at {at:?}, {what}");
                    }
                }
                for (at, light) in drawn(corners, 4, false) {
                    let seen = f64::from(sim.level([at[0].floor() as i32, 8, at[2].floor() as i32]));
                    let on_a_side = [at[0], at[2]].iter().any(|c| (c - c.round()).abs() < 0.03);
                    assert!(on_a_side || light > seen - 0.05, "{light} at {at:?}, under {seen}, {what}");
                }
            }
            let corner = outside[&[(x + 1) * 64, 8 * 64, (z + 1) * 64]];
            let beside = sim.level([x + 1, 8, z + 1]);
            assert_eq!(inside, BTreeSet::from([LAMP_LEVEL]), "{what}");
            // Through the gap one gets from the corner to the lamp's own voxel.
            let most = if gap { LAMP_LEVEL } else { beside.min(1) * (LAMP_LEVEL - 1) };
            assert!((beside..=most).contains(&corner), "{corner}, {what}");
            assert_eq!(outside.values().any(|&light| light > 0), gap || beyond, "{what}");
        }
    }
}

/// Ground at the foot of a drop is lit as the ground down there is, not as that at the top.
#[test]
fn ground_under_a_drop_is_not_lit_from_its_top() {
    let terrace = |x: i32, y: i32, z: i32| match [x, y, z] {
        [14, 11, 7] => Some(of(LAMP)),
        [x, 8..=10, _] if x <= 14 => Some(of(WALL)),
        _ => None,
    };
    let land = Land::grass(&flat, &terrace);
    let sim = Lit::of(&land);
    let foot = sim.level([15, 8, 7]);
    assert!(foot + 3 <= LAMP_LEVEL, "the foot is darker than the top");
    let brightest = ground(&land, [0]).iter().flatten().flatten().map(|corner| corner.1).max();
    assert_eq!(brightest, Some(foot));
}

/// Where the sim is dark, the corners of the ground are lit no more than two voxels past the last lit one, and round a wall's
/// end no farther. A wide facet blends such a corner out faintly over up to four voxels more: the most drawn there, by how
/// many voxels past the light it is, is what the worst of these scenes shows.
#[test]
#[allow(clippy::float_arithmetic)]
fn ground_past_the_light_of_a_lamp_is_lit_faintly_and_not_far() {
    const MOST: [f64; 6] = [15.0, 15.0, 15.0, 1.5, 0.75, 0.125];
    for ([x, z], walled) in [([15, 12], false), ([16, 16], false), ([13, 12], true), ([12, 13], true)] {
        let scene = |vx: i32, vy: i32, vz: i32| match [vx, vy, vz] {
            v if v == [x, 8, z] => Some(of(LAMP)),
            [vx, 8..=11, vz] if walled && vx == x + 3 && (4..=z + 1).contains(&vz) => Some(of(WALL)),
            _ => None,
        };
        let land = Land::grass(&flat, &scene);
        let sim = Lit::of(&land);
        for corners in ground(&land, [0]).into_iter().flatten() {
            for (at, light) in corners.into_iter().filter(|corner| corner.1 > 0) {
                assert!(sim.most(at, REACH) > 0, "{light} at {at:?}, lamp at {x} {z}, walled {walled}");
            }
            for (at, light) in drawn(corners, 8, true).filter(|(_, light)| *light > 0.0) {
                let fixed = at.map(|c| (c * 64.0).round() as i32);
                let past = (0..MOST.len()).find(|&past| sim.most(fixed, past as i32) > 0);
                let most = past.map_or(0.0, |past| MOST[past]);
                assert!(light <= most, "{light} at {at:?}, {past:?} past, lamp at {x} {z}, walled {walled}");
            }
        }
    }
}

/// A wall's face shows a strip over ground that fills more than half of the voxel before it, which shuts that voxel to the
/// sim's light: the strip is lit as the voxel over that ground is, and not only as a dimmer one that is
/// open beside it.
#[test]
fn a_wall_s_strip_over_ground_that_shuts_the_voxel_before_it_is_lit() {
    // It falls away from the lamp along the wall, two voxels in a cell.
    let high = |_: i32, y: i32, z: i32| ((12 - y) * Q - z * Q / 2).clamp(-30_000, 30_000) as i16;
    let walled = |x: i32, y: i32, z: i32| match [x, y, z] {
        [13, 13, 1] => Some(of(LAMP)),
        [15, _, _] if y >= 4 => Some(of(WALL)),
        _ => None,
    };
    let land = Land::grass(&high, &walled);
    let sim = Lit::of(&land);
    let scene = land.mesh(&CHUNKS, 0);
    let (mut strips, mut under) = (0, Vec::new());
    for (chunk, quads) in &scene.per_chunk {
        for &quad in quads.iter().filter(|quad| quad.is_facet() && quad.facet_cut()) {
            let at = world_triangles(*chunk, &[quad])[0];
            if at.iter().any(|p| p[0] != 15 * 64) {
                continue;
            }
            // The voxel of the wall the triangle is of, by its middle.
            let [y, z] = [1, 2].map(|k| at.iter().map(|p| p[k]).sum::<i32>().div_euclid(3 * 64));
            if !sim.solid.get([14, y, z]) || sim.solid.get([14, y + 1, z]) {
                continue;
            }
            strips += 1;
            let least = quad.facet_lights().map(|light| light & 15).into_iter().min().expect("three");
            if least < sim.seen([14, y, z]) {
                under.push(([y, z], least, sim.seen([14, y, z])));
            }
        }
    }
    assert_eq!(under, [], "where, the least light and the sim's");
    assert!(strips > 0, "the wall shows strips");
}
