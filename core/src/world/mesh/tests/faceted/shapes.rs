//! The near mesh of slants, posts and panels: what is drawn is what a ray meets, nothing is open between two faces, and
//! no light comes through a roof.

#![allow(clippy::float_arithmetic, clippy::cast_precision_loss)]

use std::collections::BTreeSet;
use std::ops::Range;

use super::super::carried_picture::{FACET_SURFACE as SURFACE, INTERIOR, Lamp, SLANT as SLOPE, Vertex};
use super::*;
use crate::movement::facets::ray::{Cast, cast};
use crate::world::block::Facing;
use crate::world::coords::VOXEL_METRES;
use crate::world::shape::SolidShape;

type Triangle = [[i32; 3]; 3];

/// 64ths of a voxel, in which the meshes' corners are told here, to a chunk's edge.
const SPAN: i32 = 16 * 64;

/// A number by a voxel's place, unlike its neighbours'.
fn dice([x, y, z]: [i32; 3], salt: u32) -> u32 {
    let word = (x as u32).wrapping_mul(0x9E37_79B9)
        ^ (y as u32).wrapping_mul(0x85EB_CA6B)
        ^ (z as u32).wrapping_mul(0xC2B2_AE35);
    let word = (word ^ salt.wrapping_mul(0x27D4_EB2F)).wrapping_mul(0x2545_F491);
    (word ^ word >> 15).wrapping_mul(0xC2B2_AE35) >> 12
}

fn facing(turns: u32) -> Facing {
    Facing::of_turns(turns as u8 % 4).expect("a quarter")
}

fn of(block: MorkBlockId) -> Voxel {
    Voxel::square(block).expect("fits")
}

fn faced(block: MorkBlockId, way: Facing) -> Voxel {
    Voxel::new(block, RampMode::Faced(way)).expect("fits")
}

/// One of the solids, any way it lies.
fn solid(n: u32) -> Voxel {
    match n % 8 {
        0..=3 => faced(SLANT, facing(n / 8)),
        4 => of(POST),
        5 => faced(PANEL, facing(n / 8)),
        6 => of(WALL),
        _ => of(STONE),
    }
}

/// Whole ground far under what is built.
fn far_below(_: i32, y: i32, _: i32) -> i16 {
    ((-40 - y) * Q).clamp(-20_000, 20_000) as i16
}

/// Ground that slopes through the chunks both ways.
fn hillside(x: i32, y: i32, z: i32) -> i16 {
    ((7 - y) * Q + (x - 8) * (Q / 3) + (z - 5) * (Q / 5)) as i16
}

struct World(BTreeMap<ChunkPos, ChunkGround>);

impl Ground for World {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        self.0.get(&at)
    }
}

/// Triangles close by each other, and the box they lie in, so that a ray need not try each of the scene.
struct Clump {
    low: [i32; 3],
    high: [i32; 3],
    /// Each with its `cross`, which every ray is asked against.
    tris: Vec<(Triangle, [f64; 3])>,
}

impl Clump {
    /// All of `tris`, by the four voxels a side that their first corner is in.
    fn all(tris: impl Iterator<Item = Triangle>) -> Vec<Self> {
        let mut out = BTreeMap::new();
        for t in tris {
            let clump = out.entry(t[0].map(|c| c.div_euclid(4 * 64))).or_insert_with(|| Self {
                low: t[0],
                high: t[0],
                tris: Vec::new(),
            });
            for corner in t {
                clump.low = std::array::from_fn(|k| clump.low[k].min(corner[k]));
                clump.high = std::array::from_fn(|k| clump.high[k].max(corner[k]));
            }
            clump.tris.push((t, cross(&t).map(|c| c as f64)));
        }
        out.into_values().collect()
    }

    /// Whether the ray comes within a 64th of the box: what `meets` lets it miss a triangle by is far less.
    fn is_near(&self, from: [f64; 3], toward: [f64; 3]) -> bool {
        let (mut enters, mut leaves) = (0.0_f64, f64::MAX);
        for k in 0..3 {
            let sides = [f64::from(self.low[k]) - 1.0 - from[k], f64::from(self.high[k]) + 1.0 - from[k]];
            if toward[k] == 0.0 {
                if sides[0] > 0.0 || sides[1] < 0.0 {
                    return false;
                }
                continue;
            }
            let [a, b] = sides.map(|side| side / toward[k]);
            enters = enters.max(a.min(b));
            leaves = leaves.min(a.max(b));
        }
        enters <= leaves
    }
}

struct Scene {
    ground: World,
    chunks: Vec<ChunkPos>,
    tris: Vec<Clump>,
    /// `tris` without those of posts and panels.
    whole: Vec<Triangle>,
    quads: Vec<Quad>,
}

