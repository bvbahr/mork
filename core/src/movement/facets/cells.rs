//! The cells a body's step reads, gathered once: a step makes many sweeps over the same few cells, and the store is
//! asked for each chunk once. What lies outside what was gathered, or in a chunk that is not held, counts as solid,
//! and is told apart from the ground.

use super::chunk::{ChunkGround, Mark, Shapes, shape_in};
use super::depth::{self, Shape, filled, meeting};
use super::shapes::{self, Slant};
use super::sweep::{Face, Limit};
use super::{Aabb, CELL, CHUNK_CELLS, Ground, R_PLANT_MAX, VOXEL};
use crate::world::coords::EDGE;
use crate::world::plants::{PlantId, PlantRules};
use crate::world::shape::SolidShape;
use crate::world::{ChunkPos, ColumnPos};

/// The most cells a box may take. A walking body's reach of 3 by 5 by 3 fits.
pub const MOST_CELLS: usize = 64;
/// The most sweeps a replay may make across all of its steps, a look counted as one: at the dearest sweep price,
/// 5,200 sweeps stay within the 3 ms any-frame budget.
pub const REPLAY_SWEEPS: u32 = 5_200;
/// The cap on a tick's sweeps, a look counted as one: the smallest round number ordinary ground does not reach.
pub(super) const CAP: u32 = 384;

const CELL_SPAN: i32 = CELL / VOXEL;
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "a handful of cells")]
const CHUNK_SPAN: i32 = CHUNK_CELLS as i32;
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "a chunk is 16 voxels")]
const CHUNK_UNITS: i32 = EDGE as i32 * VOXEL;
/// Maximum standing plants gathered inline for one [`Cells::gather`] box (covers up to a 16 m × 16 m box).
pub(super) const MOST_PLANTS: usize = 32;
/// Maximum cold or unheld plant columns tracked inline for one [`Cells::gather`] box.
pub(super) const MOST_UNREAD_PLANT_COLS: usize = 16;

/// One standing plant cylinder gathered into origin-relative facet units.
#[derive(Clone, Copy, Debug)]
pub(super) struct GatheredPlant {
    pub(super) id: PlantId,
    pub(super) cx: i32,
    pub(super) cz: i32,
    pub(super) radius: i32,
    pub(super) base_y: i32,
    pub(super) top_y: i32,
    pub(super) flat_top: bool,
}

impl GatheredPlant {
    const EMPTY: Self = Self {
        id: PlantId::new(ColumnPos::new(0, 0), 0),
        cx: 0,
        cz: 0,
        radius: 0,
        base_y: 0,
        top_y: 0,
        flat_top: false,
    };
}

/// Origin-relative horizontal slab `[low[0], high[0]) x [low[1], high[1])` of a cold or unheld
/// plant column widened by [`R_PLANT_MAX`].
#[derive(Clone, Copy, Debug)]
pub(super) struct UnreadPlantCol {
    pub(super) low: [i32; 2],
    pub(super) high: [i32; 2],
}

impl UnreadPlantCol {
    const EMPTY: Self = Self { low: [0; 2], high: [0; 2] };
}

/// The bits of a cell's voxels from `first` to `last` along every axis, numbered as `dug` and `whole` have them.
#[inline]
fn voxels(first: [i32; 3], last: [i32; 3]) -> u64 {
    let run = |from: i32, to: i32| (u64::MAX >> (63 - to)) & (u64::MAX << from);
    let along_x = run(first[0], last[0]);
    let rows = run(4 * first[2], 4 * last[2] + 3) & 0x1111;
    let layers = run(16 * first[1], 16 * last[1] + 15) & 0x0001_0001_0001_0001;
    along_x * rows * layers
}

/// Whether every cell of the box asked for came from a chunk that is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gathered {
    Whole,
    Partly,
}

/// The box takes more cells than may be gathered. Nothing is held then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooLarge;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    Unread,
    Open,
    Solid,
    Mixed,
}

#[derive(Clone, Copy, Default)]
struct Cell {
    dug: u64,
    whole: u64,
    shape: Shape,
    kind: Kind,
    /// Whether a voxel of it has a shape. Only then are its `Cells::shapes` its own.
    shaped: bool,
}

/// A convex piece of what is solid, or for the field, a box in which the depth says what is solid.
pub(super) enum Piece<'a> {
    /// A box that is solid throughout.
    Block { low: [i32; 3], high: [i32; 3], face: Face },
    /// The slant in `voxel`, which shares volume with the asked region.
    Slant { slant: Slant, voxel: [i32; 3] },
    /// Natural ground. `clip` is the part of the asked region within `of`, the voxel or the cell that the ground is
    /// cut to; both are from `base`, the cell's low corner. `asks` has the tetrahedra in which the ground may share
    /// volume with `clip`, a bit each.
    Field { base: [i32; 3], shape: &'a Shape, clip: Aabb, of: Aabb, asks: u32 },
}

