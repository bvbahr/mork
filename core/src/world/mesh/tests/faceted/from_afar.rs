//! The far mesh of faceted ground: the near one's surface and light with its faces joined, closed within a chunk and to a
//! chunk drawn at any other level.

#![allow(clippy::float_arithmetic, clippy::cast_precision_loss)]

use std::ops::Range;

use super::shapes::{
    SPAN, Triangle, cross, dice, faced, facing, far_below, hillside, loft, meets, of, solid, split_unalike, unmet,
};
use super::*;
use crate::world::block::Facing;

/// A drawn triangle, its `cross`, its corners' light (sky and block light together a byte) and its block.
struct Lit {
    at: Triangle,
    cross: [f64; 3],
    lights: [u8; 3],
    block: MorkBlockId,
}

impl Lit {
    /// The sky's and the blocks' light at `p`, a point of the triangle.
    fn light(&self, p: [f64; 3]) -> [f64; 2] {
        let edge = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|k| b[k] - a[k]);
        let corners = self.at.map(|corner| corner.map(f64::from));
        let square = self.cross.iter().map(|c| c * c).sum::<f64>();
        let share = |k: usize| {
            let (e, to) = (edge(corners[(k + 1) % 3], corners[(k + 2) % 3]), edge(corners[(k + 1) % 3], p));
            let n = [e[1] * to[2] - e[2] * to[1], e[2] * to[0] - e[0] * to[2], e[0] * to[1] - e[1] * to[0]];
            (0..3).map(|i| n[i] * self.cross[i]).sum::<f64>() / square
        };
        [4, 0].map(|shift| (0..3).map(|k| share(k) * f64::from(self.lights[k] >> shift & 15)).sum())
    }
}

/// The triangles of `quads` but the ladders', and those that have no area.
fn lit(chunk: ChunkPos, quads: &[Quad]) -> Vec<Lit> {
    let mut out = Vec::new();
    for &quad in quads.iter().filter(|quad| !quad.is_ladder()) {
        let byte = |light: [u32; 3]| (light[0] << 4 | light[1]) as u8;
        let whole = world_triangles(chunk, &[quad]);
        let lights: Vec<[u8; 3]> = if quad.is_facet() {
            vec![[0, 1, 2].map(|id| byte(facet_vertex(quad, id).light))]
        } else {
            let of = [0, 1, 2, 3].map(|id| {
                byte(if quad.is_joined() { joined_vertex(quad, id).light } else { vertex(quad, id, false).light })
            });
            let mut both = vec![[of[0], of[1], of[2]], [of[2], of[1], of[3]]];
            if whole.len() == 1 {
                // The empty triangle of a joined quad's two is not among those decoded.
                let at = [0, 1, 2].map(|id| joined_vertex(quad, id).place.map(f32::to_bits));
                both.remove(usize::from(at[0] != at[1] && at[1] != at[2] && at[0] != at[2]));
            }
            both
        };
        assert_eq!(whole.len(), lights.len(), "{quad:?}");
        for (at, lights) in whole.into_iter().zip(lights) {
            let cross = cross(&at);
            if cross != [0; 3] {
                out.push(Lit { at, cross: cross.map(|c| c as f64), lights, block: quad.block() });
            }
        }
    }
    out
}

/// Two chunks side by side.
const PAIR: [ChunkPos; 2] = [ChunkPos::new(0, 0, 0), ChunkPos::new(1, 0, 0)];