/// Two chunks side by side, meshed, and the ground round them.
fn scene(depth: &impl Fn(i32, i32, i32) -> i16, voxel: &impl Fn(i32, i32, i32) -> Option<Voxel>) -> Scene {
    let chunks = vec![ChunkPos::new(0, 0, 0), ChunkPos::new(1, 0, 0)];
    let land = Land::grass(depth, voxel);
    let mut ground = BTreeMap::new();
    for (x, y, z) in (-1..=2).flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| (x, y, z)))) {
        let at = ChunkPos::new(x, y, z);
        ground.insert(at, land.chunk(at).ground.clone());
    }
    let out = land.mesh(&chunks, 0);
    assert_eq!(out.allocs, 0);
    // The strip of a cut side ends in a triangle of no area.
    let area = |t: &Triangle| cross(t).iter().any(|&c| c != 0);
    // A post's or a panel's side against a covered one is left out and its box stays open there, against a face that
    // is drawn whole behind it.
    let whole = out.per_chunk.iter().flat_map(|(at, quads)| {
        let filling: Vec<Quad> = quads.iter().copied().filter(|q| ![POST, PANEL].contains(&q.block())).collect();
        world_triangles(*at, &filling)
    });
    let whole = whole.filter(area).collect();
    let quads = out.per_chunk.into_iter().flat_map(|(_, quads)| quads).collect();
    Scene { ground: World(ground), chunks, tris: Clump::all(out.tris.into_iter().filter(area)), whole, quads }
}

fn cross(t: &Triangle) -> [i64; 3] {
    let edge = |k: usize| [0, 1, 2].map(|i| i64::from(t[k][i] - t[0][i]));
    let (a, b) = (edge(1), edge(2));
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// How far along `toward` from `from` the ray meets the front of `t`, whose `cross` is `n`, by the length of `toward`.
fn meets(&(t, n): &(Triangle, [f64; 3]), from: [f64; 3], toward: [f64; 3]) -> Option<f64> {
    let dot = |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| a[k] * b[k]).sum::<f64>();
    let down = dot(n, toward);
    if down >= 0.0 {
        return None;
    }
    let corner = |k: usize| t[k].map(f64::from);
    let along = dot(n, [0, 1, 2].map(|k| corner(0)[k] - from[k])) / down;
    let at = [0, 1, 2].map(|k| from[k] + along * toward[k]);
    let inside = (0..3).all(|k| {
        let (a, b) = (corner(k), corner((k + 1) % 3));
        let (e, p) = ([0, 1, 2].map(|i| b[i] - a[i]), [0, 1, 2].map(|i| at[i] - a[i]));
        let side = [e[1] * p[2] - e[2] * p[1], e[2] * p[0] - e[0] * p[2], e[0] * p[1] - e[1] * p[0]];
        dot(side, n) >= -1e-6 * dot(n, n)
    });
    (along >= 0.0 && inside).then_some(along)
}

/// How far the ray from `from`, in 64ths, goes before it meets the ground, and before what is drawn of it; as far as
/// it stays in the chunks where it meets neither. `None` where it begins inside.
fn both_ways(scene: &Scene, from: [f64; 3], toward: [i16; 3]) -> Option<(f64, f64)> {
    let way = toward.map(f64::from);
    let length = way.iter().map(|c| c * c).sum::<f64>().sqrt();
    let way = way.map(|c| c / length);
    let high = [2 * SPAN, SPAN, SPAN];
    let leaves = (0..3).filter(|&k| way[k] != 0.0).map(|k| {
        let side = if way[k] > 0.0 { f64::from(high[k]) } else { 0.0 };
        (side - from[k]) / way[k]
    });
    let reach = leaves.fold(f64::MAX, f64::min);
    let metres = f64::from(VOXEL_METRES) / 64.0;
    let start = MorkPosition::at_metres(from.map(|c| c * metres)).expect("a place");
    let met = match cast(&start, toward, (reach * metres) as f32, &scene.ground) {
        Cast::Hit(hit) if hit.before.is_none() && hit.distance == 0.0 => return None,
        Cast::Hit(hit) => f64::from(hit.distance) / metres,
        Cast::Miss => reach,
        Cast::Unheld(at) => panic!("not held at {at:?}"),
    };
    let near = scene.tris.iter().filter(|clump| clump.is_near(from, way)).flat_map(|clump| &clump.tris);
    let drawn = near.filter_map(|t| meets(t, from, way)).fold(reach, f64::min);
    Some((met, drawn))
}

/// Places in the open and ways to look from them, `count` of them.
fn looks(scene: &Scene, salt: u32, count: usize) -> Vec<([f64; 3], [i16; 3], f64, f64)> {
    let mut out = Vec::new();
    let mut n = 0;
    while out.len() < count {
        n += 1;
        let part = |k: i32, range: u32| dice([n, k, 0], salt) % range;
        // Odd parts, so that no ray lies in a voxel's or a shape's side.
        let from = [part(0, 1 << 11), part(1, 1 << 10), part(2, 1 << 10)].map(|c| f64::from(c) + 0.5 - 1.0 / 32.0);
        let toward = [3, 4, 5].map(|k| (part(k, 60_001) as i32 - 30_000) as i16);
        if toward == [0; 3] {
            continue;
        }
        if let Some((met, drawn)) = both_ways(scene, from, toward) {
            out.push((from, toward, met, drawn));
        }
    }
    out
}

/// Edges that no other face of theirs meets, each with the way it is walked.
fn unmet(tris: &[Triangle]) -> Vec<([i32; 3], [i32; 3])> {
    let mut walked: BTreeMap<([i32; 3], [i32; 3]), i32> = BTreeMap::new();
    for t in tris {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            *walked.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
        }
    }
    let high = [2 * SPAN, SPAN, SPAN];
    let on_rim = |a: [i32; 3], b: [i32; 3]| (0..3).any(|k| a[k] == b[k] && (a[k] == 0 || a[k] == high[k]));
    let open = walked.into_iter().filter(|&((a, b), way)| way != 0 && !on_rim(a, b));
    open.map(|((a, b), way)| if way > 0 { (a, b) } else { (b, a) }).collect()
}

