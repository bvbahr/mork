//! The meshes the mesher makes of sloped ground, judged as they are drawn: the quads are taken as
//! the shader's copy decodes them and their edges covered from those alone.

use std::borrow::Cow;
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

/// The chunks of a mesh job centred on `centre`, by `neighbour`.
fn around(centre: ChunkPos) -> [[i32; 3]; NEIGHBOURS] {
    std::array::from_fn(|n| {
        let [dx, dy, dz] = neighbour_offset(n);
        [centre.x + dx, centre.y + dy, centre.z + dz]
    })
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

    fn block_at(&self, x: i32, y: i32, z: i32) -> MorkBlockId {
        let chunk = [x >> SHIFT, y >> SHIFT, z >> SHIFT];
        if let Some(slot) = self.slots.get(&chunk) {
            let pairs = slot.as_chunks::<2>().0;
            Voxel::block_of(u16::from_le_bytes(pairs[VoxelPos::new(x, y, z).index()]))
        } else {
            self.at(x, y, z).block()
        }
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
        let volume = self.volume(chunk, absent);
        let slopes = self.slopes(&volume, cap, absent);
        (volume, slopes)
    }

    /// The job's volume, laid and not lit.
    fn volume(&mut self, chunk: [i32; 3], absent: Option<[i32; 3]>) -> LightVolume {
        let columns: [[i32; 2]; NEIGHBOUR_COLUMNS] =
            std::array::from_fn(|c| [chunk[0] + (c % 3) as i32 - 1, chunk[2] + (c / 3) as i32 - 1]);
        for column in columns {
            self.column(column);
        }
        let centre = ChunkPos::new(chunk[0], chunk[1], chunk[2]);
        for chunk in around(centre) {
            self.slot(chunk);
        }
        let mut volume = LightVolume::new();
        volume.begin(centre, std::array::from_fn(|c| &self.tops[&columns[c]]));
        for (n, source) in self.sources(centre, absent).into_iter().enumerate() {
            if let Some(source) = source {
                volume.lay_slot(n, source, &self.table);
            }
        }
        volume
    }

    /// The slots of the chunks round `centre`, which are made.
    fn sources(&self, centre: ChunkPos, absent: Option<[i32; 3]>) -> [Option<&[u8]>; NEIGHBOURS] {
        around(centre).map(|chunk| (absent != Some(chunk)).then(|| self.slots[&chunk].as_slice()))
    }

    /// The slopes of the job whose volume is `volume`.
    fn slopes(&self, volume: &LightVolume, cap: u8, absent: Option<[i32; 3]>) -> Slopes {
        let mut slopes = Slopes::default();
        let centre = volume.centre();
        slopes.derive(volume, &JobGround::new(centre, self.sources(centre, absent)), &self.table, cap);
        slopes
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

    /// `mesh` of every voxel at each of `caps`, in one volume: what light reaches a chunk goes by its blocks alone.
    fn mesh_at_each<const CAPS: usize>(
        &mut self,
        chunk: [i32; 3],
        caps: [u8; CAPS],
        absent: Option<[i32; 3]>,
    ) -> [Vec<Quad>; CAPS] {
        let mut volume = self.volume(chunk, absent);
        let slopes = caps.map(|cap| self.slopes(&volume, cap, absent));
        volume.flood(&self.table);
        slopes.map(|slopes| {
            let mut quads = Vec::new();
            if Mesher::has_faces(&volume, &slopes) {
                Mesher::new().mesh(&volume, &slopes, &mut quads);
            }
            quads
        })
    }
}

/// A chunk's mesh in a picture: where it is, how coarse, and its quads.
struct Made<'a> {
    chunk: [i32; 3],
    level: usize,
    quads: Cow<'a, [Quad]>,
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

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

struct Triangle {
    at: [Point; 3],
    normal: Point,
    plane_d: i64,
    inward: [Point; 3],
    inward_d: [i64; 3],
    /// The quad it is of, and its facing.
    quad: usize,
    face: usize,
}

impl Triangle {
    fn new(at: [Point; 3], quad: usize, face: usize) -> Option<Self> {
        let raw_normal = cross(less(at[1], at[0]), less(at[2], at[0]));
        // A triangle laid flat on its diagonal draws nothing.
        if raw_normal == [0; 3] {
            return None;
        }
        let scale = i64::try_from(gcd(
            raw_normal[0].unsigned_abs(),
            gcd(raw_normal[1].unsigned_abs(), raw_normal[2].unsigned_abs()),
        ))
        .expect("positive gcd");
        let normal = raw_normal.map(|c| c / scale);
        let plane_d = dot(normal, at[0]);
        let inward: [Point; 3] = std::array::from_fn(|k| cross(normal, less(at[(k + 1) % 3], at[k])));
        let inward_d: [i64; 3] = std::array::from_fn(|k| dot(inward[k], at[k]));
        Some(Self { at, normal, plane_d, inward, inward_d, quad, face })
    }

    fn holds(&self, p: Point) -> bool {
        dot(self.normal, p) == self.plane_d && (0..3).all(|k| dot(self.inward[k], p) >= self.inward_d[k])
    }

    /// Whether the two lie in one plane and share some area of it.
    fn covers_some_of(&self, other: &Self) -> bool {
        if other.at.iter().any(|&p| dot(self.normal, p) != self.plane_d) {
            return false;
        }
        // Two triangles of one plane are apart when an edge of either has the other beyond it.
        ![(self, other), (other, self)]
            .into_iter()
            .any(|(a, b)| (0..3).any(|k| b.at.iter().all(|&p| dot(a.inward[k], p) <= a.inward_d[k])))
    }
}

/// Dense voxel-indexed buckets stored in compressed sparse row layout.
struct VoxelBuckets {
    origin: Point,
    dims: [usize; 3],
    offsets: Vec<u32>,
    items: Vec<u32>,
}

impl VoxelBuckets {
    fn cell_in(origin: Point, dims: [usize; 3], voxel: Point) -> Option<usize> {
        let dx = usize::try_from(voxel[0] - origin[0]).ok()?;
        let dy = usize::try_from(voxel[1] - origin[1]).ok()?;
        let dz = usize::try_from(voxel[2] - origin[2]).ok()?;
        (dx < dims[0] && dy < dims[1] && dz < dims[2]).then(|| (dy * dims[2] + dz) * dims[0] + dx)
    }

    fn from_entries(origin: Point, dims: [usize; 3], entries: &[(usize, u32)]) -> Self {
        let cells = dims[0] * dims[1] * dims[2];
        let mut offsets = vec![0u32; cells + 1];
        for &(cell, _) in entries {
            offsets[cell + 1] += 1;
        }
        for i in 1..offsets.len() {
            offsets[i] += offsets[i - 1];
        }
        let mut write = offsets[..cells].to_vec();
        let mut items = vec![0u32; entries.len()];
        for &(cell, item) in entries {
            let at = write[cell] as usize;
            items[at] = item;
            write[cell] += 1;
        }
        Self { origin, dims, offsets, items }
    }

    fn get(&self, voxel: Point) -> &[u32] {
        let Some(cell) = Self::cell_in(self.origin, self.dims, voxel) else {
            return &[];
        };
        &self.items[self.offsets[cell] as usize..self.offsets[cell + 1] as usize]
    }

    fn pair_buckets(&self) -> impl Iterator<Item = &[u32]> {
        self.offsets.windows(2).filter_map(|span| {
            let (start, end) = (span[0] as usize, span[1] as usize);
            (end - start > 1).then(|| &self.items[start..end])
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
    meshes: &'a [Made<'a>],
    chunk_origin: [i32; 3],
    chunk_dims: [usize; 3],
    chunk_levels: Vec<Option<usize>>,
    full_box: bool,
    judged_low: Point,
    judged_high: Point,
    voxel_origin: Point,
    voxel_dims: [usize; 3],
    triangles: Vec<Triangle>,
    edges: Vec<Edge>,
    /// By voxel, the triangles whose box meets it.
    near: VoxelBuckets,
    /// By voxel, the triangles of the sloped tops in it.
    tops: VoxelBuckets,
    /// The quads, each with its mesh.
    quads: Vec<(Quad, usize)>,
}

impl<'a> Drawn<'a> {
    fn new(scene: &'a Scene<'a>, meshes: &'a [Made<'a>]) -> Self {
        let (chunk_origin, chunk_dims, chunk_levels, full_box) = if meshes.is_empty() {
            ([0; 3], [0; 3], Vec::new(), false)
        } else {
            let mut low = [i32::MAX; 3];
            let mut high = [i32::MIN; 3];
            for made in meshes {
                for k in 0..3 {
                    low[k] = low[k].min(made.chunk[k]);
                    high[k] = high[k].max(made.chunk[k]);
                }
            }
            let dims: [usize; 3] = std::array::from_fn(|k| usize::try_from(high[k] - low[k] + 1).expect("chunk box"));
            let mut levels = vec![None; dims[0] * dims[1] * dims[2]];
            for made in meshes {
                let idx = Self::chunk_slot(low, dims, made.chunk).expect("inside chunk box");
                levels[idx] = Some(made.level);
            }
            let full_box = levels.iter().all(Option::is_some);
            (low, dims, levels, full_box)
        };
        let judged_low: Point = std::array::from_fn(|k| i64::from(chunk_origin[k]) * 16 * UNIT);
        let judged_high: Point = std::array::from_fn(|k| i64::from(chunk_origin[k] + chunk_dims[k] as i32) * 16 * UNIT);
        let voxel_origin: Point = std::array::from_fn(|k| i64::from(chunk_origin[k]) * 16);
        let voxel_dims: [usize; 3] =
            std::array::from_fn(|k| if chunk_dims[k] == 0 { 0 } else { chunk_dims[k] * 16 + 2 });

        let quad_cap: usize = meshes.iter().map(|made| made.quads.len()).sum();
        let mut quads = Vec::with_capacity(quad_cap);
        let mut edges = Vec::with_capacity(quad_cap * 4);
        let mut triangles = Vec::with_capacity(quad_cap * 2);
        let mut near_entries = Vec::with_capacity(quad_cap * 8);
        let mut top_entries = Vec::with_capacity(quad_cap);

        for (mesh, made) in meshes.iter().enumerate() {
            for &quad in made.quads.iter().filter(|quad| !quad.is_ladder()) {
                let id = quads.len();
                quads.push((quad, mesh));
                let strip: [Point; 4] = std::array::from_fn(|k| {
                    let v = vertex(quad, k, false);
                    std::array::from_fn(|axis| {
                        let lift = if axis == 1 { i64::from(v.rise) } else { 0 };
                        let in_64ths = i64::from(made.chunk[axis]) * 16 * 64 + i64::from(v.at[axis]) * 4 + lift;
                        in_64ths * (UNIT / 64)
                    })
                });
                for ends in [[0, 1], [0, 2], [1, 3], [2, 3]] {
                    let ends = ends.map(|k| strip[k]);
                    if ends[0] != ends[1] {
                        edges.push(Edge { ends, quad: id });
                    }
                }
                for corners in [[0, 1, 2], [1, 3, 2]] {
                    let at = corners.map(|k| strip[k]);
                    let Some(triangle) = Triangle::new(at, id, quad.face()) else {
                        continue;
                    };
                    let index = u32::try_from(triangles.len()).expect("triangle index");
                    triangles.push(triangle);
                    let ends = |of: fn(i64, i64) -> i64| -> Point {
                        std::array::from_fn(|k| of(of(at[0][k], at[1][k]), at[2][k]).div_euclid(UNIT))
                    };
                    let (low, high) = (ends(i64::min), ends(i64::max));
                    for y in low[1]..=high[1] {
                        for z in low[2]..=high[2] {
                            for x in low[0]..=high[0] {
                                let cell = VoxelBuckets::cell_in(voxel_origin, voxel_dims, [x, y, z])
                                    .expect("triangle voxel in box");
                                near_entries.push((cell, index));
                            }
                        }
                    }
                    if quad.is_sloped() && quad.face() == 3 {
                        let local = quad.origin();
                        let voxel = std::array::from_fn(|k| i64::from(made.chunk[k]) * 16 + local[k] as i64);
                        let cell = VoxelBuckets::cell_in(voxel_origin, voxel_dims, voxel).expect("top voxel in box");
                        top_entries.push((cell, index));
                    }
                }
            }
        }
        let near = VoxelBuckets::from_entries(voxel_origin, voxel_dims, &near_entries);
        let tops = VoxelBuckets::from_entries(voxel_origin, voxel_dims, &top_entries);
        Self {
            scene,
            meshes,
            chunk_origin,
            chunk_dims,
            chunk_levels,
            full_box,
            judged_low,
            judged_high,
            voxel_origin,
            voxel_dims,
            triangles,
            edges,
            near,
            tops,
            quads,
        }
    }

    fn chunk_slot(origin: [i32; 3], dims: [usize; 3], chunk: [i32; 3]) -> Option<usize> {
        let dx = usize::try_from(chunk[0] - origin[0]).ok()?;
        let dy = usize::try_from(chunk[1] - origin[1]).ok()?;
        let dz = usize::try_from(chunk[2] - origin[2]).ok()?;
        (dx < dims[0] && dy < dims[1] && dz < dims[2]).then(|| (dy * dims[2] + dz) * dims[0] + dx)
    }

    fn chunk_level(&self, chunk: [i32; 3]) -> Option<usize> {
        let slot = Self::chunk_slot(self.chunk_origin, self.chunk_dims, chunk)?;
        self.chunk_levels[slot]
    }

    fn near(&self, p: Point) -> impl Iterator<Item = &Triangle> {
        self.near.get(p.map(|c| c.div_euclid(UNIT))).iter().map(|&index| &self.triangles[index as usize])
    }

    /// The level the chunk holding the voxel is meshed at.
    fn level_of(&self, voxel: Point) -> usize {
        self.chunk_level(voxel.map(|c| c.div_euclid(16) as i32)).unwrap_or(0)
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
            let chunk = [x0 >> SHIFT, y0 >> SHIFT, z0 >> SHIFT];
            if let Some(slot) = self.scene.slots.get(&chunk) {
                let pairs = slot.as_chunks::<2>().0;
                let [lx0, ly0, lz0] = [(x0 & 15) as usize, (y0 & 15) as usize, (z0 & 15) as usize];
                let side = edge as usize;
                return (ly0..ly0 + side).any(|ly| {
                    (lz0..lz0 + side).any(|lz| {
                        (lx0..lx0 + side).any(|lx| {
                            Voxel::block_of(u16::from_le_bytes(pairs[(ly << (2 * SHIFT)) | (lz << SHIFT) | lx])) != AIR
                        })
                    })
                });
            }
            return (y0..y0 + edge)
                .any(|y| (z0..z0 + edge).any(|z| (x0..x0 + edge).any(|x| self.scene.at(x, y, z).block() != AIR)));
        }
        if self.scene.table.solid(self.scene.block_at(x, y, z)) {
            return true;
        }
        self.tops.get(voxel).iter().any(|&index| {
            let top = &self.triangles[index as usize];
            let up = top.normal[1].signum();
            // Inside the triangle seen from above, and below its plane.
            let over = (0..3).all(|k| {
                let (a, b) = (top.at[k], top.at[(k + 1) % 3]);
                let turn = (b[0] - a[0]) * (p[2] - a[2]) - (b[2] - a[2]) * (p[0] - a[0]);
                turn * -up >= 0
            });
            over && (dot(top.normal, p) - top.plane_d) * up < 0
        })
    }

    /// Whether an eye can reach the point: some part of what touches it is open.
    fn shows(&self, p: Point) -> bool {
        (0..8).any(|corner| !self.buried(std::array::from_fn(|k| p[k] + if corner >> k & 1 == 0 { -1 } else { 1 })))
    }

    /// Whether every chunk that touches the point has its mesh in the picture, so that what would
    /// cover it is there.
    fn judged(&self, p: Point) -> bool {
        if self.full_box {
            return (0..3).all(|k| p[k] > self.judged_low[k] && p[k] + 1 < self.judged_high[k]);
        }
        let spans: [_; 3] = std::array::from_fn(|k| {
            let edge = 16 * UNIT;
            (p[k] - 1).div_euclid(edge) as i32..=(p[k] + 1).div_euclid(edge) as i32
        });
        spans[0]
            .clone()
            .all(|x| spans[1].clone().all(|y| spans[2].clone().all(|z| self.chunk_level([x, y, z]).is_some())))
    }

    /// The points of the drawn edges that show and that no other quad covers.
    fn open(&self) -> Vec<(Point, Quad)> {
        let mut open = Vec::new();
        for edge in &self.edges {
            let [a, b] = edge.ends;
            if self.full_box
                && (0..3).any(|k| {
                    (a[k] <= self.judged_low[k] && b[k] <= self.judged_low[k])
                        || (a[k] + 1 >= self.judged_high[k] && b[k] + 1 >= self.judged_high[k])
                })
            {
                continue;
            }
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
        let mut entries = Vec::with_capacity(self.edges.len() * 2);
        for (index, edge) in self.edges.iter().enumerate() {
            let index = u32::try_from(index).expect("edge index");
            let [a, b] = edge.ends.map(|p| p.map(|c| c.div_euclid(UNIT)));
            for y in a[1].min(b[1])..=a[1].max(b[1]) {
                for z in a[2].min(b[2])..=a[2].max(b[2]) {
                    for x in a[0].min(b[0])..=a[0].max(b[0]) {
                        let cell = VoxelBuckets::cell_in(self.voxel_origin, self.voxel_dims, [x, y, z])
                            .expect("edge voxel in box");
                        entries.push((cell, index));
                    }
                }
            }
        }
        let by_voxel = VoxelBuckets::from_entries(self.voxel_origin, self.voxel_dims, &entries);
        let mut split = Vec::new();
        for edge in &self.edges {
            for p in edge.ends {
                for &long_index in by_voxel.get(p.map(|c| c.div_euclid(UNIT))) {
                    let long = &self.edges[long_index as usize];
                    if long.quad == edge.quad {
                        continue;
                    }
                    let [a, b] = long.ends;
                    let (along, to) = (less(b, a), less(p, a));
                    let inside = cross(along, to) == [0; 3] && dot(to, along) > 0 && dot(to, along) < dot(along, along);
                    if inside && self.judged(p) && self.shows(p) {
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
        for near in self.near.pair_buckets() {
            for (i, &a) in near.iter().enumerate() {
                for &b in &near[i + 1..] {
                    let (a, b) = (&self.triangles[a as usize], &self.triangles[b as usize]);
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

fn made(
    scene: &mut Scene<'_>,
    chunks: impl Iterator<Item = [i32; 3]>,
    cap: u8,
    absent: Option<[i32; 3]>,
) -> Vec<Made<'static>> {
    chunks
        .filter(|&chunk| absent != Some(chunk))
        .map(|chunk| Made { chunk, level: 0, quads: Cow::Owned(scene.mesh(chunk, cap, 0, absent)) })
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
    let chunks: [[i32; 3]; 8] = std::array::from_fn(|n| std::array::from_fn(|k| (n >> k & 1) as i32));
    let flat: usize = made(&mut scene, eight([0; 3]), 0, None).iter().map(|made| side_faces(&made.quads)).sum();
    let mut counts = RUNS.map(|_| Count::default());
    let full = chunks.map(|chunk| scene.mesh_at_each(chunk, RUNS, None));
    // Every neighbour of the first chunk absent in turn, the chunk itself standing for none.
    for n in 0..NEIGHBOURS {
        let offset = neighbour_offset(n);
        let absent = (offset != [0; 3]).then_some(offset);
        // A chunk's mesh job only reads its 3x3x3 neighbourhood, so an absent chunk outside it cannot change the mesh.
        let without = chunks.map(|chunk| {
            let near = absent.is_some_and(|abs| (0..3).all(|k| (chunk[k] - abs[k]).abs() <= 1));
            (near && absent != Some(chunk)).then(|| scene.mesh_at_each(chunk, RUNS, absent))
        });
        for (r, (run, count)) in RUNS.into_iter().zip(&mut counts).enumerate() {
            let meshes: Vec<Made<'_>> = chunks
                .iter()
                .enumerate()
                .filter(|&(_, &chunk)| absent != Some(chunk))
                .map(|(i, &chunk)| {
                    let quads = &without[i].as_ref().unwrap_or(&full[i])[r];
                    Made { chunk, level: 0, quads: Cow::Borrowed(quads.as_slice()) }
                })
                .collect();
            if absent.is_none() {
                for quad in meshes.iter().flat_map(|made| made.quads.iter()).filter(|quad| quad.is_sloped()) {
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
    }
    for (run, count) in RUNS.into_iter().zip(counts) {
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
        let meshes = [Made { chunk: [0; 3], level: 0, quads: Cow::Owned(quads) }];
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
    let chunks: [[i32; 3]; 8] = std::array::from_fn(|n| std::array::from_fn(|k| (n >> k & 1) as i32));
    let [mut crossing, mut ends] = [0; 2];
    let runs = [5, MAX_RUN];
    let by_age = ages.each_mut().map(|scene| chunks.map(|chunk| scene.mesh_at_each(chunk, runs, None)));
    for (r, run) in runs.into_iter().enumerate() {
        for (split, newer) in NEWER.into_iter().enumerate() {
            for flip in 0..2 {
                let meshes: Vec<Made<'_>> = chunks
                    .iter()
                    .enumerate()
                    .map(|(i, &chunk)| {
                        let age = usize::from(newer(chunk) != flip);
                        Made { chunk, level: 0, quads: Cow::Borrowed(by_age[age][i][r].as_slice()) }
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
    let chunks: [[i32; 3]; 8] = std::array::from_fn(|n| std::array::from_fn(|k| (n >> k & 1) as i32));
    // One chunk of the eight coarse, in each place, then a half of them and every other one: each
    // puts a fine chunk beside, above, below and across a corner from a coarse one.
    let ones = (0..8).map(|one| (0..8).map(|n| n == one).collect::<Vec<_>>());
    let halves = (0..3).flat_map(|k| (0..2).map(move |side| (0..8).map(|n| n >> k & 1 == side).collect()));
    let chequered = (0..2).map(|side| (0..8u32).map(|n| n.count_ones() % 2 == side).collect());
    let coarse: Vec<Vec<bool>> = ones.chain(halves).chain(chequered).collect();
    // Coarse meshes ignore `run` (`cap` is 0 for `level > 0`), so compute each level once.
    let coarse_meshes: Vec<[Vec<Quad>; 8]> =
        (1..=COARSE_LEVELS).map(|level| std::array::from_fn(|i| scene.mesh(chunks[i], 0, level, None))).collect();
    let runs = [5, MAX_RUN];
    let fine_meshes = chunks.map(|chunk| scene.mesh_at_each(chunk, runs, None));
    for (r, run) in runs.into_iter().enumerate() {
        for level in 1..=COARSE_LEVELS {
            for coarse in &coarse {
                let meshes: Vec<Made<'_>> = chunks
                    .iter()
                    .enumerate()
                    .zip(coarse)
                    .map(|((i, &chunk), &is_coarse)| {
                        let (level, quads) = if is_coarse {
                            (level, Cow::Borrowed(coarse_meshes[level - 1][i].as_slice()))
                        } else {
                            (0, Cow::Borrowed(fine_meshes[i][r].as_slice()))
                        };
                        Made { chunk, level, quads }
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
    let chunks: [[i32; 3]; 8] = std::array::from_fn(|n| std::array::from_fn(|k| (n >> k & 1) as i32));
    let fine: [[Vec<Quad>; 8]; 2] =
        std::array::from_fn(|age| std::array::from_fn(|i| ages[age].mesh(chunks[i], 5, 0, None)));
    let coarse_at: [Vec<[Vec<Quad>; 8]>; 2] = std::array::from_fn(|age| {
        (1..=COARSE_LEVELS).map(|level| std::array::from_fn(|i| ages[age].mesh(chunks[i], 5, level, None))).collect()
    });
    let mut differ = 0;
    for level in 1..=COARSE_LEVELS {
        for coarse in 0..8 {
            for (split, newer) in NEWER.into_iter().enumerate() {
                let meshes: Vec<Made<'_>> = chunks
                    .iter()
                    .enumerate()
                    .map(|(n, &chunk)| {
                        let age = usize::from(newer(chunk) != 0);
                        let (level, quads) = if n == coarse {
                            (level, Cow::Borrowed(coarse_at[age][level - 1][n].as_slice()))
                        } else {
                            (0, Cow::Borrowed(fine[age][n].as_slice()))
                        };
                        Made { chunk, level, quads }
                    })
                    .collect();
                differ += meshes
                    .iter()
                    .enumerate()
                    .filter(|(n, made)| made.level == 0 && made.quads.as_ref() != fine[0][*n].as_slice())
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
    for &quad in quads.iter() {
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
