//! The plants about a scene's middle, in the columns two to each side of it. A column past those isn't held, and of those
//! some aren't either.
//!
//! They lie in a recording as their kinds' count (u8), which is 0 where the ground knows no plants, and then nothing
//! follows. Else each kind comes, its radius and height in millimetres (2 × i32) and whether it is a tree (u8), then the
//! first column (2 × i32), the columns along x and z (2 × u8), and each column, x fastest: a byte for whether it is held,
//! and if so for each of its cells a byte for whether a plant stands in it, and that one's place (2 × i64), ground and
//! steepness (2 × i64) and kind (u8). How a plant looks isn't told, as it changes no body.

use mork_core::content::Toughness;
use mork_core::world::plants::{ColumnPlants, Plant, PlantId, PlantKind, PlantRules, PlantShape};

use super::cells::Cells;
use super::sweep::Limit;
use super::{Aabb, Axis, Ground, METRE, VOXEL};
use crate::drawn::Rng;
use crate::world::{ChunkPos, ColumnPos};

/// Units in the 256th of a voxel, in which a plant has its place.
pub const PART: i32 = VOXEL / 256;
/// A chunk's side and that of a plant's cell, in 256ths of a voxel.
const CHUNK: i32 = 16 * 256;
const CELL: i32 = CHUNK / 2;
/// Columns along x and along z.
const ALONG: i32 = 4;

pub struct Planted {
    pub(super) rules: Option<PlantRules>,
    pub(super) low: [i32; 2],
    pub(super) size: [u8; 2],
    /// x fastest.
    pub(super) columns: Vec<Option<ColumnPlants>>,
}

/// A plant's body in units from the low corner of a chunk.
#[derive(Clone, Copy)]
pub struct Trunk {
    pub column: ColumnPos,
    pub centre: [i64; 2],
    pub radius: i64,
    pub ground: i64,
    pub base: i64,
    pub top: i64,
    pub steep: i64,
    pub flat: bool,
}

impl Trunk {
    /// Whether less than `far` lies between the plant and the round of `body`, over or under it as well.
    fn reaches(&self, body: &Aabb, far: i64) -> bool {
        let middle = [0, 2].map(|i| i64::from(i32::midpoint(body.low[i], body.high[i])));
        let [x, z] = [0, 1].map(|i| middle[i] - self.centre[i]);
        let near = (i64::from(body.high[0]) - i64::from(body.low[0])) / 2 + self.radius + far;
        near > 0 && x.abs() < near && z.abs() < near && x * x + z * z < near * near
    }

    /// Whether the plant's side is within a 64th of a metre of `body`'s.
    pub fn touches(&self, body: &Aabb) -> bool {
        self.beside(body) && self.reaches(body, BY) && !self.reaches(body, -BY)
    }

    /// Whether it is as near on any side, over the plant and under it too.
    pub fn is_by(&self, body: &Aabb) -> bool {
        let level = i64::from(body.low[1]) < self.top + BY && self.base - BY < i64::from(body.high[1]);
        level && self.reaches(body, BY) && !self.holds(body)
    }

    /// Whether `body` is in the plant by more than that.
    pub fn holds(&self, body: &Aabb) -> bool {
        self.beside(body) && self.reaches(body, -BY)
    }

    /// Whether `body` stands on the plant's top.
    pub fn bears(&self, body: &Aabb) -> bool {
        self.flat && self.reaches(body, 0) && (i64::from(body.low[1]) - self.top).abs() < BY
    }

    fn beside(&self, body: &Aabb) -> bool {
        i64::from(body.low[1]) + BY < self.top && self.base < i64::from(body.high[1]) - BY
    }
}

/// How near is near, of what a step is told to be by: a 64th of a metre.
const BY: i64 = METRE as i64 / 64;

pub fn kind(radius_mm: i32, height_mm: i32, tree: bool) -> PlantKind {
    PlantKind {
        shape: PlantShape::Snag,
        radius_mm,
        height_mm,
        tree,
        toughness: Toughness { threshold: 0, durability: 1 },
    }
}

/// Those of `core/src/movement/facets/plants_tests.rs`.
const KINDS: [(i32, i32, bool); 6] = [
    (400, 440, false),
    (400, 250, false),
    (500, 6_000, true),
    (1_500, 1_300, false),
    (350, 2_400, true),
    (450, 850, false),
];
const LOW_ROCK: u8 = 0;
const TRUNK: u8 = 2;