/// An edge from one corner to the next, in 64ths.
type Edge = ([i32; 3], [i32; 3]);

/// Pairs of unmet edges along one line that run opposite ways past each other, with their ends apart: one is split
/// where the other is not, and the rasteriser may leave the sky between the two. A crossing a 64th from a corner is
/// split from it on some faces and rounded to it on others, among cubes too, which leaves no more than that hair.
fn split_unalike(edges: &[Edge]) -> Vec<[Edge; 2]> {
    let mut lines: BTreeMap<(usize, i32, i32), Vec<Edge>> = BTreeMap::new();
    for &(a, b) in edges {
        let across: Vec<usize> = (0..3).filter(|&k| a[k] == b[k]).collect();
        if let [u, v] = across[..] {
            lines.entry((3 - u - v, a[u], a[v])).or_default().push((a, b));
        }
    }
    let mut out = Vec::new();
    for ((axis, ..), edges) in lines {
        for (n, &(a, b)) in edges.iter().enumerate() {
            for &(c, d) in &edges[n + 1..] {
                let opposite = (a[axis] < b[axis]) != (c[axis] < d[axis]);
                let span = |a: [i32; 3], b: [i32; 3]| [a[axis].min(b[axis]), a[axis].max(b[axis])];
                let ([low, high], [low_too, high_too]) = (span(a, b), span(c, d));
                let past = high.min(high_too) - low.max(low_too) > 1;
                let alike = (low - low_too).abs() <= 1 && (high - high_too).abs() <= 1;
                if opposite && past && !alike {
                    out.push([(a, b), (c, d)]);
                }
            }
        }
    }
    out
}

/// Slants, posts, panels and cubes any way beside each other, a quarter to all of the voxels: along any ray what is
/// drawn begins where the solid does, to the ray's own exactness, and nothing is split where its neighbour is not.
#[test]
fn what_is_drawn_of_shapes_is_what_a_ray_meets() {
    let mut met_something = 0;
    for salt in 0..8 {
        let share = [2, 4, 6, 8][salt as usize % 4];
        let voxel = |x: i32, y: i32, z: i32| {
            let n = dice([x, y, z], salt);
            // The hole a ray begins in, in the densest.
            let hole = (x + 2 * y + 3 * z).rem_euclid(5) == 0;
            (n % 8 < share && !(share == 8 && hole)).then(|| solid(n / 8))
        };
        let scene = scene(&far_below, &voxel);
        assert_eq!(scene.chunks.len(), 2);
        for (from, toward, met, drawn) in looks(&scene, salt, 1500) {
            assert!(
                (met - drawn).abs() < 0.05,
                "{salt}: from {from:?} toward {toward:?}, met at {met}, drawn at {drawn}"
            );
            met_something += 1;
        }
        let split = split_unalike(&unmet(&scene.whole));
        assert!(split.is_empty(), "{salt}: {split:?}");
    }
    assert_eq!(met_something, 12_000);
}

/// The same in ground that slopes through them, whose crossings are rounded to 64ths: what misses there by a hair is
/// met a hair beside.
#[test]
fn shapes_in_a_hillside_are_drawn_as_a_ray_meets_them() {
    let mut beside = 0;
    for salt in 20..26 {
        let voxel = |x: i32, y: i32, z: i32| {
            let n = dice([x, y, z], salt);
            match n % 8 {
                0..=2 => Some(solid(n / 8)),
                3 => Some(Voxel::CLEARED),
                _ => None,
            }
        };
        let scene = scene(&hillside, &voxel);
        for (from, toward, met, drawn) in looks(&scene, salt, 1500) {
            let near = |(met, drawn): (f64, f64)| (met - drawn).abs() < 3.0;
            if near((met, drawn)) {
                continue;
            }
            beside += 1;
            let shifted = (0..27).filter_map(|n| {
                let by = [n % 3 - 1, n / 3 % 3 - 1, n / 9 - 1].map(|c| f64::from(c) * 2.0);
                both_ways(&scene, [0, 1, 2].map(|k| from[k] + by[k]), toward)
            });
            let found = shifted.filter(|&two| near(two)).count();
            assert!(found >= 14, "{salt}: from {from:?} toward {toward:?}, met at {met}, drawn at {drawn}");
        }
        let split = split_unalike(&unmet(&scene.whole));
        assert!(split.is_empty(), "{salt}: {split:?}");
    }
    assert!(beside < 90, "{beside} of 9,000 rays miss by a hair");
}

/// A loft: a floor, two gable walls of cubes and a roof of slants one course thick that rises from both eaves to a
/// ridge, two courses of cubes under the eaves. `gone` is broken out.
fn loft(gone: Option<[i32; 3]>) -> impl Fn(i32, i32, i32) -> Option<Voxel> {
    move |x, y, z| {
        if gone == Some([x, y, z]) || !(3..13).contains(&z) || !(3..13).contains(&x) {
            return None;
        }
        // From the eaves on either side.
        let (in_from, up) = if x < 8 { (x - 3, facing(1)) } else { (12 - x, facing(3)) };
        let roof = 5 + in_from;
        match y {
            2 => Some(of(STONE)),
            3 | 4 if in_from == 0 || z == 3 || z == 12 => Some(of(WALL)),
            _ if y == roof => Some(faced(SLANT, up)),
            _ if y > 2 && y < roof && (z == 3 || z == 12) => Some(of(WALL)),
            _ => None,
        }
    }
}

