//! The meshes the mesher makes of sloped ground, judged as they are drawn: the quads are taken as
//! the shader's copy decodes them and their edges covered from those alone.

use std::collections::{BTreeMap, BTreeSet};

use super::carried_picture::vertex;
use super::*;
use crate::world::block::{MORK_SHAPE_CUBE, MorkBlock, MorkBlockTable};
use crate::world::light::ColumnTops;
use crate::world::slope::MAX_RUN;

/// Ground that takes slopes as long as a job's cap lets them run.
const STONE: MorkBlockId = 1;
/// The same, and light passes it.
const GLASS: MorkBlockId = 2;
/// A cube that can be entered.
const MIST: MorkBlockId = 3;
const LADDER: MorkBlockId = 4;

/// The runs the crack tests are made at.
const RUNS: [u8; 3] = [1, 5, MAX_RUN];

fn table() -> MorkBlockTable {
    let block =
        |opaque, solid, shape, ramp_length| MorkBlock { opaque, emission: 0, solid, shape, ramp_length, own_slopes: 0 };
    let mut table = MorkBlockTable { kinds: 5, ..MorkBlockTable::default() };
    table.blocks[usize::from(STONE)] = block(1, 1, MORK_SHAPE_CUBE, MAX_RUN);
    table.blocks[usize::from(GLASS)] = block(0, 1, MORK_SHAPE_CUBE, MAX_RUN);
    table.blocks[usize::from(MIST)] = block(0, 0, MORK_SHAPE_CUBE, 0);
    table.blocks[usize::from(LADDER)] = block(0, 0, MORK_SHAPE_LADDER_FIRST, 0);
    table
}

fn plain(block: MorkBlockId) -> Voxel {
    Voxel::new(block, RampMode::Default).expect("a voxel")
}

fn hashed(x: i32, z: i32) -> u32 {
    (x.cast_unsigned().wrapping_mul(0x9e37_79b1) ^ z.cast_unsigned().wrapping_mul(0x85eb_ca6b))
        .wrapping_mul(0x2545_f491)
        >> 20
}

/// The height of the first open voxel over broken ground about `base`: terraces a block apart,
/// lone blocks and pits, and a wall two high.
fn height(base: i32, x: i32, z: i32) -> i32 {
    let terrace = (x.div_euclid(5) + z.div_euclid(7)).rem_euclid(3) - 1;
    let lone = match hashed(x, z) % 29 {
        0 | 1 => 1,
        2 => -2,
        _ => 0,
    };
    let wall = if x == 9 && (3..13).contains(&z) { 3 } else { 0 };
    base + terrace + lone + wall
}

/// Broken ground about `base`, of stone with patches of glass, a few cubes to enter and a shelf of
/// stone over the ground.
fn broken(base: i32) -> impl Fn(VoxelPos) -> Voxel {
    move |at| {
        let top = height(base, at.x, at.z);
        plain(if at.y < top {
            if hashed(at.x.div_euclid(3), at.z.div_euclid(3)).is_multiple_of(11) { GLASS } else { STONE }
        } else if at.y == top && hashed(at.x, at.z) % 41 == 3 {
            MIST
        } else if at.y == base + 4 && (12..20).contains(&at.x) && (14..19).contains(&at.z) {
            STONE
        } else {
            AIR
        })
    }
}

/// A world of a test's own, its chunks stored as a session's slots hold them.
struct Scene<'a> {
    table: MorkBlockTable,
    voxel: Box<dyn Fn(VoxelPos) -> Voxel + 'a>,
    slots: BTreeMap<[i32; 3], Vec<u8>>,
    tops: BTreeMap<[i32; 2], ColumnTops>,
}

/// The rows a scene has anything in.
const ROWS: std::ops::Range<i32> = -48..64;

impl<'a> Scene<'a> {
    fn new(voxel: impl Fn(VoxelPos) -> Voxel + 'a) -> Self {
        Self { table: table(), voxel: Box::new(voxel), slots: BTreeMap::new(), tops: BTreeMap::new() }
    }

    fn at(&self, x: i32, y: i32, z: i32) -> Voxel {
        (self.voxel)(VoxelPos::new(x, y, z))
    }

    fn slot(&mut self, chunk: [i32; 3]) {
        let Self { voxel, slots, .. } = self;
        slots.entry(chunk).or_insert_with(|| {
            let mut scratch = air();
            for (i, to) in scratch.iter_mut().enumerate() {
                let (x, y, z) = local_xyz(i);
                let [x, y, z] = [(x, chunk[0]), (y, chunk[1]), (z, chunk[2])].map(|(l, c)| (c << SHIFT) + l as i32);
                *to = voxel(VoxelPos::new(x, y, z));
            }
            let mut slot = vec![0; SLOT_BYTES];
            store(&scratch, &mut slot);
            slot
        });
    }