pub struct Cells {
    pub(super) limit: Limit,
    /// The first cell, in cells from the low corner of the chunk the places are measured from.
    low: [i32; 3],
    size: [i32; 3],
    held: [Cell; MOST_CELLS],
    /// The shapes of the held cells that have some. Apart from them, as the ground without any is the most of it.
    shapes: [Shapes; MOST_CELLS],
    /// What may be read of the ground: past it everything is solid to a sweep, gathered or not.
    pub(super) within: Aabb,
    /// How often a sweep or an overlap asked past it.
    pub(super) outside: core::cell::Cell<u32>,
    /// Sweeps and looks made since the last step or question began.
    pub(super) sweeps: core::cell::Cell<u32>,
    /// Sweeps left in an active replay, or `u32::MAX` outside a replay.
    pub(super) replay_left: core::cell::Cell<u32>,
    /// Set once a sweep or look is asked after `replay_left` reached zero.
    pub(super) replay_exhausted: core::cell::Cell<bool>,
    /// The cap on a tick's sweeps; tests may lift it to ask what happens without it.
    pub(super) cap: u32,
    /// Standing plants gathered for the current box (inline, zero allocation).
    pub(super) plants: [GatheredPlant; MOST_PLANTS],
    pub(super) plant_len: usize,
    /// Cold or unheld plant columns gathered for the current box (inline, zero allocation).
    pub(super) unread_plant_cols: [UnreadPlantCol; MOST_UNREAD_PLANT_COLS],
    pub(super) unread_plant_len: usize,
    /// Conservative overflow guard if a box spans more plants or unread columns than inline room.
    pub(super) plants_overflow: bool,
}

impl Cells {
    /// The slope limit the sweeps and the steps over these cells ask.
    #[must_use]
    pub const fn limit(&self) -> Limit {
        self.limit
    }

    /// Takes another world's limit, for cells that are kept from one world to the next.
    pub fn set_limit(&mut self, limit: Limit) {
        self.limit = limit;
    }

    /// With nothing gathered. `limit` says which facets a sweep tells of first.
    #[must_use]
    pub fn new(limit: Limit) -> Self {
        let within = Aabb { low: [0; 3], high: [0; 3] };
        let outside = core::cell::Cell::new(0);
        let sweeps = core::cell::Cell::new(0);
        Self {
            limit,
            low: [0; 3],
            size: [0; 3],
            held: [Cell::default(); MOST_CELLS],
            shapes: [Shapes::default(); MOST_CELLS],
            within,
            outside,
            sweeps,
            replay_left: core::cell::Cell::new(u32::MAX),
            replay_exhausted: core::cell::Cell::new(false),
            cap: CAP,
            plants: [GatheredPlant::EMPTY; MOST_PLANTS],
            plant_len: 0,
            unread_plant_cols: [UnreadPlantCol::EMPTY; MOST_UNREAD_PLANT_COLS],
            unread_plant_len: 0,
            plants_overflow: false,
        }
    }

    /// Consumes one sweep from an active replay's budget. Returns `false` and marks the replay exhausted once the
    /// budget has run out, so no further sweep or look runs.
    #[inline]
    pub(super) fn spend(&self) -> bool {
        let left = self.replay_left.get();
        if left == u32::MAX {
            return true;
        }
        if left == 0 {
            self.replay_exhausted.set(true);
            return false;
        }
        self.replay_left.set(left - 1);
        true
    }

    /// Whether the active replay asked for a sweep past its budget and is being thrown away.
    #[inline]
    pub(super) fn replay_exhausted(&self) -> bool {
        self.replay_exhausted.get()
    }

    /// Lets nothing past `bounds`, which lie within what was gathered, be read until the next gathering.
    pub(super) fn confine(&mut self, bounds: Aabb) {
        self.within = bounds;
    }

    /// Whether every chunk of what was gathered last was there.
    pub(super) fn read_every_chunk(&self) -> bool {
        let count: i32 = self.size.iter().product();
        let count = usize::try_from(count).expect("a few");
        self.held[..count].iter().all(|cell| cell.kind != Kind::Unread)
    }

    /// Whether `bounds` reach, along x and z, a plant column that was not there at the last gathering.
    pub(super) fn reaches_unread_plants(&self, bounds: &Aabb) -> bool {
        self.unread_plant_cols[..self.unread_plant_len]
            .iter()
            .any(|column| (0..2).all(|i| column.low[i] < bounds.high[2 * i] && bounds.low[2 * i] < column.high[i]))
    }

    /// How many sweeps, overlaps, and cell queries asked past what may be read, ever: a step that does has declared
    /// too short a reach.
    #[must_use]
    pub fn outside(&self) -> u32 {
        self.outside.get()
    }

    /// How many sweeps the last step or question made, a look counted as one.
    #[must_use]
    pub fn sweeps(&self) -> u32 {
        self.sweeps.get()
    }

    /// Whether the last step reached the cap on its sweeps.
    #[must_use]
    pub fn reached_cap(&self) -> bool {
        self.sweeps.get() >= self.cap
    }

    #[cfg(test)]
    pub(super) fn set_cap(&mut self, cap: u32) {
        self.cap = cap;
    }

    /// Gathers the cells that `bounds`, measured from chunk `origin`, takes a part of.
    ///
    /// # Errors
    ///
    /// `TooLarge` where they are more than `MOST_CELLS`.
    pub fn gather(&mut self, ground: &impl Ground, origin: ChunkPos, bounds: &Aabb) -> Result<Gathered, TooLarge> {
        self.size = [0; 3];
        self.within = Aabb { low: [0; 3], high: [0; 3] };
        self.plant_len = 0;
        self.unread_plant_len = 0;
        self.plants_overflow = false;
        let low = bounds.low.map(|c| c.div_euclid(CELL));
        let high = bounds.high.map(|c| (c - 1).div_euclid(CELL));
        let mut size = [0; 3];
        let mut count = 1_i64;
        for i in 0..3 {
            size[i] = (high[i] - low[i] + 1).max(0);
            count = count.saturating_mul(i64::from(size[i]));
        }
        if count > i64::try_from(MOST_CELLS).expect("a few") {
            return Err(TooLarge);
        }
        (self.low, self.size) = (low, size);
        self.within = self.extent();
        let mut whole = Gathered::Whole;
        // A chunk at a time, so that the store is asked for each once.
        let chunks = |i: usize| low[i].div_euclid(CHUNK_SPAN)..=high[i].div_euclid(CHUNK_SPAN);
        for cy in chunks(1) {
            for cz in chunks(2) {
                for cx in chunks(0) {
                    let held = ground.chunk(ChunkPos::new(origin.x + cx, origin.y + cy, origin.z + cz));
                    if held.is_none() {
                        whole = Gathered::Partly;
                    }
                    self.copy([cx, cy, cz].map(|c| c * CHUNK_SPAN), held);
                }
            }
        }
        if let Some(rules) = ground.plant_rules()
            && !self.gather_plants(ground, rules, origin, bounds)
        {
            whole = Gathered::Partly;
        }
        Ok(whole)
    }