/// Whether the point, in 64ths, lies in the loft's own room or on its sides.
fn in_the_loft(at: [i32; 3]) -> bool {
    let [x, y, z] = at;
    let from_eaves = (x - 3 * 64).min(13 * 64 - x);
    (4 * 64..=12 * 64).contains(&z) && y >= 3 * 64 && from_eaves >= 64 && y <= 5 * 64 + from_eaves - 64
}

/// A face's corners, the way it looks and its corners' light.
type LitFace = (Vec<[i32; 3]>, [i64; 3], Vec<u8>);

/// Of each face of the loft's scene, its corners, the way it looks and its corners' light.
fn lit_faces(scene: &Scene) -> Vec<LitFace> {
    let mut out = Vec::new();
    // The first chunk alone holds it.
    for &quad in scene.quads.iter().filter(|q| q.block() != GRASS) {
        if quad.is_facet() {
            let at = [0, 1, 2].map(|id| facet_vertex(quad, id).place.map(|c| (c * 64.0).round() as i32));
            out.push((at.to_vec(), cross(&at), quad.facet_lights().to_vec()));
        } else {
            let of = [0, 1, 2, 3].map(|id| vertex(quad, id, false));
            let at = of.each_ref().map(|v| [v.at[0] * 4, v.at[1] * 4 + v.rise, v.at[2] * 4].map(|c| c as i32));
            let way = [[at[0], at[1], at[2]], [at[2], at[1], at[3]]].map(|t| cross(&t));
            let way = if way[0] == [0; 3] { way[1] } else { way[0] };
            out.push((at.to_vec(), way, of.iter().map(|v| (v.light[0] << 4 | v.light[1]) as u8).collect()));
        }
    }
    out
}

/// At noon the roof is lit all over alike and the shut room not at all; one slant out lights it.
#[test]
fn a_roof_of_slants_keeps_the_light_out_of_the_loft() {
    let sky = |light: u8| light >> 4;
    let shut = scene(&far_below, &loft(None));
    let (mut inside, mut slopes) = (0, 0);
    for (corners, way, lights) in lit_faces(&shut) {
        // Inside is what looks into the room.
        let middle = [0, 1, 2].map(|k| corners.iter().map(|c| c[k]).sum::<i32>() / corners.len() as i32);
        let before = [0, 1, 2].map(|k| middle[k] + 8 * way[k].signum() as i32);
        if in_the_loft(before) && corners.iter().all(|&c| in_the_loft(c)) {
            assert!(lights.iter().all(|&light| light == 0), "a leak at {corners:?}: {lights:?}");
            inside += 1;
        }
        if way[1] > 0 && way[0] != 0 {
            assert!(lights.iter().all(|&light| sky(light) == MAX_LIGHT), "a shadow at {corners:?}: {lights:?}");
            slopes += 1;
        }
    }
    assert_eq!(slopes, 100, "ten courses of ten");
    // What two slants beside each other cover of one another's sides nobody sees.
    let cut_sides = shut.quads.iter().filter(|q| q.is_slant()).count() - slopes;
    assert_eq!(cut_sides, 20, "each course ends in one at either gable");
    assert!(inside > 150, "{inside} faces look into the room");
    // One slant out, half way up.
    let open = scene(&far_below, &loft(Some([5, 7, 7])));
    let lit = lit_faces(&open).into_iter().filter(|(corners, _, lights)| {
        corners.iter().all(|&c| in_the_loft(c)) && lights.iter().any(|&light| sky(light) > 0)
    });
    assert!(lit.count() > 100, "the room stays dark with a hole in its roof");
}

/// Two slopes in one plane have one light where they meet, whichever of the two is asked, lit from any side: no course
/// of a roof shows its joints.
#[test]
fn courses_of_one_slope_meet_in_one_light() {
    let mut joints = 0;
    let mut levels = [false; 16];
    // Each way with a chimney here and there, and with one at every turn, so that slopes end beside others that go on.
    for (turns, chimneys) in (0..4).flat_map(|turns| [97, 7, 5, 3].map(|chimneys| (turns, chimneys))) {
        let up = facing(turns);
        let voxel = |x: i32, y: i32, z: i32| {
            let (axis, positive) = up.direction();
            let along = [x, y, z][axis];
            let rise = if positive { along - 2 } else { 13 - along };
            let inside = (2..14).contains(&x) && (2..14).contains(&z);
            // Blocks stand over it here and there, chimneys go through it, and a wall bounds one half of it.
            let n = dice([x, y, z], turns + 4 * chimneys);
            match y - rise {
                1 if inside && n.is_multiple_of(chimneys) => Some(of(WALL)),
                1 if inside => Some(faced(SLANT, up)),
                0 if inside => Some(of(STONE)),
                2..=4 if inside && n.is_multiple_of(23) => Some(of(WALL)),
                2..=6 if !inside && n.is_multiple_of(2) => Some(of(WALL)),
                // A lid with holes, so that the light falls off from one voxel to the next.
                7 if !n.is_multiple_of(61) => Some(of(STONE)),
                _ => None,
            }
        };
        let scene = scene(&far_below, &voxel);
        let mut at: BTreeMap<[i32; 3], Vec<(u8, [i32; 3])>> = BTreeMap::new();
        for (corners, way, lights) in lit_faces(&scene) {
            if way[1] > 0 && way[1] == way[0].abs().max(way[2].abs()) {
                let sum = [0, 1, 2].map(|k| corners.iter().map(|c| c[k]).sum::<i32>());
                for (corner, light) in corners.iter().zip(lights) {
                    at.entry(*corner).or_default().push((light, sum));
                }
            }
        }
        for (corner, lights) in at {
            // Along the slope's own line; one beside may see past a wall between.
            let (axis, positive) = up.direction();
            for (n, &(light, sum)) in lights.iter().enumerate() {
                for &(other, across) in &lights[n + 1..] {
                    // Where a block stands on the lower slope, no one sees the two slopes side by side.
                    let mut over = [sum[0] / 256, corner[1] / 64, sum[2] / 256];
                    over[axis] = corner[axis] / 64 - i32::from(positive);
                    let hidden = voxel(over[0], over[1], over[2]).is_some();
                    if sum[2 - axis] == across[2 - axis] && !hidden {
                        assert_eq!(light, other, "at {corner:?}");
                        joints += 1;
                        levels[usize::from(light >> 4 | light & 15)] = true;
                    }
                }
            }
        }
    }
    assert!(joints > 500, "{joints}");
    assert!(levels.iter().filter(|&&seen| seen).count() > 6, "in light and shade: {levels:?}");
}