    fn column(&mut self, [cx, cz]: [i32; 2]) {
        let Self { voxel, tops, table, .. } = self;
        tops.entry([cx, cz]).or_insert_with(|| {
            std::array::from_fn(|i| {
                let (x, z) = ((cx << SHIFT) + (i % EDGE) as i32, (cz << SHIFT) + (i / EDGE) as i32);
                ROWS.rev().find(|&y| table.opaque(voxel(VoxelPos::new(x, y, z)).block())).unwrap_or(NO_TOP)
            })
        });
    }

    /// The volume and slopes of a mesh job centred on `chunk`, as `workers::mesh_chunk` makes them,
    /// with the chunks `absent` not held.
    fn job(&mut self, chunk: [i32; 3], cap: u8, absent: Option<[i32; 3]>) -> (LightVolume, Slopes) {
        let columns: [[i32; 2]; NEIGHBOUR_COLUMNS] =
            std::array::from_fn(|c| [chunk[0] + (c % 3) as i32 - 1, chunk[2] + (c / 3) as i32 - 1]);
        let around: [[i32; 3]; NEIGHBOURS] = std::array::from_fn(|n| {
            let offset = neighbour_offset(n);
            std::array::from_fn(|k| chunk[k] + offset[k])
        });
        for column in columns {
            self.column(column);
        }
        for chunk in around {
            self.slot(chunk);
        }
        let sources = around.map(|chunk| (absent != Some(chunk)).then(|| self.slots[&chunk].as_slice()));
        let centre = ChunkPos::new(chunk[0], chunk[1], chunk[2]);
        let mut volume = LightVolume::new();
        volume.begin(centre, std::array::from_fn(|c| &self.tops[&columns[c]]));
        for (n, source) in sources.iter().enumerate() {
            if let Some(source) = source {
                volume.lay(n, blocks(source), &self.table);
            }
        }
        let mut slopes = Slopes::default();
        slopes.derive(&volume, &JobGround::new(centre, sources), &self.table, cap);
        (volume, slopes)
    }

    /// The mesh of the job, lit, `level` steps coarser than every voxel.
    fn mesh(&mut self, chunk: [i32; 3], cap: u8, level: usize, absent: Option<[i32; 3]>) -> Vec<Quad> {
        let (mut volume, slopes) = self.job(chunk, if level == 0 { cap } else { 0 }, absent);
        let mut quads = Vec::with_capacity(MAX_QUADS);
        if Mesher::has_faces(&volume, &slopes) {
            volume.flood(&self.table);
            match level {
                0 => Mesher::new().mesh(&volume, &slopes, &mut quads),
                coarse => Mesher::new().mesh_coarse(&volume, coarse, &mut quads),
            }
        }
        quads
    }
}

/// A chunk's mesh in a picture: where it is, how coarse, and its quads.
struct Made {
    chunk: [i32; 3],
    level: usize,
    quads: Vec<Quad>,
}

/// Points are in `UNIT`ths of a voxel from the world's zero: a slope's corners are 64ths of a voxel,
/// and an edge is sampled at odd 16ths of its length.
const UNIT: i64 = 64 * SAMPLES * 2;
const SAMPLES: i64 = 8;

type Point = [i64; 3];

fn less(a: Point, b: Point) -> Point {
    std::array::from_fn(|k| a[k] - b[k])
}

fn cross(a: Point, b: Point) -> Point {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: Point, b: Point) -> i64 {
    (0..3).map(|k| a[k] * b[k]).sum()
}

struct Triangle {
    at: [Point; 3],
    normal: Point,
    /// The quad it is of, and its facing.
    quad: usize,
    face: usize,
}

impl Triangle {
    fn holds(&self, p: Point) -> bool {
        if dot(self.normal, less(p, self.at[0])) != 0 {
            return false;
        }
        (0..3).all(|k| {
            let edge = less(self.at[(k + 1) % 3], self.at[k]);
            dot(cross(edge, less(p, self.at[k])), self.normal) >= 0
        })
    }

    /// Whether the two lie in one plane and share some area of it.
    fn covers_some_of(&self, other: &Self) -> bool {
        if other.at.iter().any(|&p| dot(self.normal, less(p, self.at[0])) != 0) {
            return false;
        }
        // Two triangles of one plane are apart when an edge of either has the other beyond it.
        ![(self, other), (other, self)].into_iter().any(|(a, b)| {
            (0..3).any(|k| {
                let inward = cross(a.normal, less(a.at[(k + 1) % 3], a.at[k]));
                b.at.iter().all(|&p| dot(inward, less(p, a.at[k])) <= 0)
            })
        })
    }
}

/// An edge of a quad's outline.
struct Edge {
    ends: [Point; 2],
    quad: usize,
}