    /// Gathers standing plants (and cold/unheld plant column slabs) for every chunk column within
    /// `bounds` widened horizontally by [`R_PLANT_MAX`]. Returns `false` if any in-world column
    /// was unheld.
    fn gather_plants(&mut self, ground: &impl Ground, rules: &PlantRules, origin: ChunkPos, bounds: &Aabb) -> bool {
        if (0..3).any(|i| bounds.high[i] <= bounds.low[i]) {
            return true;
        }
        let x_first = bounds.low[0].saturating_sub(R_PLANT_MAX).div_euclid(CHUNK_UNITS);
        let x_last = (bounds.high[0].saturating_add(R_PLANT_MAX) - 1).div_euclid(CHUNK_UNITS);
        let z_first = bounds.low[2].saturating_sub(R_PLANT_MAX).div_euclid(CHUNK_UNITS);
        let z_last = (bounds.high[2].saturating_add(R_PLANT_MAX) - 1).div_euclid(CHUNK_UNITS);
        let chunk_u = i64::from(CHUNK_UNITS);
        let ox = i64::from(origin.x) * chunk_u;
        let oy = i64::from(origin.y) * chunk_u;
        let oz = i64::from(origin.z) * chunk_u;
        let bound_low = bounds.low.map(i64::from);
        let bound_high = bounds.high.map(i64::from);
        let mut whole = true;
        for cz in z_first..=z_last {
            for cx in x_first..=x_last {
                let (Some(wx), Some(wz)) = (origin.x.checked_add(cx), origin.z.checked_add(cz)) else {
                    whole = false;
                    self.plants_overflow = true;
                    continue;
                };
                let col = ColumnPos::new(wx, wz);
                if !col.in_chunk_world() {
                    continue;
                }
                let Some(col_plants) = ground.plant_column(col) else {
                    whole = false;
                    let slab = UnreadPlantCol {
                        low: [
                            cx.saturating_mul(CHUNK_UNITS).saturating_sub(R_PLANT_MAX),
                            cz.saturating_mul(CHUNK_UNITS).saturating_sub(R_PLANT_MAX),
                        ],
                        high: [
                            cx.saturating_add(1).saturating_mul(CHUNK_UNITS).saturating_add(R_PLANT_MAX),
                            cz.saturating_add(1).saturating_mul(CHUNK_UNITS).saturating_add(R_PLANT_MAX),
                        ],
                    };
                    if self.unread_plant_len < MOST_UNREAD_PLANT_COLS {
                        self.unread_plant_cols[self.unread_plant_len] = slab;
                        self.unread_plant_len += 1;
                    } else {
                        self.plants_overflow = true;
                    }
                    continue;
                };
                for (id, plant) in col_plants.iter(col) {
                    let kind = rules.kind(plant.kind);
                    let radius = kind.radius_units();
                    let radius64 = i64::from(radius);
                    let [px, pz] = plant.centre_units();
                    let rx = px - ox;
                    let rz = pz - oz;
                    if rx + radius64 <= bound_low[0]
                        || rx - radius64 >= bound_high[0]
                        || rz + radius64 <= bound_low[2]
                        || rz - radius64 >= bound_high[2]
                    {
                        continue;
                    }
                    let base_y64 = plant.base_y_units(kind) - oy;
                    let top_y64 = plant.top_y_units(kind) - oy;
                    if top_y64 <= bound_low[1] || base_y64 >= bound_high[1] {
                        continue;
                    }
                    let clamp_i32 = |v: i64| -> i32 {
                        i32::try_from(v.clamp(i64::from(i32::MIN + 1), i64::from(i32::MAX - 1)))
                            .expect("clamped to i32")
                    };
                    if self.plant_len < MOST_PLANTS {
                        self.plants[self.plant_len] = GatheredPlant {
                            id,
                            cx: clamp_i32(rx),
                            cz: clamp_i32(rz),
                            radius,
                            base_y: clamp_i32(base_y64),
                            top_y: clamp_i32(top_y64),
                            flat_top: kind.flat_top(),
                        };
                        self.plant_len += 1;
                    } else {
                        self.plants_overflow = true;
                    }
                }
            }
        }
        whole
    }