/// Shapes, ladders, glass and cubes any way beside each other, in patches alike so that there is something to join, a
/// quarter to all of the voxels. Without `seen_through`, no glass, ladders or lamps.
fn mixed(salt: u32, seen_through: bool) -> impl Fn(i32, i32, i32) -> Option<Voxel> {
    move |x, y, z| {
        let own = dice([x, y, z], salt);
        // Patches of up to four voxels a side, with something else in one voxel of eight.
        let patch = dice([x.div_euclid(4), y.div_euclid(3), z.div_euclid(4)], salt + 100);
        let n = if own.is_multiple_of(8) { own / 8 } else { patch };
        let share = [2, 4, 6, 8][salt as usize % 4];
        match n % 9 {
            8 if salt % 2 == 1 => Some(Voxel::CLEARED),
            n if n >= share => None,
            _ => Some(match n / 9 % 12 {
                0 if seen_through => of(GLASS),
                1 if seen_through => of(LADDER),
                2 if seen_through => of(GRILLE),
                3 if seen_through && own.is_multiple_of(5) => of(LAMP),
                kind => solid(kind + n / 128 * 8),
            }),
        }
    }
}

/// Whether the world of `salt` stands in a hillside with holes, and not in the open.
fn is_hillside(salt: u32) -> bool {
    salt / 4 % 2 == 1
}

