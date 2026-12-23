//! The three grounds as triangles, in metres of the world: the drawn facets, the same hill with ramps and the plain
//! half-metre steps. They are baked once into a file, by chunk column, as a drive then reads them in a moment.

use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::path::Path;

use mork_core::look_ground::field::{Field, STAGE_LOW, STAGE_SIZE};
use mork_core::look_ground::ramps::ramped;
use mork_core::look_ground::rules::{Act, Mark, Stuff};
use mork_core::look_ground::shape::Shape;
use mork_core::look_ground::{Place, SEED, SIDES, World, scenes};

/// A voxel's edge and a chunk column's, in metres.
pub const VOXEL: f64 = 0.5;
pub const COLUMN: i32 = 8;

pub type Triangle = [[f64; 3]; 3];

/// One chunk column's part of a ground: its points welded, in metres from the column's own low corner.
#[derive(Clone, Default)]
pub struct Column {
    pub points: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

#[derive(Clone, Default)]
pub struct Ground {
    pub columns: BTreeMap<(i32, i32), Column>,
}

impl Ground {
    pub fn new(triangles: impl IntoIterator<Item = Triangle>) -> Self {
        let mut out = Self::default();
        let mut welds: HashMap<(i32, i32), HashMap<[u64; 3], u32>> = HashMap::new();
        for t in triangles {
            // A piece of the surface never crosses a column's border, so its middle says whose it is.
            let middle = [0, 2].map(|i| ((t[0][i] + t[1][i] + t[2][i]) / 3.0 / f64::from(COLUMN)).floor() as i32);
            let own = (middle[0], middle[1]);
            let low = [f64::from(own.0 * COLUMN), 0.0, f64::from(own.1 * COLUMN)];
            let column = out.columns.entry(own).or_default();
            let weld = welds.entry(own).or_default();
            let corners = t.map(|p| {
                let p = [0, 1, 2].map(|i| p[i] - low[i]);
                *weld.entry(p.map(f64::to_bits)).or_insert_with(|| {
                    column.points.push(p);
                    column.points.len() as u32 - 1
                })
            });
            if corners[0] != corners[1] && corners[1] != corners[2] && corners[2] != corners[0] {
                column.triangles.push(corners);
            }
        }
        out
    }

    /// A sheet of squares, one for each column, whose height is `height` of its x and z.
    pub fn sheet(x: std::ops::Range<i32>, z: std::ops::Range<i32>, height: impl Fn(f64, f64) -> f64) -> Self {
        let at = |x: i32, z: i32| {
            let (x, z) = (f64::from(x * COLUMN), f64::from(z * COLUMN));
            [x, height(x, z), z]
        };
        Self::new(x.flat_map(|i| z.clone().map(move |j| (i, j))).flat_map(|(i, j)| {
            let q = [at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)];
            [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]
        }))
    }

    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
        out.write_all(&(self.columns.len() as u32).to_le_bytes())?;
        for (&(x, z), column) in &self.columns {
            for n in [x, z, column.points.len() as i32, column.triangles.len() as i32] {
                out.write_all(&n.to_le_bytes())?;
            }
            for c in column.points.iter().flatten() {
                out.write_all(&c.to_le_bytes())?;
            }
            for i in column.triangles.iter().flatten() {
                out.write_all(&i.to_le_bytes())?;
            }
        }
        out.flush()
    }

    pub fn read(path: &Path) -> std::io::Result<Self> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)?.read_to_end(&mut bytes)?;
        let mut at = 0;
        let four = |at: &mut usize| {
            *at += 4;
            [bytes[*at - 4], bytes[*at - 3], bytes[*at - 2], bytes[*at - 1]]
        };
        let mut out = Self::default();
        for _ in 0..u32::from_le_bytes(four(&mut at)) {
            let [x, z, points, triangles] = [0; 4].map(|_| i32::from_le_bytes(four(&mut at)));
            let mut column = Column::default();
            for _ in 0..points {
                column.points.push([0; 3].map(|_| {
                    let (a, b) = (four(&mut at), four(&mut at));
                    f64::from_le_bytes([a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]])
                }));
            }
            for _ in 0..triangles {
                column.triangles.push([0; 3].map(|_| u32::from_le_bytes(four(&mut at))));
            }
            out.columns.insert((x, z), column);
        }
        Ok(out)
    }

    /// The columns within some metres of any of the places.
    pub fn around(&self, places: &[[f64; 2]], reach: f64) -> Self {
        let near = |own: &(i32, i32)| {
            let middle = [own.0, own.1].map(|c| f64::from(c * COLUMN + COLUMN / 2));
            places.iter().any(|p| (p[0] - middle[0]).abs() < reach && (p[1] - middle[1]).abs() < reach)
        };
        Self { columns: self.columns.iter().filter(|(own, _)| near(own)).map(|(&own, c)| (own, c.clone())).collect() }
    }

    pub fn count(&self) -> usize {
        self.columns.values().map(|c| c.triangles.len()).sum()
    }

    /// The highest ground at a place that is not above `from`, and what it faces.
    pub fn under(&self, x: f64, z: f64, from: f64) -> Option<(f64, [f64; 3])> {
        let own = ((x / f64::from(COLUMN)).floor() as i32, (z / f64::from(COLUMN)).floor() as i32);
        let column = self.columns.get(&own)?;
        let (x, z) = (x - f64::from(own.0 * COLUMN), z - f64::from(own.1 * COLUMN));
        let mut best: Option<(f64, [f64; 3])> = None;
        for t in &column.triangles {
            let p = t.map(|i| column.points[i as usize]);
            let (u, v) = ([0, 1, 2].map(|i| p[1][i] - p[0][i]), [0, 1, 2].map(|i| p[2][i] - p[0][i]));
            let normal = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            if normal[1] <= 1e-9 {
                continue;
            }
            let (dx, dz) = (x - p[0][0], z - p[0][2]);
            let whole = u[0] * v[2] - v[0] * u[2];
            let (b, c) = ((dx * v[2] - v[0] * dz) / whole, (u[0] * dz - dx * u[2]) / whole);
            if b < -1e-6 || c < -1e-6 || b + c > 1.0 + 1e-6 {
                continue;
            }
            let y = p[0][1] + b * u[1] + c * v[1];
            if y <= from && best.is_none_or(|(h, _)| y > h) {
                let long = normal.iter().map(|c| c * c).sum::<f64>().sqrt();
                best = Some((y, normal.map(|c| c / long)));
            }
        }
        best
    }
}