/// A slope's quad's corners in the voxels of the first chunk, with their block light, and what the fragment stage is
/// told of it.
struct LitSlope {
    corners: Vec<([f32; 3], u32)>,
    said: (u32, u32),
    piece: bool,
}

/// The slopes of the first chunk.
fn lit_slopes(land: &Land<'_>) -> Vec<LitSlope> {
    let quads = &land.mesh(&[ChunkPos::new(0, 0, 0)], 0).per_chunk[0].1;
    let of = |&quad: &Quad| {
        if quad.is_facet() {
            let of = [0, 1, 2].map(|id| facet_vertex(quad, id));
            let corners = of.iter().map(|v| (v.place, v.light[1])).collect();
            LitSlope { corners, said: (of[2].face, of[2].block), piece: true }
        } else {
            let of = [0, 1, 2, 3].map(|id| vertex(quad, id, false));
            let at = |v: &Vertex| {
                let [x, y, z] = v.at.map(|c| c as f32 / 16.0);
                [x, y + v.rise as f32 / 64.0, z]
            };
            let corners = of.iter().map(|v| (at(v), v.light[1])).collect();
            LitSlope { corners, said: (of[2].face, of[2].block), piece: false }
        }
    };
    quads.iter().map(of).filter(|slope| slope.said.1 & (INTERIOR | SURFACE | SLOPE) == INTERIOR | SLOPE).collect()
}

/// Ground that rises by `lean` eighths a voxel over `off`, or with `wall` leans by as much from the upright, out below where
/// `lean` is over 0; the way out is up and toward lower `x`.
pub(super) fn leaning(wall: bool, lean: i32, off: i32) -> impl Fn(i32, i32, i32) -> i16 {
    move |x, y, _| {
        let [x, y] = [x - 8, y - 8];
        let depth = if wall { 8 * x + lean * y } else { lean * x - 8 * y } + off;
        (depth * Q / 8).clamp(-30_000, 30_000) as i16
    }
}

/// Where on each axis `under_a_thin_crust` digs.
pub(super) const DUG_WITHIN: Range<i32> = 2..14;

/// The voxels of a tunnel dug along under the skin of the ground of `depth`, up to three wide: one voxel of ground is left
/// between it and the open, over its edges and corners too with `corners`.
pub(super) fn under_a_thin_crust(depth: &impl Fn(i32, i32, i32) -> i16, corners: bool) -> BTreeSet<[i32; 3]> {
    // What is told of each voxel lies within so many of it on each axis.
    const FAR: i32 = 4;
    const LOW: i32 = DUG_WITHIN.start - FAR;
    const SIDE: i32 = DUG_WITHIN.end + FAR - LOW;
    let land = Land::grass(depth, &|_, _, _| None);
    let index = |at: [i32; 3]| {
        let [x, y, z] = at.map(|c| c - LOW);
        (x + SIDE * (z + SIDE * y)) as usize
    };
    let mut ground = vec![false; SIDE.pow(3) as usize];
    for (y, z, x) in (0..SIDE).flat_map(|y| (0..SIDE).flat_map(move |z| (0..SIDE).map(move |x| (y, z, x)))) {
        let at = [x, y, z].map(|c| c + LOW);
        let voxel = VoxelPos::new(at[0], at[1], at[2]);
        ground[index(at)] = land.table.opaque(land.chunk(voxel.chunk()).blocks[voxel.index()].block());
    }
    // The ways of up to `far` along each axis and `most` in all.
    let ways = |far: i32, most: i32| -> Vec<[i32; 3]> {
        let side = 2 * far + 1;
        let all = (0..side.pow(3)).map(|n| [n % side - far, n / side / side - far, n / side % side - far]);
        all.filter(|by| by.iter().map(|c| c.abs()).sum::<i32>() <= most).collect()
    };
    let (beside, about) = (ways(1, if corners { 3 } else { 1 }), ways(FAR, FAR));
    let mut out = BTreeSet::new();
    let places = DUG_WITHIN.flat_map(|y| DUG_WITHIN.flat_map(move |z| DUG_WITHIN.map(move |x| [x, y, z])));
    for at in places {
        let all_shut = |ways: &[[i32; 3]]| ways.iter().all(|by| ground[index([0, 1, 2].map(|k| at[k] + by[k]))]);
        if all_shut(&beside) && !all_shut(&about) {
            out.insert(at);
        }
    }
    assert!(!out.is_empty(), "there is ground to dig");
    out
}