/// Every mesh of a picture as it is drawn.
struct Drawn<'a> {
    scene: &'a Scene<'a>,
    meshes: &'a [Made],
    triangles: Vec<Triangle>,
    edges: Vec<Edge>,
    /// By voxel, the triangles whose box meets it.
    near: BTreeMap<Point, Vec<usize>>,
    /// By voxel, the triangles of the sloped tops in it.
    tops: BTreeMap<Point, Vec<usize>>,
    /// The quads, each with its mesh.
    quads: Vec<(Quad, usize)>,
}

impl<'a> Drawn<'a> {
    fn new(scene: &'a Scene<'a>, meshes: &'a [Made]) -> Self {
        let mut drawn = Self {
            scene,
            meshes,
            triangles: Vec::new(),
            edges: Vec::new(),
            near: BTreeMap::new(),
            tops: BTreeMap::new(),
            quads: Vec::new(),
        };
        for (mesh, made) in meshes.iter().enumerate() {
            for &quad in made.quads.iter().filter(|quad| !quad.is_ladder()) {
                drawn.add(quad, mesh, made.chunk);
            }
        }
        drawn
    }

    fn add(&mut self, quad: Quad, mesh: usize, chunk: [i32; 3]) {
        let id = self.quads.len();
        self.quads.push((quad, mesh));
        let strip: [Point; 4] = std::array::from_fn(|k| {
            let v = vertex(quad, k, false);
            std::array::from_fn(|axis| {
                let lift = if axis == 1 { i64::from(v.rise) } else { 0 };
                let in_64ths = i64::from(chunk[axis]) * 16 * 64 + i64::from(v.at[axis]) * 4 + lift;
                in_64ths * (UNIT / 64)
            })
        });
        for ends in [[0, 1], [0, 2], [1, 3], [2, 3]] {
            let ends = ends.map(|k| strip[k]);
            if ends[0] != ends[1] {
                self.edges.push(Edge { ends, quad: id });
            }
        }
        for corners in [[0, 1, 2], [1, 3, 2]] {
            let at = corners.map(|k| strip[k]);
            let normal = cross(less(at[1], at[0]), less(at[2], at[0]));
            // A triangle laid flat on its diagonal draws nothing.
            if normal == [0; 3] {
                continue;
            }
            let index = self.triangles.len();
            self.triangles.push(Triangle { at, normal, quad: id, face: quad.face() });
            let ends = |of: fn(i64, i64) -> i64| -> Point {
                std::array::from_fn(|k| of(of(at[0][k], at[1][k]), at[2][k]).div_euclid(UNIT))
            };
            let (low, high) = (ends(i64::min), ends(i64::max));
            for x in low[0]..=high[0] {
                for y in low[1]..=high[1] {
                    for z in low[2]..=high[2] {
                        self.near.entry([x, y, z]).or_default().push(index);
                    }
                }
            }
            if quad.is_sloped() && quad.face() == 3 {
                let local = quad.origin();
                let voxel = std::array::from_fn(|k| i64::from(chunk[k]) * 16 + local[k] as i64);
                self.tops.entry(voxel).or_default().push(index);
            }
        }
    }

    fn near(&self, p: Point) -> impl Iterator<Item = &Triangle> {
        self.near.get(&p.map(|c| c.div_euclid(UNIT))).into_iter().flatten().map(|&index| &self.triangles[index])
    }

    /// The level the chunk holding the voxel is meshed at.
    fn level_of(&self, voxel: Point) -> usize {
        let chunk = voxel.map(|c| c.div_euclid(16) as i32);
        self.meshes.iter().find(|made| made.chunk == chunk).map_or(0, |made| made.level)
    }

    /// Whether the point, on no voxel's side, lies in the ground: in a block that cannot be entered,
    /// in a coarse cell drawn solid, or under a slope that is drawn.
    fn buried(&self, p: Point) -> bool {
        let voxel = p.map(|c| c.div_euclid(UNIT));
        let [x, y, z] = voxel.map(|c| c as i32);
        let level = self.level_of(voxel);
        if level > 0 {
            let edge = 1 << level;
            let [x0, y0, z0] = [x, y, z].map(|c| c.div_euclid(edge) * edge);
            return (y0..y0 + edge)
                .any(|y| (z0..z0 + edge).any(|z| (x0..x0 + edge).any(|x| self.scene.at(x, y, z).block() != AIR)));
        }
        if self.scene.table.solid(self.scene.at(x, y, z).block()) {
            return true;
        }
        self.tops.get(&voxel).into_iter().flatten().any(|&index| {
            let top = &self.triangles[index];
            let up = top.normal[1].signum();
            // Inside the triangle seen from above, and below its plane.
            let over = (0..3).all(|k| {
                let (a, b) = (top.at[k], top.at[(k + 1) % 3]);
                let turn = (b[0] - a[0]) * (p[2] - a[2]) - (b[2] - a[2]) * (p[0] - a[0]);
                turn * -up >= 0
            });
            over && dot(top.normal, less(p, top.at[0])) * up < 0
        })
    }