/// The stage with the drive's own digs and blocks on it.
pub fn world(field: Field, own: &[Act]) -> World {
    let mut acts = scenes::acts(&field);
    acts.extend_from_slice(own);
    let world = World::new(field, &acts);
    for why in &world.refused {
        eprintln!("refused: {why}");
    }
    world
}

pub fn stage_field() -> Field {
    Field::new(SEED)
}

/// The world as facets, as ramps and as blocks.
pub fn grounds(world: &World, wanted: &[&str]) -> Vec<(String, Ground)> {
    let shape = Shape::new(world, 0.0);
    println!("the shape: {:?}", shape.check());
    wanted.iter().map(|&name| (name.to_string(), ground(world, &shape, name))).collect()
}

fn ground(world: &World, shape: &Shape, name: &str) -> Ground {
    match name {
        "ramps" => {
            let ramped = ramped(world, shape);
            Ground::new(
                ramped
                    .corners
                    .as_chunks::<48>()
                    .0
                    .iter()
                    .map(|t| [0, 16, 32].map(|k| [0, 1, 2].map(|i| f64::from(t[k + i]) * VOXEL))),
            )
        }
        "blocks" => Ground::new(blocks(world, shape)),
        _ => Ground::new(
            shape
                .polys
                .iter()
                .flat_map(|p| &p.triangles)
                .map(|t| t.map(|i| shape.points[i as usize].map(|c| c * VOXEL))),
        ),
    }
}

/// Every open face of every solid voxel, as two triangles.
fn blocks(world: &World, shape: &Shape) -> Vec<Triangle> {
    let solid = |v: Place| match shape.marks.get(&v) {
        Some(Mark::Whole(_)) => true,
        Some(Mark::Nothing) => false,
        None => world.field.filled(v),
    };
    let mut voxels: Vec<Place> =
        shape.marks.iter().filter(|(_, m)| matches!(m, Mark::Whole(_))).map(|(&v, _)| v).collect();
    for z in STAGE_LOW[2]..STAGE_LOW[2] + STAGE_SIZE[2] {
        for x in STAGE_LOW[0]..STAGE_LOW[0] + STAGE_SIZE[0] {
            let top = world.field.surface(x, z);
            voxels.extend(
                (top - 40..=top).map(|y| [x, y, z]).filter(|v| !shape.marks.contains_key(v) && world.field.filled(*v)),
            );
        }
    }
    voxels.sort_unstable();
    let mut out = Vec::new();
    for v in voxels {
        for side in SIDES {
            let beside = [0, 1, 2].map(|i| v[i] + side[i]);
            let outside = [0, 2].iter().any(|&i| !(0..STAGE_SIZE[i]).contains(&(beside[i] - STAGE_LOW[i])));
            if outside || solid(beside) {
                continue;
            }
            let a = side.iter().position(|&c| c != 0).unwrap_or(0);
            let (b, c) = ((a + 1) % 3, (a + 2) % 3);
            let at = |i: i32, j: i32| {
                let mut p = v;
                p[a] += i32::from(side[a] > 0);
                p[b] += i;
                p[c] += j;
                p.map(|c| f64::from(c) * VOXEL)
            };
            let q = if side[a] > 0 {
                [at(0, 0), at(1, 0), at(1, 1), at(0, 1)]
            } else {
                [at(0, 0), at(0, 1), at(1, 1), at(1, 0)]
            };
            out.extend([[q[0], q[1], q[2]], [q[0], q[2], q[3]]]);
        }
    }
    out
}

/// The voxel of the trench's middle, by x and z, and the lone block's.
pub const TRENCH: [i32; 2] = [128, 320];
pub const BLOCK: [i32; 2] = [80, 256];

/// The drive's own digs and blocks: a trench one block wide and deep across the course of that name, and a block that
/// stands alone in the way of one side's wheels.
pub fn acts(field: &Field) -> Vec<Act> {
    let top = |x: i32, z: i32| [x, field.surface(x, z), z];
    let mut acts: Vec<Act> = (-8..8).map(|k| Act::Dig(top(TRENCH[0] + k, TRENCH[1]))).collect();
    acts.push(Act::Against(top(BLOCK[0], BLOCK[1]), [0, 1, 0], Stuff::Ground));
    acts
}