/// Natural ground of `depth` with what players built and dug there about the voxel `eye`, where a lamp is.
pub(super) struct Works {
    pub(super) name: String,
    pub(super) depth: Box<dyn Fn(i32, i32, i32) -> i16>,
    pub(super) built: Box<dyn Fn(i32, i32, i32) -> Option<Voxel>>,
    pub(super) eye: [i32; 3],
}

/// A slope and a wall that leans out, each with a roof on a wall, a floor against the ground, a pit, and a tunnel into it.
pub(super) fn built_and_dug() -> Vec<Works> {
    type Things = fn([i32; 3]) -> Option<MorkBlockId>;
    let things: [(&str, Things); 4] = [
        ("roof", |[x, y, z]| {
            ((y == 2 && x.abs() < 4) || (x == 3 && (-3..2).contains(&y) && z.abs() < 3)).then_some(WALL)
        }),
        ("floor", |[x, y, z]| (y == -1 && x.abs() < 4 && z.abs() < 3).then_some(WALL)),
        ("pit", |[x, y, z]| ((0..3).contains(&x) && (-4..=0).contains(&y) && (0..2).contains(&z)).then_some(AIR)),
        ("tunnel", |[x, y, z]| ((0..7).contains(&x) && (-1..1).contains(&y) && z == 0).then_some(AIR)),
    ];
    let mut out = Vec::new();
    for (name, thing) in things {
        for (ground, eye) in [("a slope", [8, 11, 8]), ("a wall that leans out", [6, 8, 8])] {
            let depth: Box<dyn Fn(i32, i32, i32) -> i16> = if ground == "a slope" {
                Box::new(|x, y, z| ((4 * x + 2 * z + 8 * (4 - y)) * Q / 8).clamp(-30_000, 30_000) as i16)
            } else {
                Box::new(leaning(true, 3, -2))
            };
            let built = move |x: i32, y: i32, z: i32| thing([x - eye[0], y - eye[1], z - eye[2]]).map(of);
            out.push(Works { name: format!("a {name} on {ground}"), depth, built: Box::new(built), eye });
        }
    }
    out
}

/// The levels a lamp in the hand floods, by voxel: none is farther from it on any axis than a level a step takes it.
pub(super) struct Levels {
    low: [i32; 3],
    /// 0 where no light is.
    of: Vec<u8>,
    lit: Vec<[i32; 3]>,
}

impl Levels {
    /// The voxels along each axis that the light may be in.
    const SIDE: i32 = 2 * LAMP_LEVEL as i32 + 1;

    fn new(eye: [i32; 3]) -> Self {
        let low = eye.map(|c| c - i32::from(LAMP_LEVEL));
        Self { low, of: vec![0; Self::SIDE.pow(3) as usize], lit: Vec::new() }
    }

    fn index(&self, at: [i32; 3]) -> Option<usize> {
        let [x, y, z] = [0, 1, 2].map(|k| at[k] - self.low[k]);
        let inside = [x, y, z].iter().all(|c| (0..Self::SIDE).contains(c));
        inside.then_some((x + Self::SIDE * (z + Self::SIDE * y)) as usize)
    }

    fn light(&mut self, at: [i32; 3], level: u8) {
        let n = self.index(at).expect("the light ends within its box");
        assert!(level > 0 && self.of[n] == 0, "a voxel is lit once");
        self.of[n] = level;
        self.lit.push(at);
    }

    /// The level at `at`, 0 where it is dark.
    pub(super) fn level(&self, at: [i32; 3]) -> u8 {
        self.index(at).map_or(0, |n| self.of[n])
    }

    /// The voxels it lights.
    pub(super) fn lit(&self) -> &[[i32; 3]] {
        &self.lit
    }
}

/// A lamp in the hand at `eye` as the sim floods its light over `land`.
pub(super) fn lamp(land: &Land<'_>, eye: [i32; 3]) -> (Lamp, Levels) {
    // The light is within a few chunks, and goes on in the one it was last in more often than not.
    let mut last = (ChunkPos::new(0, 0, 0), land.chunk(ChunkPos::new(0, 0, 0)));
    let mut opaque = |[x, y, z]: [i32; 3]| {
        let at = VoxelPos::new(x, y, z);
        if last.0 != at.chunk() {
            last = (at.chunk(), land.chunk(at.chunk()));
        }
        land.table.opaque(last.1.blocks[at.index()].block())
    };
    let mut levels = Levels::new(eye);
    levels.light(eye, LAMP_LEVEL);
    let mut wave = vec![eye];
    for level in (1..LAMP_LEVEL).rev() {
        for at in std::mem::take(&mut wave) {
            for by in ADJ {
                let to = [0, 1, 2].map(|k| at[k] + by[k]);
                if levels.level(to) == 0 && !opaque(to) {
                    levels.light(to, level);
                    wave.push(to);
                }
            }
        }
    }
    (Lamp::of(VoxelPos::new(eye[0], eye[1], eye[2]), |at| levels.level(at)), levels)
}