    /// Whether an eye can reach the point: some part of what touches it is open.
    fn shows(&self, p: Point) -> bool {
        (0..8).any(|corner| !self.buried(std::array::from_fn(|k| p[k] + if corner >> k & 1 == 0 { -1 } else { 1 })))
    }

    /// Whether every chunk that touches the point has its mesh in the picture, so that what would
    /// cover it is there.
    fn judged(&self, p: Point) -> bool {
        let spans: [_; 3] = std::array::from_fn(|k| {
            let edge = 16 * UNIT;
            (p[k] - 1).div_euclid(edge) as i32..=(p[k] + 1).div_euclid(edge) as i32
        });
        spans[0].clone().all(|x| {
            spans[1].clone().all(|y| spans[2].clone().all(|z| self.meshes.iter().any(|made| made.chunk == [x, y, z])))
        })
    }

    /// The points of the drawn edges that show and that no other quad covers.
    fn open(&self) -> Vec<(Point, Quad)> {
        let mut open = Vec::new();
        for edge in &self.edges {
            let [a, b] = edge.ends;
            for sample in 0..SAMPLES {
                let p: Point = std::array::from_fn(|k| a[k] + (b[k] - a[k]) / (2 * SAMPLES) * (2 * sample + 1));
                if !self.judged(p) || self.near(p).any(|t| t.quad != edge.quad && t.holds(p)) {
                    continue;
                }
                if self.shows(p) {
                    open.push((p, self.quads[edge.quad].0));
                }
            }
        }
        open
    }

    /// The vertices that show inside another quad's edge, which the rasteriser can snap off it.
    fn split_edges(&self) -> Vec<(Point, Quad, Quad)> {
        let mut by_voxel: BTreeMap<Point, Vec<&Edge>> = BTreeMap::new();
        for edge in &self.edges {
            let [a, b] = edge.ends.map(|p| p.map(|c| c.div_euclid(UNIT)));
            for x in a[0].min(b[0])..=a[0].max(b[0]) {
                for y in a[1].min(b[1])..=a[1].max(b[1]) {
                    for z in a[2].min(b[2])..=a[2].max(b[2]) {
                        by_voxel.entry([x, y, z]).or_default().push(edge);
                    }
                }
            }
        }
        let mut split = Vec::new();
        for edge in &self.edges {
            for p in edge.ends {
                for long in by_voxel.get(&p.map(|c| c.div_euclid(UNIT))).into_iter().flatten() {
                    let [a, b] = long.ends;
                    let (along, to) = (less(b, a), less(p, a));
                    let inside = cross(along, to) == [0; 3] && dot(to, along) > 0 && dot(to, along) < dot(along, along);
                    if long.quad != edge.quad && inside && self.judged(p) && self.shows(p) {
                        split.push((p, self.quads[edge.quad].0, self.quads[long.quad].0));
                    }
                }
            }
        }
        split
    }

    /// Quads of one facing over one area, of one mesh or of two.
    fn doubled(&self) -> Vec<(Quad, Quad)> {
        let mut doubled = Vec::new();
        for near in self.near.values() {
            for (i, &a) in near.iter().enumerate() {
                for &b in &near[i + 1..] {
                    let (a, b) = (&self.triangles[a], &self.triangles[b]);
                    if a.quad != b.quad && a.face == b.face && a.covers_some_of(b) {
                        doubled.push((self.quads[a.quad].0, self.quads[b.quad].0));
                    }
                }
            }
        }
        doubled
    }
}

fn assert_closed(drawn: &Drawn<'_>, what: &str) {
    let open = drawn.open();
    let first: Vec<_> = open.iter().take(4).map(|(p, quad)| (p.map(|c| c / (UNIT / 64)), quad)).collect();
    assert!(open.is_empty(), "{what}: {} points of edges are open, first (in 64ths) {first:?}", open.len());
}

/// The eight chunks about the corner at `low + 1` chunks on each axis.
fn eight(low: [i32; 3]) -> impl Iterator<Item = [i32; 3]> {
    (0..8).map(move |n| std::array::from_fn(|k| low[k] + (n >> k & 1)))
}

fn made(scene: &mut Scene<'_>, chunks: impl Iterator<Item = [i32; 3]>, cap: u8, absent: Option<[i32; 3]>) -> Vec<Made> {
    chunks
        .filter(|&chunk| absent != Some(chunk))
        .map(|chunk| Made { chunk, level: 0, quads: scene.mesh(chunk, cap, 0, absent) })
        .collect()
}

#[derive(Default, Debug)]
struct Count {
    tops: usize,
    floor_tops: usize,
    risers: usize,
    sides_left_out: usize,
}