impl Planted {
    /// Of ground that knows no plants.
    pub fn none() -> Self {
        Self { rules: None, low: [0; 2], size: [0; 2], columns: Vec::new() }
    }

    /// Plants strewn over `ground` about the low corner of its chunk `middle`, most of them standing where it is.
    pub fn strewn(r: &mut Rng, middle: ChunkPos, ground: &impl Ground) -> Self {
        let mut kinds = KINDS.map(|(radius, height, tree)| kind(radius, height, tree)).to_vec();
        // One of any size, and a stump, whose top bears nobody.
        kinds.push(kind(r.within(1, 1_500), r.within(1, 32_000), r.to(2) == 0));
        kinds.push(kind(r.within(1, 1_500), r.within(1, 1_000), true));
        let (dense, cold) = (r.one(&[20, 60, 100]), r.one(&[0, 0, 0, 5, 30]));
        let mut columns = Vec::new();
        for n in 0..ALONG * ALONG {
            if r.to(100) < cold {
                columns.push(None);
                continue;
            }
            let mut held = ColumnPlants::EMPTY;
            for (cell, plant) in held.plants.iter_mut().enumerate() {
                if r.to(100) < dense {
                    let low = [(n % ALONG, cell % 2), (n / ALONG, cell / 2)];
                    let at = low.map(|(column, cell)| (column - ALONG / 2) * CHUNK + cell as i32 * CELL + r.to(CELL));
                    let any = r.to(kinds.len() as i32) as u8;
                    let kind = r.one(&[LOW_ROCK, TRUNK, any, any]);
                    *plant = Some(standing(r, middle, ground, at, kind));
                }
            }
            columns.push(Some(held));
        }
        let low = [middle.x, middle.z].map(|c| c.saturating_sub(ALONG / 2));
        Self { rules: Some(PlantRules { kinds, countries: Vec::new() }), low, size: [ALONG as u8; 2], columns }
    }

    /// One of the kinds, and its radius in units.
    pub fn any_kind(&self, r: &mut Rng) -> (u8, i32) {
        let kinds = self.rules.as_ref().map_or(&[][..], |rules| &rules.kinds);
        let kind = r.to(kinds.len() as i32) as u8;
        (kind, kinds[usize::from(kind)].radius_units())
    }

    /// Puts a plant of `kind` at `at`, in 256ths of a voxel from the low corner of `middle`, for the one in its cell.
    pub fn put(&mut self, r: &mut Rng, middle: ChunkPos, ground: &impl Ground, at: [i32; 2], kind: u8) {
        let [x, z] = at.map(|c| c.div_euclid(CHUNK));
        let (Some(x), Some(z)) = (middle.x.checked_add(x), middle.z.checked_add(z)) else { return };
        let cell = at.map(|c| usize::from(c.rem_euclid(CHUNK) >= CELL));
        if let Some(number) = self.number(ColumnPos::new(x, z))
            && let Some(column) = &mut self.columns[number]
        {
            column.plants[cell[0] + 2 * cell[1]] = Some(standing(r, middle, ground, at, kind));
        }
    }

    /// Where the column at `at` lies among `columns`.
    fn number(&self, at: ColumnPos) -> Option<usize> {
        let [x, z] = [(at.x, 0), (at.z, 1)].map(|(at, i)| {
            usize::try_from(i64::from(at) - i64::from(self.low[i])).ok().filter(|&c| c < usize::from(self.size[i]))
        });
        Some(x? + usize::from(self.size[0]) * z?)
    }

    pub fn rules(&self) -> Option<&PlantRules> {
        self.rules.as_ref()
    }

    pub fn column(&self, at: ColumnPos) -> Option<ColumnPlants> {
        self.columns[self.number(at)?]
    }

    /// A word for the plant that is told of: 0 for none, and else one more than its number among all the cells.
    pub fn word(&self, id: Option<PlantId>) -> i32 {
        id.map_or(0, |id| {
            let column = self.number(id.column).expect("a plant that stands in a column");
            1 + 4 * column as i32 + i32::from(id.cell)
        })
    }