/// A lamp shut in behind a wall draws nothing on the slope before the wall, whose own voxel it lies a course below.
#[test]
fn a_carried_lamp_lights_no_slope_through_a_wall() {
    for (turns, wall) in (0..4).flat_map(|turns| [true, false].map(|wall| (turns, wall))) {
        let up = facing(turns);
        let (axis, positive) = up.direction();
        let along = move |n: i32, y: i32| {
            let mut at = [8, y, 8];
            at[axis] += if positive { n } else { -n };
            at
        };
        let voxel = |x: i32, y: i32, z: i32| {
            let at = [x, y, z];
            let before = along(-1, 0)[axis];
            if at == along(0, 8) {
                Some(faced(SLANT, up))
            } else {
                (wall && at[axis] == before && (-2..14).contains(&y)).then(|| of(WALL))
            }
        };
        let land = Land::grass(&far_below, &voxel);
        let (lamp, levels) = lamp(&land, along(-2, 7));
        let slopes = lit_slopes(&land);
        assert!(!slopes.is_empty());
        for slope in slopes {
            for (p, _) in slope.corners {
                let drawn = lamp.drawn(slope.said, p);
                if wall {
                    assert_eq!(drawn, 0.0, "{turns} at {p:?}: through the wall");
                } else {
                    let own = [along(-1, 8), along(0, 9)].map(|at| levels.level(at));
                    assert!(own.into_iter().all(|own| own > 0 && drawn >= f32::from(own)), "{turns} at {p:?}: {drawn}");
                }
            }
        }
    }
}

/// A lamp in the hand draws a slope no brighter than the same lamp set down there lights its mesh, whatever stands
/// round it, and never darker than the voxels over and before it are lit.
#[test]
fn a_carried_lamp_lights_a_slope_as_one_that_stands_there() {
    let (mut dimmer, mut lit, mut pieces) = (0, 0, 0);
    for salt in 0..24 {
        let up = facing(salt);
        let (axis, positive) = up.direction();
        let eye = [4 + salt as i32 % 5, 6 + salt as i32 % 3, 9 - salt as i32 % 4];
        let voxel = |x: i32, y: i32, z: i32| {
            if [x, y, z] == eye {
                return Some(of(LAMP));
            }
            let along = [x, y, z][axis];
            let rise = if positive { along } else { 15 - along };
            let n = dice([x, y, z], salt);
            match y - rise {
                0 if !n.is_multiple_of(4) => Some(faced(SLANT, up)),
                -3..=4 if n.is_multiple_of(3) => Some(of(if n.is_multiple_of(2) { WALL } else { STONE })),
                -3..=4 if n.is_multiple_of(7) => Some(faced(SLANT, facing(n / 7))),
                -3..=4 => Some(of(AIR)),
                _ => None,
            }
        };
        let depth = if salt % 2 == 0 { far_below } else { hillside };
        let land = Land::grass(&depth, &voxel);
        let (lamp, levels) = lamp(&land, eye);
        for slope in lit_slopes(&land) {
            let middle = [0, 1, 2].map(|k| {
                let of = &slope.corners;
                (of.iter().map(|(p, _)| p[k]).sum::<f32>() / of.len() as f32).floor() as i32
            });
            pieces += usize::from(slope.piece);
            for &(p, stands) in &slope.corners {
                let drawn = lamp.drawn(slope.said, p);
                assert!(drawn <= stands as f32 + 0.02, "{salt} {middle:?} at {p:?}: {drawn}, and {stands} set down");
                dimmer += usize::from(drawn + 0.02 < stands as f32);
                lit += usize::from(drawn > 0.0);
            }
            let turns = slope.said.1 >> 23 & 3;
            let (axis, positive) = facing(turns).direction();
            let mut before = middle;
            before[axis] -= if positive { 1 } else { -1 };
            let over = [middle[0], middle[1] + 1, middle[2]];
            let own = [before, over].map(|at| levels.level(at)).into_iter().max();
            let p = [0, 1, 2].map(|k| slope.corners[..3].iter().map(|(p, _)| p[k]).sum::<f32>() / 3.0);
            let drawn = lamp.drawn(slope.said, p);
            assert!(drawn >= f32::from(own.expect("two")) - 0.02, "{salt} {middle:?}: {drawn} under {own:?}");
        }
    }
    assert!(lit > 2000 && pieces > 20 && dimmer < lit / 4, "{lit} {pieces} {dimmer}");
}

/// Chunks full of what takes the most triangles of the shapes, on ground that splits their edges, fit the list.
#[test]
fn chunks_full_of_shapes_fit_a_worker_s_list() {
    let split = |x: i32, y: i32, z: i32| {
        let size = 1 + (dice([x, y, z], 3) % (Q as u32)) as i16;
        if (x / 4 + y / 4 + z / 4) % 2 == 0 { size } else { -size }
    };
    for (name, block) in [("posts", POST), ("panels", PANEL), ("slants", SLANT)] {
        for lone in [false, true] {
            let voxel = |x: i32, y: i32, z: i32| {
                let way = facing((x + 2 * z + y).rem_euclid(4) as u32);
                (!lone || (x + y + z) % 2 == 0).then(|| if block == POST { of(POST) } else { faced(block, way) })
            };
            let one = [ChunkPos::new(0, 0, 0)];
            let out = mesh_scene(&one, &split, &|_, _, _| GRASS, &voxel, 0);
            let quads = &out.per_chunk[0].1;
            assert_eq!(out.allocs, 0, "{name}");
            assert!(quads.len() > VOLUME && quads.len() <= MAX_QUADS, "{name}: {}", quads.len());
            assert!(store_alone(quads), "{name}");
        }
    }
}