#[test]
fn sloped_ground_leaves_no_edge_open() {
    // The ground crosses the floor at y 16, and the eight chunks meet at (16, 16, 16).
    let mut scene = Scene::new(broken(16));
    let flat: usize = made(&mut scene, eight([0; 3]), 0, None).iter().map(|made| side_faces(&made.quads)).sum();
    for run in RUNS {
        let mut count = Count::default();
        // Every neighbour of the first chunk absent in turn, the chunk itself standing for none.
        for n in 0..NEIGHBOURS {
            let offset = neighbour_offset(n);
            let absent = (offset != [0; 3]).then_some(offset);
            let meshes = made(&mut scene, eight([0; 3]), run, absent);
            if absent.is_none() {
                for quad in meshes.iter().flat_map(|made| &made.quads).filter(|quad| quad.is_sloped()) {
                    let top = quad.face() == 3;
                    count.tops += usize::from(top);
                    count.floor_tops += usize::from(top && quad.origin()[1] == 0);
                    count.risers += usize::from(!top);
                }
                count.sides_left_out = flat - meshes.iter().map(|made| side_faces(&made.quads)).sum::<usize>();
            }
            let drawn = Drawn::new(&scene, &meshes);
            let what = format!("run {run} without {absent:?}");
            assert_closed(&drawn, &what);
            let split = drawn.split_edges();
            assert!(split.is_empty(), "{what}: {} split edges, first {:?}", split.len(), split.first());
        }
        let Count { tops, floor_tops, risers, sides_left_out } = count;
        assert!(tops > 300 && floor_tops > 20 && risers > 20 && sides_left_out > 50, "run {run}: {count:?}");
    }
}

fn side_faces(quads: &[Quad]) -> usize {
    quads.iter().filter(|quad| !quad.is_sloped() && quad.face() / 2 != 1).count()
}

/// The mesh's riser of `voxel`, chunk-local, toward `face`.
fn riser(quads: &[Quad], voxel: [usize; 3], face: usize) -> Option<Quad> {
    quads
        .iter()
        .find(|quad| {
            if !quad.is_sloped() || quad.face() != face {
                return false;
            }
            let mut own = quad.origin();
            own[face / 2] -= face % 2;
            own == voxel
        })
        .copied()
}

#[test]
fn a_riser_is_hidden_by_what_is_opaque_alone() {
    // A ledge at y 8, raised by a block where x is below 8, ends at z 8 over a drop. Its cells
    // beside the raised ground slope, and `across` stands over the drop beside the first of them.
    let (voxel, across) = ([8, 9, 8], [8, 9, 9]);
    for (name, block, hides) in [
        ("air", AIR, false),
        ("mist", MIST, false),
        ("ladder", LADDER, false),
        ("glass", GLASS, false),
        ("stone", STONE, true),
    ] {
        let mut scene = Scene::new(move |at| {
            let ledge = at.z <= 8 && (at.y <= 8 || at.x < 8 && at.y == 9);
            let far = at.y <= 3;
            plain(if ledge || far {
                STONE
            } else if [at.x, at.y, at.z] == across {
                block
            } else {
                AIR
            })
        });
        let (mut volume, slopes) = scene.job([0; 3], 5, None);
        volume.flood(&scene.table);
        let mut quads = Vec::with_capacity(MAX_QUADS);
        Mesher::new().mesh(&volume, &slopes, &mut quads);
        let voxel = voxel.map(|c| c as usize);
        let found = riser(&quads, voxel, 5);
        assert_eq!(found.is_none(), hides, "{name} across: {found:?}");
        // What the riser is lit by is the voxel across, as a side face is.
        if let Some(found) = found {
            let [x, y, z] = across.map(|c| CENTRE + c as usize);
            let front = volume.light(volume_index(x, y, z));
            let lit = (0..4).map(|k| found.corner(k).light);
            assert!(
                lit.into_iter().all(|light| sky(light) >= sky(front) && block_of(light) >= block_of(front)),
                "{name}"
            );
            assert_eq!(found.facings(), 1 << 5, "{name}");
            // It stands as high as the slope's edge, where a block across that shows its own side
            // would cover the edge whatever the riser's height.
            let up: Vec<_> = (0..4).map(|k| vertex(found, k, false)).filter(|v| v.rise > 0).collect();
            assert!(matches!(&up[..], [v] if v.at[0] == 8 * 16 && v.rise == 64), "{name}: {} corners up", up.len());
        }
        // And nothing else is open where the riser is not drawn or is.
        let meshes = [Made { chunk: [0; 3], level: 0, quads }];
        assert_closed(&Drawn::new(&scene, &meshes), name);
    }
}

fn block_of(light: u8) -> u8 {
    crate::world::light::block(light)
}