    /// Takes over the gathered cells of the chunk whose first cell is `first`.
    fn copy(&mut self, first: [i32; 3], held: Option<&ChunkGround>) {
        let from: [i32; 3] = std::array::from_fn(|i| self.low[i].max(first[i]));
        let to: [i32; 3] = std::array::from_fn(|i| (self.low[i] + self.size[i]).min(first[i] + CHUNK_SPAN));
        for y in from[1]..to[1] {
            for z in from[2]..to[2] {
                for x in from[0]..to[0] {
                    let slot = self.slot([x, y, z]);
                    let cell = &mut self.held[slot];
                    let Some(chunk) = held else {
                        *cell = Cell::default();
                        continue;
                    };
                    #[allow(clippy::cast_sign_loss, reason = "within the chunk")]
                    let [x, y, z] = [x - first[0], y - first[1], z - first[2]].map(|c| c as usize);
                    let n = x + CHUNK_CELLS * (z + CHUNK_CELLS * y);
                    (cell.dug, cell.whole) = (chunk.dug[n], chunk.whole[n]);
                    cell.shaped = chunk.shaped >> n & 1 != 0;
                    if cell.shaped {
                        self.shapes[slot] = chunk.shapes[n];
                    }
                    cell.kind = if chunk.solid >> n & 1 != 0 {
                        Kind::Solid
                    } else if chunk.open >> n & 1 != 0 {
                        Kind::Open
                    } else {
                        cell.shape = Shape::of(&chunk.cell(n));
                        Kind::Mixed
                    };
                }
            }
        }
    }

    #[inline]
    fn slot(&self, cell: [i32; 3]) -> usize {
        let [x, y, z] = std::array::from_fn(|i| cell[i] - self.low[i]);
        #[allow(clippy::cast_sign_loss, reason = "a gathered cell")]
        let slot = (x + self.size[0] * (y + self.size[1] * z)) as usize;
        slot
    }

    /// The space the gathered cells fill.
    pub(super) fn extent(&self) -> Aabb {
        Aabb { low: self.low.map(|c| c * CELL), high: std::array::from_fn(|i| (self.low[i] + self.size[i]) * CELL) }
    }