/// A shape's own faces say what they are: the slope of a slant is no old slope, which a page would be told of.
#[test]
fn a_slant_s_quads_are_no_slope_of_the_ground() {
    for way in (0..4).map(facing) {
        let voxel = |x: i32, y: i32, z: i32| ([x, y, z] == [5, 5, 5]).then(|| faced(SLANT, way));
        let quads = scene(&far_below, &voxel).quads;
        assert_eq!(quads.len(), 5, "a bottom, a back, two sides and a slope");
        assert_eq!(quads.iter().filter(|q| q.is_slant()).count(), 3);
        for quad in quads {
            assert!(!quad.is_sloped() && !quad.is_facet() && !quad.is_ladder() && quad.is_built());
            assert_eq!((quad.block(), quad.level(), quad.is_slid()), (SLANT, 0, false));
            let mut finished = quad;
            finished.with_finish(5, 2, None);
            assert_eq!((finished.tone(), finished.dirt(), finished.is_slant()), (5, 2, quad.is_slant()));
            assert_eq!(
                world_triangles(ChunkPos::new(0, 0, 0), &[finished]),
                world_triangles(ChunkPos::new(0, 0, 0), &[quad])
            );
        }
    }
    assert_eq!(SolidShape::all().count(), 9);
}

/// A chunk drawn coarse beside one drawn fine: its wall keeps the faces that the shapes over there leave open, lit as
/// what stands there is, and drops those a slant's bottom or back covers.
#[test]
fn a_coarse_wall_shows_against_shapes_that_leave_it_open() {
    let origin = [ChunkPos::new(0, 0, 0)];
    // Four voxels a side against each of the chunk's sides.
    let patch = |out: usize, positive: bool, depth: i32, at: [i32; 3]| {
        let along = if positive { at[out] - 15 } else { -at[out] };
        (0..3).all(|k| k == out || (4..8).contains(&at[k])) && along == depth
    };
    let mut shown = 0;
    for face in 0..6 {
        let (out, positive) = (face / 2, face % 2 == 1);
        // At both coarse levels, each with the faces that the patch would show of its cells.
        let faces_of = |own: Voxel, beside: Option<Voxel>| {
            let voxel = |x: i32, y: i32, z: i32| {
                let at = [x, y, z];
                // Nothing is built past the voxels beside the chunk.
                if at.iter().any(|c| !(-1..=16).contains(c)) {
                    None
                } else if (-3..=0).any(|depth| patch(out, positive, depth, at)) {
                    Some(own)
                } else {
                    beside.filter(|_| patch(out, positive, 1, at))
                }
            };
            let levels = [1, 2];
            let meshes = Land::grass(&far_below, &voxel).mesh_levels(&origin, levels);
            levels.into_iter().zip(meshes).map(move |(level, mesh)| {
                assert_eq!(mesh.allocs, 0);
                let toward = |q: &Quad| !q.is_facet() && q.level() == level && q.face() == face;
                let quads = mesh.per_chunk[0].1.iter().copied();
                let faces: Vec<_> = quads.filter(|q| q.block() == own.block() && toward(q)).collect();
                (level, faces, (4 >> level) * (4 >> level))
            })
        };
        for own in [of(WALL), faced(SLANT, facing(1))] {
            for (level, faces, cells) in faces_of(own, None) {
                assert_eq!(faces.len(), cells, "open air past face {face} at level {level}");
            }
            for (level, faces, _) in faces_of(own, Some(of(STONE))) {
                assert_eq!(faces.len(), 0, "stone past face {face} at level {level}");
            }
            for (level, faces, cells) in faces_of(own, Some(of(POST))) {
                assert_eq!(faces.len(), cells, "posts past face {face} at level {level}");
            }
            for uphill in (0..4).map(facing) {
                // The slant's bottom lies over what is under it, its back against what is behind it.
                let covers = face == 3 || uphill.direction() == (out, !positive);
                for (level, faces, cells) in faces_of(own, Some(faced(SLANT, uphill))) {
                    assert_eq!(faces.len(), if covers { 0 } else { cells }, "{uphill:?} past face {face}, {level}");
                    let sky = |q: &Quad| (0..4).all(|id| vertex(*q, id, false).light[0] > 0);
                    // Slants within the patch close each other in; those at its rim light reaches.
                    assert!(
                        covers || faces.iter().any(sky),
                        "{uphill:?} past face {face} at level {level} is drawn black"
                    );
                    shown += faces.len();
                }
            }
        }
        // Posts of one kind leave each other's coarse cubes open too.
        for (level, faces, cells) in faces_of(of(POST), Some(of(POST))) {
            assert_eq!(faces.len(), cells, "posts past posts, face {face} at level {level}");
        }
    }
    // Past each of the four sides three ways of four leave it open, and from below all four, five cells each.
    assert_eq!(shown, 2 * 5 * (4 * 3 + 4));
}