#[test]
fn missing_ground_at_one_end_keeps_the_raised_side_whole() {
    // Ground at y 8, raised by a block where x is below 8, under a mesh job that does not hold the
    // chunk toward +z. At a run of 5 the corners at z 11 need none of it, those at z 12 do.
    let mut scene = Scene::new(|at| plain(if at.y <= 8 || at.y == 9 && at.x < 8 { STONE } else { AIR }));
    let meshes =
        made(&mut scene, [[0; 3], [-1, 0, 0], [1, 0, 0], [0, -1, 0], [0, 1, 0]].into_iter(), 5, Some([0, 0, 1]));
    let quads = &meshes[0].quads;
    // The cell whose edge toward the raised block goes from a whole voxel to none.
    let top = quads
        .iter()
        .find(|quad| quad.is_sloped() && quad.face() == 3 && quad.origin() == [8, 9, 11])
        .expect("the slope beside the raised block");
    let rises: [u32; 4] = std::array::from_fn(|k| vertex(*top, k, false).rise);
    let ends: BTreeSet<_> = (0..4)
        .filter(|&k| vertex(*top, k, false).at[0] == 8 * 16)
        .map(|k| (vertex(*top, k, false).at[2] / 16, rises[k]))
        .collect();
    assert_eq!(ends, BTreeSet::from([(11, 64), (12, 0)]), "the edge falls along +z");
    let side = |z| quads.iter().any(|quad| !quad.is_sloped() && quad.face() == 1 && quad.origin() == [8, 9, z]);
    assert!(side(11), "the raised side is drawn whole, as the slope hides part of it");
    assert!(!side(10), "and left out where both its corners are up");
    assert_eq!(riser(quads, [8, 9, 11], 0), None, "no riser against the opaque block");
    let drawn = Drawn::new(&scene, &meshes);
    assert_closed(&drawn, "one end down");
}

#[test]
fn a_corner_is_one_height_from_every_job() {
    // The ground crosses the floor at y 0, about the column at x 0, z 0, and a chunk beside it is
    // not held by any job.
    let mut scene = Scene::new(broken(0));
    for (run, absent) in [(1, None), (5, None), (5, Some([1, -1, 0])), (MAX_RUN, Some([-2, 0, -1]))] {
        // Each slope's corners by where they are, the voxel's floor among it, with the chunks
        // that drew them.
        let mut corners: BTreeMap<[i32; 3], (u32, BTreeSet<[i32; 3]>)> = BTreeMap::new();
        let chunks = (-2..=1).flat_map(|x| (-1..=0).flat_map(move |y| (-2..=1).map(move |z| [x, y, z])));
        for made in made(&mut scene, chunks, run, absent) {
            for quad in made.quads.iter().filter(|quad| quad.is_sloped() && quad.face() == 3) {
                for id in 0..4 {
                    let v = vertex(*quad, id, false);
                    let at = std::array::from_fn(|k| made.chunk[k] * 16 + v.at[k] as i32 / 16);
                    let (rise, drew) = corners.entry(at).or_insert((v.rise, BTreeSet::new()));
                    assert_eq!(
                        *rise, v.rise,
                        "run {run} without {absent:?}: the corner at {at:?} from {:?}",
                        made.chunk
                    );
                    drew.insert(made.chunk);
                }
            }
        }
        let shared: Vec<_> = corners.iter().filter(|(_, (_, drew))| drew.len() > 1).collect();
        let below_zero = shared.iter().filter(|(at, _)| at[0] < 0 || at[2] < 0).count();
        let fractional = shared.iter().filter(|(_, (rise, _))| (1..64).contains(rise)).count();
        let floor = corners.keys().filter(|at| at[1] == 0).count();
        assert!(below_zero > 10 && floor > 50, "run {run}: {below_zero} {floor} of {}", shared.len());
        assert!(run == 1 || fractional > 10, "run {run}: {fractional}");
    }
}

/// `broken(16)`'s blocks with marks that differ by `age`: an edit of marks alone.
fn marked(age: i32) -> impl Fn(VoxelPos) -> Voxel {
    let ground = broken(16);
    move |at| {
        let voxel = ground(at);
        let mode = match hashed(at.x + 57 * age, at.z + 31 * at.y) % 6 {
            0 => RampMode::Off,
            1 => RampMode::On(2),
            2 => RampMode::On(9),
            _ => RampMode::Default,
        };
        if voxel.block() == STONE { Voxel::new(STONE, mode).expect("a mode") } else { voxel }
    }
}

/// Which of eight meshes are the newer ones: halves along each axis, and every other one.
const NEWER: [fn([i32; 3]) -> i32; 4] = [|c| c[0], |c| c[1], |c| c[2], |c| (c[0] + c[1] + c[2]) % 2];