    /// Every plant that a body can meet, told from the low corner of `chunk`.
    pub fn trunks(&self, chunk: [i32; 3]) -> Vec<Trunk> {
        let Some(rules) = &self.rules else { return Vec::new() };
        let from = chunk.map(|c| i64::from(c) * i64::from(CHUNK) * i64::from(PART));
        let mut out = Vec::new();
        for (n, held) in self.columns.iter().enumerate() {
            let (x, z) = (n % usize::from(self.size[0]), n / usize::from(self.size[0]));
            let column = ColumnPos::new(self.low[0].wrapping_add(x as i32), self.low[1].wrapping_add(z as i32));
            let Some(held) = held.filter(|_| column.in_chunk_world()) else { continue };
            for plant in held.plants.iter().flatten() {
                let kind = rules.kind(plant.kind);
                let [x, z] = plant.centre_units();
                out.push(Trunk {
                    column,
                    centre: [x - from[0], z - from[2]],
                    radius: kind.radius_units().into(),
                    ground: plant.ground_y_units() - from[1],
                    base: plant.base_y_units(kind) - from[1],
                    top: plant.top_y_units(kind) - from[1],
                    steep: plant.steep,
                    flat: kind.flat_top(),
                });
            }
        }
        out
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        let Some(rules) = &self.rules else { return out.push(0) };
        out.push(rules.kinds.len() as u8);
        for kind in &rules.kinds {
            out.extend(kind.radius_mm.to_le_bytes());
            out.extend(kind.height_mm.to_le_bytes());
            out.push(kind.tree.into());
        }
        out.extend(self.low.iter().flat_map(|c| c.to_le_bytes()));
        out.extend(self.size);
        for column in &self.columns {
            out.push(column.is_some().into());
            for plant in column.iter().flat_map(|column| column.plants) {
                out.push(plant.is_some().into());
                let Some(Plant { at: [x, z], height, steep, kind, .. }) = plant else { continue };
                out.extend([x, z, height, steep].iter().flat_map(|c| c.to_le_bytes()));
                out.push(kind);
            }
        }
    }
}

/// How high the ground is at `at`, in 256ths of a voxel, both told from the low corner of `middle`.
fn level(ground: &impl Ground, middle: ChunkPos, at: [i32; 2]) -> Option<i32> {
    let ([x, z], high) = (at.map(|c| c * PART), 8 * METRE);
    let mut cells = Cells::new(Limit::LEVEL);
    cells.gather(ground, middle, &Aabb { low: [x, -high, z], high: [x + 1, high, z + 1] }).ok()?;
    let drop = Aabb { low: [x, high - 1, z], high: [x + 1, high, z + 1] };
    let fell = cells.sweep(&drop, Axis::Y, 1 - 2 * high);
    fell.met.map(|_| (high - 1 + fell.moved).div_euclid(PART))
}

/// A plant at `at` on `ground`, as steep as that is there, and now and then over it, in it or standing crooked.
fn standing(r: &mut Rng, middle: ChunkPos, ground: &impl Ground, at: [i32; 2], kind: u8) -> Plant {
    let here = level(ground, middle, at).unwrap_or_else(|| r.within(-CHUNK / 2, CHUNK / 2));
    let rises = |i: usize| {
        // Over half a metre about it.
        let of = |by: i32| level(ground, middle, std::array::from_fn(|k| at[k] + if k == i { by } else { 0 }));
        i64::from(of(128).zip(of(-128)).map_or(0, |(there, here)| there - here)) * 1024 / 256
    };
    let steep = match r.to(16) {
        0 => r.within(0, 4096).into(),
        1 => 0,
        _ => (rises(0).pow(2) + rises(1).pow(2)).isqrt().min(4096),
    };
    let (under, over) = (-r.within(0, 256), r.within(0, 1280));
    let off = r.one(&[0, 0, 0, 0, 0, 0, 0, under, over, 1]);
    let middle = [middle.x, middle.y, middle.z].map(|c| i64::from(c) * i64::from(CHUNK));
    Plant {
        at: [middle[0] + i64::from(at[0]), middle[2] + i64::from(at[1])],
        height: middle[1] + i64::from(here + off),
        steep,
        kind,
        large: false,
        look: 0,
    }
}