    /// Whether any cell that `region` meets has a voxel marked dug or whole, or `region` reaches past what may be
    /// read.
    #[must_use]
    pub(super) fn marked(&self, region: &Aabb) -> bool {
        if (0..3).any(|i| region.high[i] <= region.low[i]) {
            return false;
        }
        let within = self.within;
        if (0..3).any(|i| region.low[i] < within.low[i] || region.high[i] > within.high[i]) {
            self.outside.set(self.outside.get().saturating_add(1));
            return true;
        }
        let low = region.low.map(|c| c.div_euclid(CELL));
        let high = region.high.map(|c| (c - 1).div_euclid(CELL));
        for z in low[2]..=high[2] {
            for y in low[1]..=high[1] {
                for x in low[0]..=high[0] {
                    let cell = &self.held[self.slot([x, y, z])];
                    if cell.dug | cell.whole != 0 {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Whether the field fills `voxel`'s middle and its mark, where `voxel` is in voxels from the gathered chunk.
    /// Returns `None` when `voxel` lies in an unheld chunk, or past what may be read (which is counted in `outside`).
    #[must_use]
    pub(super) fn natural(&self, voxel: [i32; 3]) -> Option<(bool, Option<Mark>)> {
        let middle = voxel.map(|c| c * VOXEL + VOXEL / 2);
        let within = self.within;
        if (0..3).any(|i| middle[i] < within.low[i] || middle[i] >= within.high[i]) {
            self.outside.set(self.outside.get().saturating_add(1));
            return None;
        }
        let at = voxel.map(|c| c.div_euclid(CELL_SPAN));
        let slot = self.slot(at);
        let cell = &self.held[slot];
        if cell.kind == Kind::Unread {
            return None;
        }
        let within_cell = voxel.map(|c| c.rem_euclid(CELL_SPAN));
        let bit = within_cell[0] + CELL_SPAN * (within_cell[2] + CELL_SPAN * within_cell[1]);
        let mark = if cell.dug >> bit & 1 != 0 {
            Some(Mark::Nothing)
        } else if cell.whole >> bit & 1 != 0 {
            #[allow(clippy::cast_sign_loss, reason = "within a cell")]
            let shape = cell.shaped.then(|| shape_in(&self.shapes[slot], bit as usize)).flatten();
            Some(shape.map_or(Mark::Whole, Mark::Shaped))
        } else {
            None
        };
        let filled = match cell.kind {
            Kind::Solid => true,
            Kind::Open => false,
            Kind::Mixed => depth::of(&cell.shape, within_cell.map(|c| c * VOXEL + VOXEL / 2)) > 0,
            Kind::Unread => unreachable!("handled above"),
        };
        Some((filled, mark))
    }

    /// The level of a floor whose top voxel is `voxel`: how many voxels it was built above the natural ground of its
    /// column, or dug below it, clipped to −2..=2, or `None` when a voxel needed to decide it is not held. `of` is
    /// `voxel`'s own field and mark, looked up once by the caller.
    fn level(&self, voxel: [i32; 3], (filled, mark): (bool, Option<Mark>), asked: &mut impl FnMut()) -> Option<i32> {
        if filled {
            let mut dug = |up: i32| {
                asked();
                self.natural([voxel[0], voxel[1] + up, voxel[2]]).map(|of| of == (true, Some(Mark::Nothing)))
            };
            return Some(if !dug(1)? {
                0
            } else if !dug(2)? {
                -1
            } else {
                -2
            });
        }
        if !mark.is_some_and(Mark::is_built) {
            return Some(0);
        }
        asked();
        Some(cube_level(self.natural([voxel[0], voxel[1] - 1, voxel[2]])?))
    }

    /// The lowest and highest floor levels under `body`'s feet, or `None` when any voxel needed to decide a level is
    /// not held. Of the shapes, those bear the feet whose solid is in the thinnest slab right under them, and count as
    /// the cubes they replace. Feet between voxel planes rest on natural ground or on a shape: where there is no shape
    /// under them, no voxel is asked.
    #[must_use]
    pub(super) fn levels(&self, body: &Aabb, mut asked: impl FnMut()) -> Option<(i32, i32)> {
        let slab =
            Aabb { low: [body.low[0], body.low[1] - 1, body.low[2]], high: [body.high[0], body.low[1], body.high[2]] };
        let between = body.low[1].rem_euclid(VOXEL) != 0;
        if between && !self.shaped(&slab) {
            return Some((0, 0));
        }
        let y = slab.low[1].div_euclid(VOXEL);
        let (low, high) = (body.low.map(|c| c.div_euclid(VOXEL)), body.high.map(|c| (c - 1).div_euclid(VOXEL)));
        let mut out: Option<(i32, i32)> = None;
        for z in low[2]..=high[2] {
            for x in low[0]..=high[0] {
                let voxel = [x, y, z];
                asked();
                let of = self.natural(voxel)?;
                let k = match of.1 {
                    Some(Mark::Nothing) => continue,
                    Some(Mark::Shaped(shape)) if !shapes::meets(shape, voxel.map(|c| c * VOXEL), &slab) => continue,
                    Some(_) => self.level(voxel, of, &mut asked)?,
                    None => {
                        let mut under = slab;
                        for i in [0, 2] {
                            under.low[i] = under.low[i].max(voxel[i] * VOXEL);
                            under.high[i] = under.high[i].min((voxel[i] + 1) * VOXEL);
                        }
                        if !self.overlaps_ground(&under) {
                            continue;
                        }
                        // Natural ground that reaches between the planes was not built or dug to there.
                        if between { 0 } else { self.level(voxel, of, &mut asked)? }
                    }
                };
                out = Some(out.map_or((k, k), |(a, b)| (a.min(k), b.max(k))));
            }
        }
        Some(out.unwrap_or((0, 0)))
    }

    /// Whether a cell that `region` meets, and that lies within what may be read, has a shape in it.
    fn shaped(&self, region: &Aabb) -> bool {
        let within = self.within;
        let low: [i32; 3] = std::array::from_fn(|i| region.low[i].max(within.low[i]).div_euclid(CELL));
        let high: [i32; 3] = std::array::from_fn(|i| (region.high[i].min(within.high[i]) - 1).div_euclid(CELL));
        (low[2]..=high[2])
            .any(|z| (low[1]..=high[1]).any(|y| (low[0]..=high[0]).any(|x| self.held[self.slot([x, y, z])].shaped)))
    }

    /// Calls `f` with every piece that `region` may share volume with. The region lies within the gathered space.
    #[inline]
    pub(super) fn each_piece<'a>(&'a self, region: &Aabb, mut f: impl FnMut(Piece<'a>)) {
        if (0..3).any(|i| region.high[i] <= region.low[i]) {
            return;
        }
        let low = region.low.map(|c| c.div_euclid(CELL));
        let high = region.high.map(|c| (c - 1).div_euclid(CELL));
        for z in low[2]..=high[2] {
            for y in low[1]..=high[1] {
                for x in low[0]..=high[0] {
                    self.cell_pieces([x, y, z], region, &mut f);
                }
            }
        }
    }

    #[inline]
    fn cell_pieces<'a>(&'a self, at: [i32; 3], region: &Aabb, f: &mut impl FnMut(Piece<'a>)) {
        let slot = self.slot(at);
        let cell = &self.held[slot];
        let marked = cell.dug | cell.whole != 0;
        if cell.kind == Kind::Open && !marked {
            return;
        }
        let base = at.map(|c| c * CELL);
        let block = |low: [i32; 3], edge: i32, face: Face| Piece::Block { low, high: low.map(|c| c + edge), face };
        if cell.kind == Kind::Unread {
            f(block(base, CELL, Face::Unread));
            return;
        }
        let clip = Aabb {
            low: std::array::from_fn(|i| (region.low[i] - base[i]).max(0)),
            high: std::array::from_fn(|i| (region.high[i] - base[i]).min(CELL)),
        };
        if !marked {
            if cell.kind == Kind::Solid {
                // Natural ground met from outside of it: something was dug away in front of it.
                f(block(base, CELL, Face::Cut));
            } else {
                let asks = meeting(&clip) & cell.shape.holds;
                f(Piece::Field { base, shape: &cell.shape, clip, of: Aabb { low: [0; 3], high: [CELL; 3] }, asks });
            }
            return;
        }
        if cell.shaped {
            Self::voxel_pieces::<true>(cell, &self.shapes[slot], at, clip, f);
        } else {
            Self::voxel_pieces::<false>(cell, &Shapes::default(), at, clip, f);
        }
    }

    /// The pieces of a cell with voxels marked in it, voxel by voxel. Kept apart, as among the code for the other cells
    /// it slows them, and those with a shape apart from those `SHAPED` says have none.
    #[inline(never)]
    fn voxel_pieces<'a, const SHAPED: bool>(
        cell: &'a Cell,
        shapes: &Shapes,
        at: [i32; 3],
        clip: Aabb,
        f: &mut impl FnMut(Piece<'a>),
    ) {
        let base = at.map(|c| c * CELL);
        let block = |low: [i32; 3], edge: i32, face: Face| Piece::Block { low, high: low.map(|c| c + edge), face };
        let first = clip.low.map(|c| c / VOXEL);
        let last = clip.high.map(|c| (c - 1) / VOXEL);
        let touched = voxels(first, last);
        let natural = if cell.kind == Kind::Open { 0 } else { !(cell.dug | cell.whole) & touched };
        // The natural ground of the voxels is part of the whole cell's, which is asked once, for all of them.
        let filling = if cell.kind == Kind::Mixed && natural != 0 { filled(&cell.shape, &clip) } else { 0 };
        let mut left = cell.whole & touched;
        if cell.kind == Kind::Solid || filling != 0 {
            left |= natural;
        }
        if left == 0 {
            return;
        }
        for k in first[2]..=last[2] {
            for j in first[1]..=last[1] {
                for i in first[0]..=last[0] {
                    let bit = i + CELL_SPAN * (k + CELL_SPAN * j);
                    if left >> bit & 1 == 0 {
                        continue;
                    }
                    let from = [i, j, k].map(|c| c * VOXEL);
                    let corner: [i32; 3] = std::array::from_fn(|a| base[a] + from[a]);
                    if cell.whole >> bit & 1 != 0 {
                        let voxel = [at[0] * CELL_SPAN + i, at[1] * CELL_SPAN + j, at[2] * CELL_SPAN + k];
                        #[allow(clippy::cast_sign_loss, reason = "within a cell")]
                        let shape = if SHAPED { shape_in(shapes, bit as usize) } else { None };
                        match shape {
                            None => f(block(corner, VOXEL, Face::Cube(voxel))),
                            Some(shape) => {
                                let asked = Aabb {
                                    low: std::array::from_fn(|a| base[a] + clip.low[a]),
                                    high: std::array::from_fn(|a| base[a] + clip.high[a]),
                                };
                                if shapes::meets(shape, corner, &asked) {
                                    f(shaped_piece(shape, corner, voxel));
                                }
                            }
                        }
                    } else if cell.kind == Kind::Solid {
                        f(block(corner, VOXEL, Face::Cut));
                    } else {
                        let of = Aabb { low: from, high: from.map(|c| c + VOXEL) };
                        let clip = Aabb {
                            low: std::array::from_fn(|a| clip.low[a].max(of.low[a])),
                            high: std::array::from_fn(|a| clip.high[a].min(of.high[a])),
                        };
                        let asks = filling & meeting(&clip);
                        if asks != 0 {
                            f(Piece::Field { base, shape: &cell.shape, clip, of, asks });
                        }
                    }
                }
            }
        }
    }
}

/// The piece of a shape in `voxel`, whose low corner is `corner`.
fn shaped_piece<'a>(shape: SolidShape, corner: [i32; 3], voxel: [i32; 3]) -> Piece<'a> {
    match (shape, shapes::thin(shape, corner)) {
        (_, Some(Aabb { low, high })) => Piece::Block { low, high, face: Face::Cube(voxel) },
        (SolidShape::Slant(uphill), None) => Piece::Slant { slant: Slant { corner, uphill }, voxel },
        (SolidShape::Panel(_) | SolidShape::Post, None) => unreachable!("a post and a panel are thin"),
    }
}

/// Level of a whole cube whose own middle the field does not fill, from the voxel right under it.
/// A block with nothing under it counts as 2 so hanging blocks over air stay held, rather than letting a walk climb
/// shelves and sills.
fn cube_level(under: (bool, Option<Mark>)) -> i32 {
    if under.0 { 1 } else { 2 }
}

#[cfg(test)]
mod tests {
    use super::super::patches::Store;
    use super::super::tests::ground_of;
    use super::super::walk_tests::LIMIT;
    use super::*;
    use crate::movement::facets::METRE;

    fn gather(ground: &Store, bounds: Aabb) -> Cells {
        let mut cells = Cells::new(LIMIT);
        let held = cells.gather(ground, ChunkPos::new(0, 0, 0), &bounds).expect("fits");
        assert_eq!(held, Gathered::Whole);
        cells.confine(bounds);
        cells
    }

    fn box_at(low: [i32; 3], high: [i32; 3]) -> Aabb {
        Aabb { low, high }
    }

    #[test]
    fn natural_agrees_with_chunks_across_borders_and_counts_outside() {
        let mut ground = ground_of([-1; 3], [2; 3], |[x, y, z]| 1.3 + 0.25 * x - 0.15 * z - y);
        ground.set_mark([0, 1, 0], Some(Mark::Nothing));
        ground.set_mark([-1, 2, -1], Some(Mark::Whole));
        ground.set_mark([3, 0, 4], Some(Mark::Whole));
        let bounds = box_at([-2 * VOXEL; 3], [6 * VOXEL; 3]);
        let cells = gather(&ground, bounds);
        for y in -2_i32..6 {
            for z in -2_i32..6 {
                for x in -2_i32..6 {
                    let v = [x, y, z];
                    let chunk = ground
                        .chunk(ChunkPos::new(x.div_euclid(16), y.div_euclid(16), z.div_euclid(16)))
                        .expect("chunk");
                    let within = v.map(|c| usize::try_from(c.rem_euclid(16)).expect("in chunk"));
                    assert_eq!(cells.natural(v), Some((chunk.filled(within), chunk.mark(within))), "voxel {v:?}");
                }
            }
        }
        assert_eq!(cells.outside(), 0);
        // Past the confined box, both natural and marked count as outside.
        assert_eq!(cells.natural([6, 0, 0]), None);
        assert_eq!(cells.outside(), 1);
        assert!(cells.marked(&box_at([-2 * VOXEL; 3], [6 * VOXEL + 1; 3])));
        assert_eq!(cells.outside(), 2);
    }

    #[test]
    fn marked_reads_cell_flags_within_bounds() {
        let mut ground = ground_of([-1; 3], [2; 3], |[_, y, _]| -y);
        let bounds = box_at([0; 3], [2 * CELL; 3]);
        let untouched = gather(&ground, bounds);
        assert!(!untouched.marked(&box_at([VOXEL; 3], [3 * VOXEL; 3])));
        assert_eq!(untouched.outside(), 0);

        ground.set_mark([5, 1, 2], Some(Mark::Whole));
        let with_cube = gather(&ground, bounds);
        assert!(!with_cube.marked(&box_at([0; 3], [CELL; 3])), "unmarked cell");
        assert!(with_cube.marked(&box_at([CELL, 0, 0], [2 * CELL, CELL, CELL])), "marked cell");
        assert_eq!(with_cube.outside(), 0);
    }

    #[test]
    fn levels_follow_the_table_and_read_each_voxel_once() {
        // Natural ground at 0.65 m (1.3 voxels): y <= 0 filled, y = 1 sliver (unfilled at middle 0.75 m).
        let mut ground = ground_of([-1; 3], [2; 3], |[_, y, _]| 1.3 - y);
        // Dug 1-deep (y = 0, 1 dug) at x = 0, z = 0 -> floor at y = -1 is -1.
        ground.set_mark([0, 1, 0], Some(Mark::Nothing));
        ground.set_mark([0, 0, 0], Some(Mark::Nothing));
        // Dug 2-deep (y = -1, 0, 1 dug) at x = 1, z = 0 -> floor at y = -2 is -2.
        for y in -1..=1 {
            ground.set_mark([1, y, 0], Some(Mark::Nothing));
        }
        // Dug 2-deep with lower voxel (y = -1) put back at x = 2, z = 0 -> floor at y = -1 is -1.
        for y in 0..=1 {
            ground.set_mark([2, y, 0], Some(Mark::Nothing));
        }
        ground.set_mark([2, -1, 0], Some(Mark::Whole));
        // Sliver dug alone at x = 3, z = 0 -> floor at y = 0 is still 0 (sliver not filled).
        ground.set_mark([3, 1, 0], Some(Mark::Nothing));
        // Single cube at [0, 1, 2] over filled y = 0 -> level 1.
        ground.set_mark([0, 1, 2], Some(Mark::Whole));
        // Double cube at [1, 1..=2, 2] -> top at y = 2 is level 2.
        ground.set_mark([1, 1, 2], Some(Mark::Whole));
        ground.set_mark([1, 2, 2], Some(Mark::Whole));
        // Hanging cube at [2, 2, 2] over open air y = 1 -> level 2.
        ground.set_mark([2, 2, 2], Some(Mark::Whole));

        let bounds = box_at([-CELL; 3], [2 * CELL; 3]);
        let cells = gather(&ground, bounds);
        let stand_on = |v: [i32; 3]| {
            let low = [v[0] * VOXEL + VOXEL / 4, (v[1] + 1) * VOXEL, v[2] * VOXEL + VOXEL / 4];
            box_at(low, [low[0] + VOXEL / 2, low[1] + METRE, low[2] + VOXEL / 2])
        };

        // 1-deep hole -> -1 (reads v, v+1, v+2 = 3 lookups).
        let mut reads = 0;
        assert_eq!(cells.levels(&stand_on([0, -1, 0]), || reads += 1), Some((-1, -1)));
        assert_eq!(reads, 3);
        // 2-deep hole -> -2 (3 lookups).
        reads = 0;
        assert_eq!(cells.levels(&stand_on([1, -2, 0]), || reads += 1), Some((-2, -2)));
        assert_eq!(reads, 3);
        // 2-deep refilled by 1 -> -1 (3 lookups).
        reads = 0;
        assert_eq!(cells.levels(&stand_on([2, -1, 0]), || reads += 1), Some((-1, -1)));
        assert_eq!(reads, 3);
        // Sliver dug alone -> 0 (reads v, v+1 = 2 lookups).
        reads = 0;
        assert_eq!(cells.levels(&stand_on([3, 0, 0]), || reads += 1), Some((0, 0)));
        assert_eq!(reads, 2);
        // Single cube -> 1 (reads v once, then v-1 = 2 lookups, not 3).
        reads = 0;
        assert_eq!(cells.levels(&stand_on([0, 1, 2]), || reads += 1), Some((1, 1)));
        assert_eq!(reads, 2);
        // Second cube -> 2 (2 lookups).
        reads = 0;
        assert_eq!(cells.levels(&stand_on([1, 2, 2]), || reads += 1), Some((2, 2)));
        assert_eq!(reads, 2);
        // Hanging cube over air -> 2 (2 lookups).
        reads = 0;
        assert_eq!(cells.levels(&stand_on([2, 2, 2]), || reads += 1), Some((2, 2)));
        assert_eq!(reads, 2);
        // Spanning [0, 2, 2] (air) and [1, 2, 2] (level 2): air is skipped so level is (2, 2).
        let spanning = box_at(
            [VOXEL / 2, 3 * VOXEL, 2 * VOXEL + VOXEL / 4],
            [3 * VOXEL / 2, 3 * VOXEL + METRE, 2 * VOXEL + 3 * VOXEL / 4],
        );
        assert_eq!(cells.levels(&spanning, || {}), Some((2, 2)));
        // Mixed floor of natural ground (level 0) beside a single cube (level 1):
        // x <= 4 is flat at height 2 voxels (y = 1 top at 2 * VOXEL); x > 4 drops by 1.5 voxels per voxel so
        // [4, 0, 0] is filled at middle 0.5 (h = 1.25) while [4, 1, 0] is not filled at middle 1.5 (h = 1.25).
        let mut rim =
            ground_of([-1; 3], [2; 3], |[x, y, _]| if x <= 4.0 { 2.0 - y } else { 2.0 - 1.5 * (x - 4.0) - y });
        let sliver_cells = gather(&rim, bounds);
        assert_eq!(
            sliver_cells.natural([4, 1, 0]),
            Some((false, None)),
            "sliver at [4, 1, 0] is not filled at its middle"
        );
        // Without a cube at [4, 1, 0], the sliver reaches 2 * VOXEL at x = 4 and gives level 0 (row 4 of the table).
        let on_sliver =
            box_at([4 * VOXEL, 2 * VOXEL, VOXEL / 4], [4 * VOXEL + VOXEL / 2, 2 * VOXEL + METRE, 3 * VOXEL / 4]);
        assert_eq!(sliver_cells.levels(&on_sliver, || {}), Some((0, 0)), "sliver facet is level 0");

        rim.set_mark([4, 1, 0], Some(Mark::Whole));
        let rim_cells = gather(&rim, bounds);
        assert_eq!(rim_cells.natural([3, 1, 0]), Some((true, None)));
        assert_eq!(rim_cells.natural([3, 2, 0]), Some((false, None)));
        assert_eq!(rim_cells.natural([4, 0, 0]), Some((true, None)));
        assert_eq!(rim_cells.natural([4, 1, 0]), Some((false, Some(Mark::Whole))));
        let mixed = box_at(
            [3 * VOXEL + VOXEL / 2, 2 * VOXEL, VOXEL / 4],
            [4 * VOXEL + VOXEL / 2, 2 * VOXEL + METRE, 3 * VOXEL / 4],
        );
        assert_eq!(rim_cells.levels(&mixed, || {}), Some((0, 1)), "lowest and highest across mixed floor");
        // Between voxel planes: returns (0, 0) with zero lookups.
        reads = 0;
        assert_eq!(rim_cells.levels(&mixed.moved(super::super::Axis::Y, 1), || reads += 1), Some((0, 0)));
        assert_eq!(reads, 0);
        assert_eq!((cells.outside(), sliver_cells.outside(), rim_cells.outside()), (0, 0, 0));
    }

    #[test]
    fn unheld_chunk_is_unknown_for_levels_but_stays_solid_to_sweeps() {
        struct Missing<'a> {
            store: &'a Store,
            hide_cy: i32,
        }
        impl Ground for Missing<'_> {
            fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
                (at.y != self.hide_cy).then(|| self.store.chunk(at)).flatten()
            }
        }
        let mut ground = ground_of([0, -1, 0], [1, 1, 1], |[_, y, _]| 2.0 - y);
        // Cube at [2, 0, 2] (cy = 0) with y = 0 open above [2, -1, 2] (cy = -1): use open ground at x = 0..16.
        let mut open = ground_of([0, -1, 0], [1, 1, 1], |[_, y, _]| -2.0 - y);
        open.set_mark([2, 0, 2], Some(Mark::Whole));
        let bounds = box_at([0, -CELL, 0], [CELL, CELL, CELL]);
        let stand_on = |v: [i32; 3]| {
            let low = [v[0] * VOXEL + VOXEL / 4, (v[1] + 1) * VOXEL, v[2] * VOXEL + VOXEL / 4];
            box_at(low, [low[0] + VOXEL / 2, low[1] + METRE / 4, low[2] + VOXEL / 2])
        };

        let mut held_cube = Cells::new(LIMIT);
        assert_eq!(held_cube.gather(&open, ChunkPos::new(0, 0, 0), &bounds), Ok(Gathered::Whole));
        held_cube.confine(bounds);
        assert_eq!(held_cube.levels(&stand_on([2, 0, 2]), || {}), Some((2, 2)));

        let mut unheld_cube = Cells::new(LIMIT);
        assert_eq!(
            unheld_cube.gather(&Missing { store: &open, hide_cy: -1 }, ChunkPos::new(0, 0, 0), &bounds),
            Ok(Gathered::Partly)
        );
        unheld_cube.confine(bounds);
        assert_eq!(unheld_cube.natural([2, -1, 2]), None);
        assert_eq!(unheld_cube.levels(&stand_on([2, 0, 2]), || {}), None);
        assert!(unheld_cube.overlaps(&box_at([VOXEL, -VOXEL, VOXEL], [2 * VOXEL, 0, 2 * VOXEL])), "still solid");
        assert_eq!(unheld_cube.outside(), 0);

        // Dug floor at y = -2 (cy = -1) with y = -1 and y = 0 dug (2-deep): held -> -2, unheld cy = 0 -> None.
        ground.set_mark([2, -1, 2], Some(Mark::Nothing));
        ground.set_mark([2, 0, 2], Some(Mark::Nothing));
        let mut held_dug = Cells::new(LIMIT);
        assert_eq!(held_dug.gather(&ground, ChunkPos::new(0, 0, 0), &bounds), Ok(Gathered::Whole));
        held_dug.confine(bounds);
        assert_eq!(held_dug.levels(&stand_on([2, -2, 2]), || {}), Some((-2, -2)));

        let mut unheld_dug = Cells::new(LIMIT);
        assert_eq!(
            unheld_dug.gather(&Missing { store: &ground, hide_cy: 0 }, ChunkPos::new(0, 0, 0), &bounds),
            Ok(Gathered::Partly)
        );
        unheld_dug.confine(bounds);
        assert_eq!(unheld_dug.levels(&stand_on([2, -2, 2]), || {}), None);
        // Undug filled voxel at y = -1 needs up1 at y = 0 (unheld cy = 0), so its level is unknown too.
        assert_eq!(unheld_dug.levels(&stand_on([3, -1, 2]), || {}), None);
        assert_eq!(unheld_dug.outside(), 0);
    }
}