#[test]
fn meshes_of_two_ages_leave_no_hole() {
    // The same blocks, marked over since: nothing is added or taken, so flat ground would show no
    // hole whichever meshes were old.
    let mut ages = [Scene::new(marked(1)), Scene::new(marked(2))];
    let [mut crossing, mut ends] = [0; 2];
    for run in [5, MAX_RUN] {
        for (split, newer) in NEWER.into_iter().enumerate() {
            for flip in 0..2 {
                let meshes: Vec<Made> = eight([0; 3])
                    .map(|chunk| {
                        let age = usize::from(newer(chunk) != flip);
                        Made { chunk, level: 0, quads: ages[age].mesh(chunk, run, 0, None) }
                    })
                    .collect();
                // The newer mesh's blocks are the older's, so either scene says what is solid.
                let drawn = Drawn::new(&ages[0], &meshes);
                assert_closed(&drawn, &format!("run {run} split {split} {flip}"));
                let (crossed, fractional) = seams(&drawn);
                crossing += crossed;
                ends += fractional;
            }
        }
    }
    // What a hole between the two would need is met.
    assert!(crossing > 0 && ends > 50, "old and new edges cross {crossing} times, fractional ends {ends}");
}

/// Of the risers two meshes draw on the two sides of one edge: those whose edges cross, and the
/// ends neither a floor nor a whole voxel up.
fn seams(drawn: &Drawn<'_>) -> (usize, usize) {
    let mut lifted: BTreeMap<[Point; 2], Vec<(usize, [i64; 2])>> = BTreeMap::new();
    for edge in &drawn.edges {
        let (quad, mesh) = drawn.quads[edge.quad];
        let [mut a, mut b] = edge.ends;
        if !quad.is_sloped() || quad.face() == 3 || (a[0] == b[0] && a[2] == b[2]) {
            continue;
        }
        if (a[0], a[2]) > (b[0], b[2]) {
            std::mem::swap(&mut a, &mut b);
        }
        let floor = i64::from(drawn.meshes[mesh].chunk[1] * 16 + quad.origin()[1] as i32) * UNIT;
        let key = [[a[0], floor, a[2]], [b[0], floor, b[2]]];
        let rises = [a[1] - floor, b[1] - floor];
        // The upper edge: the riser's lower one is on the floor.
        if rises != [0; 2] {
            lifted.entry(key).or_default().push((mesh, rises));
        }
    }
    let [mut crossing, mut fractional] = [0; 2];
    for edges in lifted.values() {
        fractional += edges.iter().flat_map(|(_, rises)| rises).filter(|&&rise| rise % UNIT != 0).count();
        for (i, (mesh, a)) in edges.iter().enumerate() {
            crossing +=
                edges[i + 1..].iter().filter(|(other, b)| other != mesh && (a[0] - b[0]) * (a[1] - b[1]) < 0).count();
        }
    }
    (crossing, fractional)
}

#[test]
fn a_slope_meets_a_chunk_of_any_level() {
    let mut scene = Scene::new(broken(16));
    // One chunk of the eight coarse, in each place, then a half of them and every other one: each
    // puts a fine chunk beside, above, below and across a corner from a coarse one.
    let ones = (0..8).map(|one| (0..8).map(|n| n == one).collect::<Vec<_>>());
    let halves = (0..3).flat_map(|k| (0..2).map(move |side| (0..8).map(|n| n >> k & 1 == side).collect()));
    let chequered = (0..2).map(|side| (0..8u32).map(|n| n.count_ones() % 2 == side).collect());
    let coarse: Vec<Vec<bool>> = ones.chain(halves).chain(chequered).collect();
    for run in [5, MAX_RUN] {
        for level in 1..=COARSE_LEVELS {
            for coarse in &coarse {
                let meshes: Vec<Made> = eight([0; 3])
                    .zip(coarse)
                    .map(|(chunk, &coarse)| {
                        let level = if coarse { level } else { 0 };
                        Made { chunk, level, quads: scene.mesh(chunk, run, level, None) }
                    })
                    .collect();
                let drawn = Drawn::new(&scene, &meshes);
                let what = format!("run {run} level {level} coarse {coarse:?}");
                assert_closed(&drawn, &what);
                let doubled = drawn.doubled();
                assert!(doubled.is_empty(), "{what}: {} doubled, first {:?}", doubled.len(), doubled.first());
            }
        }
    }
}