/// Asks `check` of worlds of `mixed`, in a hillside with what one sees through only if `seen_through`.
fn of_worlds(seen_through: bool, mut check: impl FnMut(u32, &Land<'_>)) {
    for salt in 0..16 {
        let voxel = mixed(salt, seen_through || !is_hillside(salt));
        let depth = if is_hillside(salt) { hillside } else { far_below };
        check(salt, &Land::grass(&depth, &voxel));
    }
}

/// The first of `tris` that the ray from `from` meets, and where.
fn first_met(tris: &[Lit], from: [f64; 3], toward: [f64; 3]) -> Option<(f64, &Lit)> {
    let met = tris.iter().filter_map(|lit| Some((meets(&(lit.at, lit.cross), from, toward)?, lit)));
    met.min_by(|a, b| a.0.total_cmp(&b.0))
}

/// Along any ray the far mesh begins where the near one does, of the same block and as brightly lit. Only panels and
/// ladders are left out.
#[test]
fn from_afar_a_chunk_shows_the_surface_and_the_light_it_has_near_by() {
    let (mut met, mut shaded, mut joined) = (0, 0, 0);
    of_worlds(true, |salt, land| {
        let scenes = land.mesh_levels(&PAIR, [0, 1, 2]);
        assert!(scenes.iter().all(|scene| scene.allocs == 0));
        let tris = scenes.each_ref().map(|scene| -> Vec<Lit> {
            scene.per_chunk.iter().flat_map(|(at, quads)| lit(*at, quads)).filter(|lit| lit.block != PANEL).collect()
        });
        let far = &scenes[1].per_chunk;
        assert!(far.iter().zip(&scenes[2].per_chunk).all(|(one, two)| one.1 == two.1), "{salt}: both far levels alike");
        assert!(far.iter().flat_map(|(_, quads)| quads).all(|q| !q.is_ladder()), "{salt}");
        // In a hillside a panel may own a sliver of the ground.
        let panels = far.iter().flat_map(|(_, quads)| quads).filter(|quad| quad.block() == PANEL).count();
        assert!(panels == 0 || is_hillside(salt), "{salt}: {panels} quads of panels");
        joined += far.iter().flat_map(|(_, quads)| quads).filter(|quad| quad.is_joined()).count();
        for n in 0..500 {
            let part = |k: i32, range: u32| dice([n, k, 7], salt) % range;
            let from = [part(0, 1 << 11), part(1, 1 << 10), part(2, 1 << 10)].map(|c| f64::from(c) + 0.5 - 1.0 / 32.0);
            let way = [3, 4, 5].map(|k| f64::from(part(k, 60_001)) - 30_000.0);
            let length = way.iter().map(|c| c * c).sum::<f64>().sqrt();
            let way = way.map(|c| c / length);
            let [near, far] = [&tris[0], &tris[1]].map(|tris| first_met(tris, from, way));
            let (Some((near_at, near)), Some((far_at, far))) = (near, far) else {
                assert!(near.is_none() && far.is_none(), "{salt}: from {from:?} toward {way:?} one alone is met");
                continue;
            };
            assert!((near_at - far_at).abs() < 0.01, "{salt}: from {from:?} toward {way:?}: {near_at}, {far_at}");
            let at = [0, 1, 2].map(|k| from[k] + near_at * way[k]);
            let lights = [near, far].map(|lit| lit.light(at));
            for (near, far) in lights[0].into_iter().zip(lights[1]) {
                assert!((near - far).abs() < 0.01, "{salt}: at {at:?} lit {near} near by and {far} from afar");
                shaded += usize::from(near.fract() > 0.1);
            }
            assert_eq!(near.block, far.block, "{salt}: at {at:?}");
            met += 1;
        }
    });
    assert!(met > 3500 && shaded > 350 && joined > 5000, "{met} met, {shaded} between two levels, {joined} joined");
}

/// The triangles of `scene`'s chunk of that number, but for the blocks `without`.
fn drawn(scene: &SceneMesh, chunk: usize, without: &[MorkBlockId]) -> Vec<Triangle> {
    let (at, quads) = &scene.per_chunk[chunk];
    let kept: Vec<Quad> = quads.iter().copied().filter(|q| !without.contains(&q.block())).collect();
    world_triangles(*at, &kept).into_iter().filter(|t| cross(t).iter().any(|&c| c != 0)).collect()
}

/// Those without what is left out from afar or is a box of its own open against a covered side.
fn walls(scene: &SceneMesh, chunk: usize) -> Vec<Triangle> {
    drawn(scene, chunk, &[POST, PANEL])
}

/// Two chunks beside each other at every pair of levels, all kinds of blocks and ground in them: no edge of one passes a
/// corner of another, within a chunk or across the border. Glass against a hillside's cut sides is left out, as there the
/// near mesh alone has such edges.
#[test]
fn no_edge_passes_a_corner_at_any_pair_of_levels() {
    let mut border = 0;
    of_worlds(false, |salt, land| {
        let scenes = land.mesh_levels(&PAIR, [0, 1, 2]);
        for (own, beside) in (0..3).flat_map(|own| (0..3).map(move |beside| (own, beside))) {
            let mut tris = drawn(&scenes[own], 0, &[PANEL]);
            tris.extend(drawn(&scenes[beside], 1, &[PANEL]));
            let split = split_unalike(&unmet(&tris));
            assert!(split.is_empty(), "{salt}: levels {own} and {beside}: {split:?}");
            let on_border = |p: &[i32; 3]| p[0] == SPAN;
            border += tris.iter().filter(|t| t.iter().filter(|p| on_border(p)).count() == 2).count();
        }
        assert!(scenes.iter().flat_map(|scene| &scene.per_chunk).all(|(_, quads)| quads.len() <= MAX_QUADS));
    });
    assert!(border > 5000, "{border} faces meet the border");
}

/// A post's sides are lit by lamps on two sides of it, straight up along some of them and not along others: they are
/// joined alike, so that no corner of one lies on the edge of the next.
#[test]
fn the_sides_of_a_post_are_split_alike() {
    let mut joined = 0;
    for (posts, lamps) in [(2, [[1, 0, 0], [-1, 2, 0]]), (4, [[1, 0, 0], [-1, 2, 0]]), (4, [[3, 1, 0], [3, 1, 0]])] {
        // At every height in a cell, turned both ways.
        for (up, turned) in (0..4).flat_map(|up| [(up, false), (up, true)]) {
            let voxel = |x: i32, y: i32, z: i32| {
                let at = if turned { [z - 8, y - 4 - up, x - 8] } else { [x - 8, y - 4 - up, z - 8] };
                let is_post = at[0] == 0 && at[2] == 0 && (0..posts).contains(&at[1]);
                if is_post { Some(of(POST)) } else { lamps.contains(&at).then(|| of(LAMP)) }
            };
            let [near, far] = Land::grass(&far_below, &voxel).mesh_levels(&[ChunkPos::new(0, 0, 0)], [0, 1]);
            let [near, far] = [near, far].map(|scene| drawn(&scene, 0, &[LAMP]));
            for tris in [&near, &far] {
                let open = unmet(tris);
                assert!(open.is_empty(), "{posts} posts, {lamps:?}, {up} up, turned {turned}: {open:?}");
            }
            joined += near.len() - far.len();
        }
    }
    assert!(joined > 0, "no post was joined to the next");
}

/// A roof, its gables and a hole in it, over a chunk's corner at every place of two chunks: the border keeps its corners
/// wherever the house lies, whole and with holes.
#[test]
fn a_house_meets_itself_across_a_border_at_every_offset() {
    let mut chunks_joined = 0;
    for along in 0..EDGE as i32 {
        for gone in [None, Some([5, 7, 7]), Some([3, 3, 6])] {
            let house = loft(gone);
            // Up and along with it, so that every height is met too.
            let up = along * 5 % 12;
            let voxel = |x: i32, y: i32, z: i32| house(x - along, y - up + 2, z);
            let scenes = Land::grass(&far_below, &voxel).mesh_levels(&PAIR, [0, 1, 2]);
            for (own, beside) in (0..3).flat_map(|own| (0..3).map(move |beside| (own, beside))) {
                let mut tris = walls(&scenes[own], 0);
                tris.extend(walls(&scenes[beside], 1));
                let open = unmet(&tris);
                assert!(open.is_empty(), "{along} {gone:?}: levels {own} and {beside}: {open:?}");
            }
            chunks_joined += usize::from(scenes[1].per_chunk.iter().all(|(_, quads)| quads.len() > 1));
        }
    }
    assert!(chunks_joined > 24, "{chunks_joined}");
}

/// A picture's sides in pixels, and the parts of a pixel that a rasteriser rounds corners to.
const PICTURE: [usize; 2] = [240, 180];
const SUBPIXELS: f32 = 256.0;

/// How many more fronts than backs of `tris` lie on each pixel's middle, seen from `eye` toward `at`, both in metres. A
/// pixel on an edge is of one side of it, as the graphics card has it.
fn fronts_over_backs(tris: &[Triangle], eye: [f32; 3], at: [f32; 3]) -> Vec<(i32, bool)> {
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let unit = |a: [f32; 3]| a.map(|c| c / dot(a, a).sqrt());
    let ahead = unit(std::array::from_fn(|k| at[k] - eye[k]));
    let right = unit([-ahead[2], 0.0, ahead[0]]);
    let up = [
        right[1] * ahead[2] - right[2] * ahead[1],
        right[2] * ahead[0] - right[0] * ahead[2],
        right[0] * ahead[1] - right[1] * ahead[0],
    ];
    let [wide, high] = PICTURE;
    let onto = |corner: [i32; 3]| -> [i64; 2] {
        let seen: [f32; 3] = std::array::from_fn(|k| corner[k] as f32 / 128.0 - eye[k]);
        let depth = dot(seen, ahead);
        assert!(depth > 0.1, "behind the eye");
        // A picture about 17 degrees wide.
        [(dot(seen, right), wide), (dot(seen, up), high)]
            .map(|(off, size)| ((off / depth * 800.0 + size as f32 / 2.0) * SUBPIXELS).round() as i64)
    };
    let mut out = vec![(0, false); wide * high];
    for tri in tris {
        let [a, mut b, mut c] = tri.map(onto);
        let twice = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if twice == 0 {
            continue;
        }
        if twice < 0 {
            std::mem::swap(&mut b, &mut c);
        }
        let pixels = |k: usize| {
            let (low, high) = (a[k].min(b[k]).min(c[k]) >> 8, a[k].max(b[k]).max(c[k]) >> 8);
            low.clamp(0, PICTURE[k] as i64)..(high + 1).clamp(0, PICTURE[k] as i64)
        };
        for (x, y) in pixels(1).flat_map(|y| pixels(0).map(move |x| (x, y))) {
            let middle = [x, y].map(|c| c * 256 + 128);
            let is_in = [(a, b), (b, c), (c, a)].into_iter().all(|(p, q)| {
                let side = (q[0] - p[0]) * (middle[1] - p[1]) - (q[1] - p[1]) * (middle[0] - p[0]);
                side > 0 || side == 0 && (q[1] < p[1] || q[1] == p[1] && q[0] > p[0])
            });
            if is_in {
                let pixel = &mut out[y as usize * wide + x as usize];
                *pixel = (pixel.0 + if twice > 0 { 1 } else { -1 }, true);
            }
        }
    }
    out
}

/// A picture of a house over a chunk's border, half of it drawn at one level and half at another, shows nothing through
/// it wherever the eye moves: on every pixel as many faces are turned to the eye as away from it.
#[test]
fn no_pixel_shows_through_a_house_as_the_eye_moves() {
    for gone in [None, Some([5, 7, 7])] {
        let house = loft(gone);
        let voxel = |x: i32, y: i32, z: i32| house(x - 8, y, z);
        let scenes = Land::grass(&far_below, &voxel).mesh_levels(&PAIR, [0, 1]);
        let mut house = 0;
        for (n, (own, beside)) in (0..60).flat_map(|n| [(0, 1), (1, 0), (1, 1)].map(|levels| (n, levels))) {
            let mut tris = walls(&scenes[own], 0);
            tris.extend(walls(&scenes[beside], 1));
            // Round the house and up and down, by steps that fall nowhere twice.
            let (round, up) = (n as f32 * 0.61, 9.0 + 7.0 * (n as f32 * 0.37).sin());
            let middle = [8.0, 3.0, 4.0];
            let eye = [middle[0] + 38.0 * round.cos(), up, middle[2] + 38.0 * round.sin()];
            for (at, (over, covered)) in fronts_over_backs(&tris, eye, middle).into_iter().enumerate() {
                let pixel = [at % PICTURE[0], at / PICTURE[0]];
                assert_eq!(over, 0, "{gone:?}, levels {own} and {beside}: open at {pixel:?} from {eye:?}");
                house += usize::from(covered);
            }
        }
        assert!(house > 500_000, "the house covers {house} pixels");
    }
}

/// Chunks full of what takes the most quads are drawn whole from afar and fit a worker's list.
#[test]
fn full_chunks_fit_the_list_from_afar() {
    let split = |x: i32, y: i32, z: i32| {
        let size = 1 + (dice([x, y, z], 3) % (Q as u32)) as i16;
        if (x / 4 + y / 4 + z / 4) % 2 == 0 { size } else { -size }
    };
    for (name, block) in [("cubes", WALL), ("posts", POST), ("panels", PANEL), ("slants", SLANT)] {
        for lone in [false, true] {
            let voxel = |x: i32, y: i32, z: i32| {
                let way = facing((x + 2 * z + y).rem_euclid(4) as u32);
                (!lone || (x + y + z) % 2 == 0).then(|| match block {
                    WALL | POST => of(block),
                    _ => faced(block, way),
                })
            };
            let one = [ChunkPos::new(0, 0, 0)];
            let [near, far] = Land::grass(&split, &voxel).mesh_levels(&one, [0, 1]);
            assert_eq!(far.allocs, 0, "{name}");
            let [near, far] = [near, far].map(|scene| scene.per_chunk[0].1.clone());
            assert!(far.len() <= near.len() && near.len() <= MAX_QUADS, "{name}: {} of {}", far.len(), near.len());
            assert!(store_alone(&far), "{name}");
            // Every side that shows near by does from afar, a panel's alone left out.
            let area = |quads: &[Quad]| {
                let mut of: BTreeMap<_, f64> = BTreeMap::new();
                for lit in lit(one[0], quads).iter().filter(|lit| lit.block != PANEL) {
                    let size = lit.cross.iter().map(|c| c * c).sum::<f64>().sqrt();
                    let way = lit.cross.map(|c| (c / size * 100.0).round() as i32);
                    *of.entry((lit.block, way)).or_default() += size / 2.0 / 4096.0;
                }
                of
            };
            let [near, far] = [area(&near), area(&far)];
            assert_eq!(near.keys().collect::<Vec<_>>(), far.keys().collect::<Vec<_>>(), "{name}");
            for (key, size) in near {
                assert!((size - far[&key]).abs() < 0.01, "{name} {key:?}: {size} near by, {} from afar", far[&key]);
            }
        }
    }
}

/// The kinds of block of `slate_house`, each a block of its own past the palette's.
const HOUSE_KINDS: MorkBlockId = 12;
const SLAB: MorkBlockId = 0;
const UNDER: MorkBlockId = 1;
const FOOT: MorkBlockId = 2;
const OUTER: MorkBlockId = 3;
const INNER: MorkBlockId = 4;
const FLOOR: MorkBlockId = 5;
const SILL: MorkBlockId = 6;
const WINDOW: MorkBlockId = 7;
const GABLE: MorkBlockId = 8;
const DECK: MorkBlockId = 9;
const CHIMNEY: MorkBlockId = 10;

/// The loft house that the bound on a far house was counted on: 8 by 6 m under a roof of slants, with its deck and
/// chimney, but without posts, panels and ladders. By the place of a voxel, the kind, or the way a slant rises.
fn slate_house() -> BTreeMap<[i32; 3], Result<MorkBlockId, Facing>> {
    const ROWS: [&str; 12] = [
        "##ww##BB####ww##",
        "#_________+____#",
        "#_________+____w",
        "#_________+____w",
        "#_________d____#",
        "#_________d__oL#",
        "#_________+__oL#",
        "#_________+____#",
        "#_________+____w",
        "#_________+____w",
        "#_________+____#",
        "##ww##DD####ww##",
    ];
    let mut house = BTreeMap::new();
    let mut put = |at: [i32; 3], kind: MorkBlockId| {
        house.insert(at, Ok(kind));
    };
    for (z, row) in (0..).zip(ROWS) {
        for (x, letter) in (0..).zip(row.chars()) {
            put([x, -1, z], SLAB);
            for y in -4..-1 {
                put([x, y, z], UNDER);
            }
            let spans: &[(Range<i32>, MorkBlockId)] = match letter {
                '#' => &[(0..2, FOOT), (2..6, OUTER)],
                '+' => &[(0..5, INNER), (5..6, FLOOR)],
                '_' => &[(5..6, FLOOR)],
                'w' => &[(0..1, FOOT), (1..2, SILL), (2..4, WINDOW), (4..6, OUTER)],
                'D' | 'B' => &[(4..6, OUTER)],
                'd' => &[(4..5, INNER), (5..6, FLOOR)],
                _ => &[],
            };
            for (span, kind) in spans {
                for y in span.clone() {
                    put([x, y, z], *kind);
                }
            }
            let out = if letter == 'D' { 1 } else { -1 };
            for step in (1..=2).filter(|_| matches!(letter, 'D' | 'B')) {
                put([x, -1, z + out * step], SLAB);
                put([x, -2, z + out * step], UNDER);
            }
        }
    }
    let mut slants = Vec::new();
    for (z, x) in (-1..=12).flat_map(|z| (-1..=16).map(move |x| (z, x))) {
        let inset = z.min(11 - z);
        slants.push(([x, 7 + inset, z], facing(if z < 6 { 0 } else { 2 })));
        if inset < 0 || !(0..16).contains(&x) {
            continue;
        }
        if inset == 0 {
            put([x, 6, z], OUTER);
        } else if x == 0 || x == 15 {
            for y in 6..7 + inset {
                let pane = x == 0 && (4..8).contains(&z);
                put(
                    [x, y, z],
                    if pane && y < 8 {
                        SILL
                    } else if pane && y < 10 {
                        WINDOW
                    } else {
                        GABLE
                    },
                );
            }
        }
    }
    for (x, z) in (5..14).flat_map(|x| (12..15).map(move |z| (x, z))) {
        put([x, -1, z], DECK);
        for y in -3..-1 {
            put([x, y, z], UNDER);
        }
    }
    let stack = (-4..15).flat_map(|y| if y < 5 { 4..8 } else { 5..7 }.map(move |z| (y, z)));
    let stack: Vec<_> = stack.flat_map(|(y, z)| [[16, y, z], [17, y, z]]).collect();
    house.extend(slants.into_iter().map(|(at, uphill)| (at, Err(uphill))));
    house.extend(stack.into_iter().map(|at| (at, Ok(CHIMNEY))));
    house
}

/// The records of that house from afar, whole and with holes, at sixteen of the places it can have in a chunk: the least,
/// the most and all together. They are the counts of the script that the bound was worked out with, by the same rule and
/// with the house in the air, so that no ground hides or cuts any of its faces.
#[test]
fn a_house_takes_the_quads_from_afar_that_were_counted_for_it() {
    type Gone = fn([i32; 3]) -> bool;
    let states: [(&str, Gone, [usize; 3]); 4] = [
        ("whole", |_| false, [771, 923, 13_810]),
        ("one block out", |[x, _, z]| x == 5 && z == 8, [782, 936, 14_040]),
        ("4 by 4 out", |[x, _, z]| x < 3 && (7..11).contains(&z), [767, 905, 13_686]),
        ("every second block out", |[x, _, z]| (x + z) % 2 == 0, [1222, 1352, 20_287]),
    ];
    let house = slate_house();
    for (name, gone, expected) in states {
        let counts: Vec<usize> = (0..16)
            .map(|n| {
                let place = [n % 8, 3 * n % 8, (5 * n + n / 8) % 8].map(|c| 32 + 2 * c);
                let voxel = |x: i32, y: i32, z: i32| {
                    let at = [x - place[0], y - place[1], z - place[2]];
                    match house.get(&at) {
                        Some(Ok(kind)) => Some(of(HOUSE_KINDS + kind)),
                        Some(Err(uphill)) => (!gone(at)).then(|| faced(SLANT, *uphill)),
                        // Shut in all round, so that no daylight falls on some of its faces only.
                        None => {
                            let sides = [(at[0], -4, 20), (at[1], -7, 18), (at[2], -6, 18)];
                            let inside = sides.iter().all(|&(c, low, high)| (low..=high).contains(&c));
                            (inside && sides.iter().any(|&(c, low, high)| c == low || c == high)).then(|| of(STONE))
                        }
                    }
                };
                let mut land = Land::grass(&far_below, &voxel);
                land.table.kinds = u32::from(HOUSE_KINDS + CHIMNEY + 1);
                for kind in HOUSE_KINDS..=HOUSE_KINDS + CHIMNEY {
                    land.table.blocks[usize::from(kind)] = land.table.blocks[usize::from(WALL)];
                }
                // All that one sees through shines, so that every face is lit alike.
                land.table.blocks[usize::from(HOUSE_KINDS + WINDOW)] =
                    MorkBlock { emission: MAX_LIGHT, ..land.table.blocks[usize::from(GLASS)] };
                land.table.blocks[usize::from(AIR)].emission = MAX_LIGHT;
                let mut chunks: Vec<ChunkPos> = Vec::new();
                for at in house.keys() {
                    let chunk = VoxelPos::new(at[0] + place[0], at[1] + place[1], at[2] + place[2]).chunk();
                    if !chunks.contains(&chunk) {
                        chunks.push(chunk);
                    }
                }
                let scene = land.mesh(&chunks, 1);
                let quads = scene.per_chunk.iter().flat_map(|(_, quads)| quads);
                quads.filter(|quad| quad.block() != STONE).inspect(|quad| assert!(quad.is_built())).count()
            })
            .collect();
        let told = [*counts.iter().min().expect("16"), *counts.iter().max().expect("16"), counts.iter().sum()];
        assert_eq!(told, expected, "{name}: {counts:?}");
    }
}