#[test]
fn an_edited_slope_meets_a_chunk_of_any_level() {
    // As `meshes_of_two_ages_leave_no_hole`, with one of the eight coarse: the fine ones beside it are of
    // either age, as an edit's meshes arrive one by one while the level changes.
    let mut ages = [Scene::new(marked(1)), Scene::new(marked(2))];
    let mut differ = 0;
    for level in 1..=COARSE_LEVELS {
        for coarse in 0..8 {
            for (split, newer) in NEWER.into_iter().enumerate() {
                let meshes: Vec<Made> = eight([0; 3])
                    .enumerate()
                    .map(|(n, chunk)| {
                        let level = if n == coarse { level } else { 0 };
                        let age = usize::from(newer(chunk) != 0);
                        Made { chunk, level, quads: ages[age].mesh(chunk, 5, level, None) }
                    })
                    .collect();
                differ += meshes
                    .iter()
                    .filter(|made| made.level == 0 && made.quads != ages[0].mesh(made.chunk, 5, 0, None))
                    .count();
                // The marks alone differ, so either scene says what is solid.
                assert_closed(&Drawn::new(&ages[0], &meshes), &format!("level {level} coarse {coarse} split {split}"));
            }
        }
    }
    assert!(differ > 50, "only {differ} fine meshes changed with the edit");
}

#[test]
fn an_empty_chunk_draws_the_slope_on_its_floor() {
    // Ground to y 15, raised by a block where x is 16 or more and z 8 or more: the chunk at y 1
    // over the lower ground beside it holds no block, and the slopes up to the raised ground lie on
    // its floor, flat but for one corner where they meet the raised one.
    let mut scene =
        Scene::new(|at| plain(if at.y <= 15 || at.y == 16 && at.x >= 16 && at.z >= 8 { STONE } else { AIR }));
    let above = [0, 1, 0];
    let (volume, slopes) = scene.job(above, 5, None);
    assert!(!Mesher::has_faces(&volume, &Slopes::default()), "no block of its own shows a face");
    assert!(Mesher::has_faces(&volume, &slopes));
    let meshes = made(&mut scene, eight([0; 3]), 5, None);
    let quads = &meshes.iter().find(|made| made.chunk == above).expect("meshed").quads;
    assert!(!quads.is_empty() && quads.iter().all(|quad| quad.is_sloped() && quad.origin()[1] == 0), "{quads:?}");
    // A triangle with all three rises at 0 would share its plane with the flat top below.
    let mut collapsed = 0;
    for &quad in quads {
        for ids in [[0, 1, 2], [1, 2, 3]] {
            let at = ids.map(|id| vertex(quad, id, false));
            if at.iter().all(|v| v.rise == 0) {
                let [a, b, c] = at.map(|v| [0, 2].map(|k| i64::from(v.at[k])));
                assert_eq!((b[0] - a[0]) * (c[1] - a[1]), (b[1] - a[1]) * (c[0] - a[0]), "{quad:?}");
                collapsed += 1;
            }
        }
    }
    assert!(collapsed > 0, "a run's first cells have a flat triangle");
    let drawn = Drawn::new(&scene, &meshes);
    assert_closed(&drawn, "a floor slope");
    assert!(drawn.doubled().is_empty(), "{:?}", drawn.doubled().first());
}

#[test]
fn ramps_and_a_checkerboard_mesh_within_the_capacity() {
    // Slopes about every raised block: floors three apart with every other column raised, the same
    // with the blocks between them see-through, and ground with every other cell raised.
    let layered = |raised: MorkBlockId| {
        move |at: VoxelPos| {
            plain(match at.y.rem_euclid(3) {
                0 => STONE,
                1 if (at.x + at.z) % 2 == 0 => raised,
                _ => AIR,
            })
        }
    };
    let sparse = |at: VoxelPos| {
        plain(match at.y.rem_euclid(3) {
            0 => GLASS,
            1 if at.x.rem_euclid(3) == 0 && at.z.rem_euclid(3) == 0 => GLASS,
            _ => AIR,
        })
    };
    let chequered = |at: VoxelPos| plain(if (at.x + at.y + at.z) % 2 == 0 { GLASS } else { STONE });
    let worlds: [Box<dyn Fn(VoxelPos) -> Voxel>; 4] =
        [Box::new(layered(STONE)), Box::new(layered(GLASS)), Box::new(sparse), Box::new(chequered)];
    let mut most_sloped = 0;
    for world in worlds {
        let mut scene = Scene::new(world);
        for run in RUNS {
            let (mut volume, slopes) = scene.job([0; 3], run, None);
            volume.flood(&scene.table);
            // Sized as a worker's scratch is, so a mesh that grew it would move or widen it.
            let mut quads = Vec::with_capacity(MAX_QUADS);
            let (at, capacity) = (quads.as_ptr(), quads.capacity());
            Mesher::new().mesh(&volume, &slopes, &mut quads);
            assert!(quads.len() <= MAX_QUADS, "{}", quads.len());
            assert!(paged(&quads).count() <= MAX_PAGES_PER_MESH);
            assert_eq!((quads.as_ptr(), quads.capacity()), (at, capacity), "the quads' scratch did not grow");
            most_sloped = most_sloped.max(quads.iter().filter(|quad| quad.is_sloped()).count());
        }
    }
    assert!(most_sloped > 1000, "{most_sloped}");
}
