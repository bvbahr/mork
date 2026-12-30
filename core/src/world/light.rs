//! Light (D-DN5S2O3ILYK6OQWP): two channels of `0..=MAX_LIGHT`. Sky light is full in every open
//! voxel above its column's top and spreads from there; block light starts at emitting blocks.
//! Both fall by one for each open voxel they cross, and stop at opaque ones.
//!
//! So the light of a voxel is a function of the blocks within `MAX_LIGHT` voxels of it and of the
//! column tops there, and nothing else: no light is carried from chunk to chunk, a chunk is lit
//! from its neighbourhood alone, any time, in any order, and gets the same light however its
//! neighbours came. A `LightVolume` lights one chunk's neighbourhood, and is the sim's light model,
//! so that the mesh and, once it reads light, the server's perception read the same values.
//!
//! A carried light is block light that moves (D-KVS3DS6QHWFJRKUP): a point light floods from
//! its carrier's eye voxel by the same rule, and an actor is drawn by the light its body stands in.
//! Both are lit in an `ActorBox`, the box around one actor, by the flood every box shares (`Flood`),
//! so a carried light and a lamp of one level light a room alike.

use super::block::{AIR, Facing, MorkBlockId, MorkBlockTable};
use super::chunk::SLOT_BYTES;
use super::coords::{
    AREA, ChunkPos, ColumnPos, EDGE, MIN_Y, SHIFT, VOXELS_PER_METRE, VoxelPos, column_index, local_index,
};
use super::shape::{PackedShape, SolidShape};
use super::voxel::Voxel;
use crate::actors::arena::{Arena, Full};
use crate::actors::position::MorkPosition;
use crate::content::{MAX_BODY_METRES, MorkHabitus};
use std::ops::{Deref, DerefMut};

/// The brightest a light level gets; a level falls by one for each voxel it travels.
pub const MAX_LIGHT: u8 = 15;

/// Both channels of one voxel: sky light in the high nibble, block light in the low one.
pub type Light = u8;

pub const fn sky(light: Light) -> u8 {
    light >> 4
}

pub const fn block(light: Light) -> u8 {
    light & 0x0f
}

/// The topmost opaque voxel of each voxel column of a chunk column, by `column_index`: sky light
/// is full above it. `NO_TOP` where a column has no opaque voxel in the world.
pub type ColumnTops = [i32; AREA];
pub const NO_TOP: i32 = MIN_Y - 1;

/// The sky as the sim perceives light by at a time of day (`day::Sky::sim_levels`): open sky's
/// `level`, and the `floor` no voxel sky light reaches is perceived below, at most `level`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkyLevels {
    pub level: u8,
    pub floor: u8,
}

/// How lit voxel light `light` is under `sky`: the brighter channel, sky scaled by the sky's own
/// level and rounded down, and no lower than the sky's floor wherever any sky light reaches, so
/// that only a voxel no sky light reaches is unlit by the sky; a picture drawing the same unrounded
/// is never darker than this.
pub fn perceived(light: Light, sky_light: SkyLevels) -> u8 {
    let scaled = u16::from(sky(light)) * u16::from(sky_light.level) / u16::from(MAX_LIGHT);
    let scaled = u8::try_from(scaled).expect("at most MAX_LIGHT");
    let skylit = if sky(light) > 0 { scaled.max(sky_light.floor) } else { 0 };
    skylit.max(block(light))
}

/// How lit a voxel is with the carried lights that reach it, `carried` the brightest of their
/// levels there: the brightest of the sky, the blocks and those, each source at its brightest.
pub fn perceived_with(light: Light, sky_light: SkyLevels, carried: u8) -> u8 {
    perceived(light, sky_light).max(carried)
}

/// The voxels lit around a chunk: the chunk and its 26 neighbours. A voxel's light depends on
/// blocks `MAX_LIGHT` away, and a mesh reads the light one voxel outside its chunk, so a
/// neighbourhood one chunk wide on each side holds all that a chunk's mesh depends on.
pub const SIDE: usize = 3 * EDGE;
/// Where the centre chunk starts inside the volume, on each axis.
pub const CENTRE: usize = EDGE;
const _: () = assert!(CENTRE > MAX_LIGHT as usize, "the shell's light depends on MAX_LIGHT voxels around it");

/// The chunks of a neighbourhood, by their offset from its centre on each axis, x fastest, then z,
/// then y, as voxels are ordered.
pub const NEIGHBOURS: usize = 27;
/// The chunk columns of a neighbourhood, x fastest.
pub const NEIGHBOUR_COLUMNS: usize = 9;

pub const fn neighbour(dx: i32, dy: i32, dz: i32) -> usize {
    ((dx + 1) + 3 * ((dz + 1) + 3 * (dy + 1))) as usize
}

/// The offset from the centre of neighbour `n`.
pub const fn neighbour_offset(n: usize) -> [i32; 3] {
    [(n % 3) as i32 - 1, (n / 9) as i32 - 1, (n / 3 % 3) as i32 - 1]
}

pub const fn neighbour_column(dx: i32, dz: i32) -> usize {
    ((dx + 1) + 3 * (dz + 1)) as usize
}

/// The offset from the centre of neighbour column `c`.
pub const fn neighbour_column_offset(c: usize) -> [i32; 2] {
    [(c % 3) as i32 - 1, (c / 3) as i32 - 1]
}

/// A voxel's index in the volume, from its coordinates in it.
pub const fn volume_index(x: usize, y: usize, z: usize) -> usize {
    Flood::<SIDE>::index(x, y, z)
}

/// Where the buffers of a worker's scratch and of a lit box are made, once, when it is: on the heap
/// (`Heap`), as the server's are, or laid in a block (`Arena`), as a client's workers' and light
/// check's are in the process block (D-PSG42SGCEEZ762OS).
pub trait Store {
    type Buf<T: Copy + 'static>: DerefMut<Target = [T]>;
    /// `count` copies of `value`.
    fn buf<T: Copy + 'static>(&self, count: usize, value: T) -> Result<Self::Buf<T>, Full>;
}

/// Buffers on the heap, each its own allocation.
pub struct Heap;

impl Store for Heap {
    type Buf<T: Copy + 'static> = Box<[T]>;
    fn buf<T: Copy + 'static>(&self, count: usize, value: T) -> Result<Box<[T]>, Full> {
        Ok(vec![value; count].into_boxed_slice())
    }
}

impl<'a> Store for Arena<'a> {
    type Buf<T: Copy + 'static> = &'a mut [T];
    fn buf<T: Copy + 'static>(&self, count: usize, value: T) -> Result<&'a mut [T], Full> {
        self.slice(count, value)
    }
}

/// Items pushed into and popped from a buffer made once, at most as many as it was made for.
pub struct List<T: Copy + 'static, S: Store = Heap> {
    items: S::Buf<T>,
    len: usize,
}

impl<T: Copy + 'static> List<T> {
    pub fn new(capacity: usize, blank: T) -> Self {
        Self::made_in(&Heap, capacity, blank).expect("the heap makes any buffer")
    }
}

impl<T: Copy + 'static, S: Store> List<T, S> {
    /// An empty list with room for `capacity` items, `blank` filling the room until they are pushed.
    pub fn made_in(store: &S, capacity: usize, blank: T) -> Result<Self, Full> {
        Ok(Self { items: store.buf(capacity, blank)?, len: 0 })
    }

    /// Keeps the items that `is_kept` says, in their order.
    pub fn retain(&mut self, mut is_kept: impl FnMut(&T) -> bool) {
        let mut kept = 0;
        for n in 0..self.len {
            if is_kept(&self.items[n]) {
                self.items[kept] = self.items[n];
                kept += 1;
            }
        }
        self.len = kept;
    }

    /// Drops the last item, which there is.
    fn pop(&mut self) {
        self.len -= 1;
    }
}

impl<T: Copy + 'static, S: Store> Deref for List<T, S> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        &self.items[..self.len]
    }
}

impl<T: Copy + 'static, S: Store> DerefMut for List<T, S> {
    fn deref_mut(&mut self) -> &mut [T] {
        &mut self.items[..self.len]
    }
}

/// What gathers a mesh's quads: a `List`, as a worker's scratch holds, or a `Vec`.
pub trait Gather<T> {
    fn clear(&mut self);
    fn push(&mut self, item: T);
}

impl<T: Copy + 'static, S: Store> Gather<T> for List<T, S> {
    fn clear(&mut self) {
        self.len = 0;
    }

    fn push(&mut self, item: T) {
        self.items[self.len] = item;
        self.len += 1;
    }
}

impl<T> Gather<T> for Vec<T> {
    fn clear(&mut self) {
        Vec::clear(self);
    }

    fn push(&mut self, item: T) {
        Vec::push(self, item);
    }
}

/// The voxels of a box that a flood lights: from `low` up to, not including, `high` on each axis.
/// Every voxel outside it is opaque, so that no light spreads past it.
#[derive(Clone, Copy)]
struct Region {
    low: [usize; 3],
    high: [usize; 3],
}

impl Region {
    const fn whole(side: usize) -> Self {
        Self { low: [0; 3], high: [side; 3] }
    }
}

/// A cube of `N` voxels a side, each open or opaque, and the light flooded through it: the one
/// implementation of the rule that light falls by one per open voxel and stops at opaque ones, for
/// every box lit, a chunk's neighbourhood or an actor's box. Its buffers are made once and reused,
/// so a flood allocates nothing.
pub struct Flood<const N: usize, S: Store = Heap> {
    opaque: S::Buf<bool>,
    light: S::Buf<Light>,
    /// The voxels a flood is spreading from, and the ones it reaches next; a voxel is in at most
    /// one wave of a channel, as it is reached at its brightest.
    wave: List<u32, S>,
    next: List<u32, S>,
}

impl<const N: usize> Default for Flood<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> Flood<N> {
    pub fn new() -> Self {
        Self::made_in(&Heap).expect("the heap makes any buffer")
    }

    /// The heap bytes a `Flood<N>` allocates for its buffers.
    pub const fn heap_bytes() -> usize {
        let volume = N * N * N;
        volume * size_of::<bool>() + volume * size_of::<Light>() + 2 * volume * size_of::<u32>()
    }
}

impl<const N: usize, S: Store> Flood<N, S> {
    const AREA: usize = N * N;
    pub const VOLUME: usize = N * N * N;

    pub fn made_in(store: &S) -> Result<Self, Full> {
        const { assert!(N * N * N <= u32::MAX as usize, "a voxel's index is a u32 in a wave") };
        Ok(Self {
            opaque: store.buf(Self::VOLUME, false)?,
            light: store.buf(Self::VOLUME, 0)?,
            wave: List::made_in(store, Self::VOLUME, 0)?,
            next: List::made_in(store, Self::VOLUME, 0)?,
        })
    }

    /// A voxel's index in the box, from its coordinates in it: x fastest, then z, then y, as a
    /// chunk's voxels are ordered.
    pub const fn index(x: usize, y: usize, z: usize) -> usize {
        x + N * (z + N * y)
    }

    pub fn opaque(&self, v: usize) -> bool {
        self.opaque[v]
    }

    pub fn light(&self, v: usize) -> Light {
        self.light[v]
    }

    /// Every open voxel above its column's top is full, `tops` by `x + N * z` and the box's lowest
    /// voxel at height `y0`. Only those that may have a darker voxel beside them spread anything:
    /// the one just above the top, and those no higher than the highest top of the columns beside it.
    fn flood_sky(&mut self, tops: &[i32], y0: i32, region: &Region) {
        self.wave.clear();
        let Region { low, high } = *region;
        for z in low[2]..high[2] {
            for x in low[0]..high[0] {
                let top = tops[x + N * z];
                let side = [
                    x.checked_sub(1).map(|x| (x, z)),
                    (x + 1 < N).then_some((x + 1, z)),
                    z.checked_sub(1).map(|z| (x, z)),
                    (z + 1 < N).then_some((x, z + 1)),
                ]
                .into_iter()
                .flatten()
                .map(|(x, z)| tops[x + N * z])
                .max()
                .unwrap_or(top);
                let first = (top + 1 - y0).clamp(0, N as i32) as usize;
                for y in first.max(low[1])..high[1] {
                    let v = Self::index(x, y, z);
                    if self.opaque[v] {
                        continue;
                    }
                    self.light[v] = MAX_LIGHT << 4;
                    let height = y0 + y as i32;
                    if height == top + 1 || height <= side {
                        self.wave.push(v as u32);
                    }
                }
            }
        }
        for level in (2..=MAX_LIGHT).rev() {
            self.spread::<true>(level);
        }
    }

    /// Floods block light from `sources`, open voxels each at the level `level_of` gives it; sorts
    /// them, brightest last, and empties them.
    fn flood_blocks(&mut self, sources: &mut List<u32, S>, level_of: impl Fn(u32) -> u8) {
        sources.sort_unstable_by_key(|&v| level_of(v));
        self.wave.clear();
        for level in (1..=MAX_LIGHT).rev() {
            while let Some(&v) = sources.last() {
                if level_of(v) != level {
                    break;
                }
                sources.pop();
                if block(self.light[v as usize]) < level {
                    self.light[v as usize] = (self.light[v as usize] & 0xf0) | level;
                    self.wave.push(v);
                }
            }
            if level > 1 {
                self.spread::<false>(level);
            }
        }
        sources.clear();
    }

    /// Spreads the wave at `level` one voxel, and makes what it reached the next wave.
    fn spread<const SKY: bool>(&mut self, level: u8) {
        let get = |light: Light| if SKY { sky(light) } else { block(light) };
        let reached = level - 1;
        self.next.clear();
        for &v in self.wave.iter() {
            let v = v as usize;
            let (x, rest) = (v % N, v / N);
            let (z, y) = (rest % N, rest / N);
            let steps = [
                (x > 0).then(|| v - 1),
                (x + 1 < N).then(|| v + 1),
                (y > 0).then(|| v - Self::AREA),
                (y + 1 < N).then(|| v + Self::AREA),
                (z > 0).then(|| v - N),
                (z + 1 < N).then(|| v + N),
            ];
            for n in steps.into_iter().flatten() {
                if self.opaque[n] || get(self.light[n]) >= reached {
                    continue;
                }
                self.light[n] =
                    if SKY { (self.light[n] & 0x0f) | reached << 4 } else { (self.light[n] & 0xf0) | reached };
                self.next.push(n as u32);
            }
        }
        std::mem::swap(&mut self.wave, &mut self.next);
    }

    /// Lights `region` of the box by the sky above `tops` and by the blocks `ids` emit, the box's
    /// lowest voxel at height `y0`; `sources` is room for the emitting voxels.
    fn flood_all(
        &mut self,
        tops: &[i32],
        y0: i32,
        ids: &[MorkBlockId],
        table: &MorkBlockTable,
        sources: &mut List<u32, S>,
        region: &Region,
    ) {
        self.light.fill(0);
        self.flood_sky(tops, y0, region);
        sources.clear();
        let Region { low, high } = *region;
        for y in low[1]..high[1] {
            for z in low[2]..high[2] {
                let row = Self::index(low[0], y, z)..Self::index(high[0], y, z);
                let voxels = self.opaque[row.clone()].iter().zip(&ids[row.clone()]);
                for (v, (&opaque, &id)) in row.zip(voxels) {
                    if !opaque && table.emission(id) > 0 {
                        sources.push(v as u32);
                    }
                }
            }
        }
        self.flood_blocks(sources, |v| table.emission(ids[v as usize]));
    }
}

/// One chunk's neighbourhood, lit. Its buffers are made once and reused, so lighting a chunk
/// allocates nothing.
pub struct LightVolume<S: Store = Heap> {
    centre: ChunkPos,
    ids: S::Buf<MorkBlockId>,
    /// Each voxel's shape and the way it lies, which the mesh follows (`PackedShape`).
    shapes: S::Buf<PackedShape>,
    /// Column tops by `x + SIDE * z`.
    tops: S::Buf<i32>,
    /// The open emitting voxels, which the block flood starts from.
    emitters: List<u32, S>,
    flood: Flood<SIDE, S>,
}

impl Default for LightVolume {
    fn default() -> Self {
        Self::new()
    }
}

impl LightVolume {
    pub fn new() -> Self {
        Self::made_in(&Heap).expect("the heap makes any buffer")
    }
}

impl<S: Store> LightVolume<S> {
    pub fn made_in(store: &S) -> Result<Self, Full> {
        let volume = Flood::<SIDE, S>::VOLUME;
        Ok(Self {
            centre: ChunkPos::new(0, 0, 0),
            ids: store.buf(volume, AIR)?,
            shapes: store.buf(volume, PackedShape::CUBE)?,
            tops: store.buf(SIDE * SIDE, NO_TOP)?,
            emitters: List::made_in(store, volume, 0)?,
            flood: Flood::made_in(store)?,
        })
    }

    pub fn centre(&self) -> ChunkPos {
        self.centre
    }

    /// Starts the neighbourhood of `centre` from its column tops, by `neighbour_column`. Until a
    /// chunk is laid in, its voxels are what the tops make of them: open air above the top, and
    /// below it an opaque voxel of no block, through which no light passes and no face is seen.
    pub fn begin(&mut self, centre: ChunkPos, tops: [&ColumnTops; NEIGHBOUR_COLUMNS]) {
        self.centre = centre;
        for z in 0..SIDE {
            for x in 0..SIDE {
                let column = neighbour_column((x / EDGE) as i32 - 1, (z / EDGE) as i32 - 1);
                self.tops[x + SIDE * z] = tops[column][column_index(x % EDGE, z % EDGE)];
            }
        }
        let y0 = self.min_y();
        for y in 0..SIDE {
            for z in 0..SIDE {
                let row = volume_index(0, y, z);
                let row = row..row + SIDE;
                self.ids[row.clone()].fill(AIR);
                self.shapes[row.clone()].fill(PackedShape::CUBE);
                for (opaque, &top) in self.flood.opaque[row].iter_mut().zip(&self.tops[SIDE * z..]) {
                    *opaque = y0 + y as i32 <= top;
                }
            }
        }
    }

    /// Lays neighbour `n`'s voxels in, in voxel order, each by its word (`Voxel::bits`). A block's id alone is the word
    /// of that block with no mode. A chunk that is stored is laid quicker by `lay_slot`.
    pub fn lay(&mut self, n: usize, mut words: impl Iterator<Item = u16>, table: &MorkBlockTable) {
        let [dx, dy, dz] = neighbour_offset(n).map(|d| (d + 1) as usize * EDGE);
        for y in 0..EDGE {
            for z in 0..EDGE {
                let row = volume_index(dx, dy + y, dz + z);
                let row = row..row + EDGE;
                let (ids, shapes) = (&mut self.ids[row.clone()], &mut self.shapes[row.clone()]);
                let voxels = ids.iter_mut().zip(shapes).zip(&mut self.flood.opaque[row]);
                for (((own, shape), opaque), word) in voxels.zip(&mut words) {
                    let id = Voxel::block_of(word);
                    *own = id;
                    *shape = PackedShape::new(table.shape(id), word);
                    *opaque = table.opaque(id);
                }
            }
        }
    }

    /// Lays neighbour `n`'s voxels in from its slot, `bytes`, which holds `SLOT_BYTES`: the volume is as `lay` leaves it.
    /// A mesh job does this up to `NEIGHBOURS` times, and over ground without buildings it was most of the job. So a row
    /// of x that is one word throughout, as in air and in the depth, is laid at a stroke, and the rows are arrays, whose
    /// length needs no check at each voxel.
    pub fn lay_slot(&mut self, n: usize, bytes: &[u8], table: &MorkBlockTable) {
        let [dx, dy, dz] = neighbour_offset(n).map(|d| (d + 1) as usize * EDGE);
        let looks = table.blocks.map(|block| (block.shape, block.opaque != 0));
        assert_eq!(bytes.len(), SLOT_BYTES, "a slot holds a chunk");
        let rows = bytes.as_chunks::<2>().0.as_chunks::<EDGE>().0;
        for (at, row) in rows.iter().enumerate() {
            let first = volume_index(dx, dy + at / EDGE, dz + at % EDGE);
            let ids = self.ids[first..].first_chunk_mut::<EDGE>().expect("a row of the volume");
            let shapes = self.shapes[first..].first_chunk_mut::<EDGE>().expect("a row of the volume");
            let opaques = self.flood.opaque[first..].first_chunk_mut::<EDGE>().expect("a row of the volume");
            let words = row.map(u16::from_le_bytes);
            if words == [words[0]; EDGE] {
                let id = Voxel::block_of(words[0]);
                let (shape, opaque) = looks[usize::from(id)];
                *ids = [id; EDGE];
                *shapes = [PackedShape::new(shape, words[0]); EDGE];
                *opaques = [opaque; EDGE];
                continue;
            }
            for x in 0..EDGE {
                let id = Voxel::block_of(words[x]);
                let (shape, opaque) = looks[usize::from(id)];
                ids[x] = id;
                shapes[x] = PackedShape::new(shape, words[x]);
                opaques[x] = opaque;
            }
        }
    }

    /// The lowest voxel y of the volume.
    fn min_y(&self) -> i32 {
        (self.centre.y - 1) << SHIFT
    }

    pub fn id(&self, v: usize) -> MorkBlockId {
        self.ids[v]
    }

    pub fn opaque(&self, v: usize) -> bool {
        self.flood.opaque(v)
    }

    /// The facing of the ladder at `v`, if one is there.
    pub fn ladder(&self, v: usize) -> Option<Facing> {
        self.shapes[v].ladder()
    }

    /// The solid at `v` that fills no cube, if one is there (`world::shape`).
    pub fn shape(&self, v: usize) -> Option<SolidShape> {
        self.shapes[v].solid()
    }

    /// Whether `voxel`, a word of the palette `table`, is the one laid at `v`, mode and all.
    pub fn is_laid(&self, v: usize, voxel: Voxel, table: &MorkBlockTable) -> bool {
        self.ids[v] == voxel.block() && self.shapes[v] == PackedShape::new(table.shape(voxel.block()), voxel.bits())
    }

    pub fn light(&self, v: usize) -> Light {
        self.flood.light(v)
    }

    /// Makes the voxel at `v` one of `shape`, open or shut, in `light`, whatever a flood would give it.
    #[cfg(test)]
    pub(crate) fn set(&mut self, v: usize, shape: PackedShape, opaque: bool, light: Light) {
        self.shapes[v] = shape;
        self.flood.opaque[v] = opaque;
        self.flood.light[v] = light;
    }

    /// The volume index of world voxel `v`, if it lies in the volume.
    pub fn index_of(&self, v: VoxelPos) -> Option<usize> {
        let low = |c: i32| (c - 1) << SHIFT;
        let (x, y, z) = (v.x - low(self.centre.x), v.y - low(self.centre.y), v.z - low(self.centre.z));
        let inside = |c: i32| (0..SIDE as i32).contains(&c);
        (inside(x) && inside(y) && inside(z)).then(|| volume_index(x as usize, y as usize, z as usize))
    }

    /// The highest top of the columns of the centre chunk and of `about` voxels round it, at most a chunk.
    pub fn highest_top_about(&self, about: usize) -> i32 {
        let along = || EDGE - about..2 * EDGE + about;
        along().flat_map(|z| along().map(move |x| self.tops[x + SIDE * z])).max().expect("a chunk has columns")
    }

    /// Whether a voxel of the centre chunk is open.
    pub fn centre_is_open(&self) -> bool {
        let along = || EDGE..2 * EDGE;
        // From the top down, as ground lies under air.
        along().rev().any(|y| along().any(|z| self.flood.opaque[volume_index(EDGE, y, z)..][..EDGE].contains(&false)))
    }

    /// The open voxels of the volume as laid that give light, and the level each gives.
    pub fn emitting<'a>(&'a self, table: &'a MorkBlockTable) -> impl Iterator<Item = (VoxelPos, u8)> + 'a {
        let low = |chunk: i32| (chunk - 1) << SHIFT;
        let voxels = self.flood.opaque.iter().zip(self.ids.iter()).enumerate();
        voxels.filter(|&(_, (&opaque, &id))| !opaque && table.emission(id) > 0).map(move |(i, (_, &id))| {
            let (x, z, y) = (i % SIDE, i / SIDE % SIDE, i / (SIDE * SIDE));
            let centre = self.centre;
            let v = VoxelPos::new(low(centre.x) + x as i32, low(centre.y) + y as i32, low(centre.z) + z as i32);
            debug_assert_eq!(self.index_of(v), Some(i));
            (v, table.emission(id))
        })
    }

    /// Lights the volume as laid. Exact within `MAX_LIGHT` voxels of its faces' insides, which
    /// holds the centre chunk and its shell: a path of light to them never leaves the volume.
    pub fn flood(&mut self, table: &MorkBlockTable) {
        let y0 = self.min_y();
        self.flood.flood_all(&self.tops, y0, &self.ids, table, &mut self.emitters, &Region::whole(SIDE));
    }
}

/// How far a carried light of the brightest level reaches from its source on each axis: it falls
/// one a voxel, and the last voxel it reaches gets 1.
pub const CARRIED_REACH: usize = MAX_LIGHT as usize - 1;
/// The side of a point light's grid, its source at the centre: every voxel a light of any level
/// reaches. A bound of the mechanism.
pub const CARRIED_GRID_SIDE: usize = 2 * CARRIED_REACH + 1;
pub const CARRIED_GRID_VOXELS: usize = CARRIED_GRID_SIDE.pow(3);

/// The edge in voxels of the cells of each coarse step a chunk is meshed at (`mesh::COARSE_LEVELS`):
/// a coarse face is lit from the brightest of a cell, so a grid keeps a copy pooled at each.
pub const POOLED_EDGES: [usize; 2] = [2, 4];
const _: () = assert!(POOLED_EDGES.len() == super::mesh::COARSE_LEVELS, "a pooled copy for each coarse step");

/// How many cells a side a grid's copy pooled at cells of `edge` voxels has: the most cells, which
/// start where the world's voxels do, a grid's side meets wherever it starts.
pub const fn pooled_side(edge: usize) -> usize {
    (CARRIED_GRID_SIDE + edge - 2) / edge + 1
}

/// How many blocks a side a packed grid is of. A block holds the levels of 2x2x2 voxels in one
/// little-endian word, 4 bits each, x fastest, then z, then y, so that the shader finds three
/// consecutive voxels of an axis in two blocks. Blocks start at the world's even voxels and not at the
/// grid's corner: they are the cells of the first pooled copy, whose level each is the brightest of.
pub const CARRIED_BLOCKS_SIDE: usize = pooled_side(POOLED_EDGES[0]);
const _: () = assert!(POOLED_EDGES[0] == 2, "a block is a cell of the first pooled copy");
const _: () = assert!(MAX_LIGHT < 16, "a level is 4 bits of a block");
/// A block's bytes.
pub const CARRIED_BLOCK_BYTES: usize = 4;
/// The bytes of a packed grid: its blocks, x fastest, then z, then y. The blocks meet one voxel more
/// than a grid's side on each axis, which reads 0 as everything outside the grid does.
pub const CARRIED_PACKED_BYTES: usize = CARRIED_BLOCK_BYTES * CARRIED_BLOCKS_SIDE.pow(3);
/// Where each pooled copy starts in a carried light's bytes, after the packed grid.
pub const POOLED_OFFSETS: [usize; 2] =
    [CARRIED_PACKED_BYTES, CARRIED_PACKED_BYTES + pooled_side(POOLED_EDGES[0]).pow(3)];
/// A carried light's bytes: its packed grid, then each pooled copy, a level a byte, x fastest, then z,
/// then y, then zeros to a whole word, as the shaders read words.
pub const CARRIED_LIGHT_BYTES: usize =
    (POOLED_OFFSETS[1] + pooled_side(POOLED_EDGES[1]).pow(3)).next_multiple_of(CARRIED_BLOCK_BYTES);

/// The index of the voxel `x`, `y`, `z` of a grid in its levels held a byte each
/// (`ActorBox::carried_voxels`).
pub const fn grid_index(x: usize, y: usize, z: usize) -> usize {
    x + CARRIED_GRID_SIDE * (z + CARRIED_GRID_SIDE * y)
}

/// The lowest corner of the grid of a point light whose source is at `eye`.
pub const fn carried_corner(eye: VoxelPos) -> VoxelPos {
    let reach = CARRIED_REACH as i32;
    VoxelPos::new(eye.x - reach, eye.y - reach, eye.z - reach)
}

/// The first cell on each axis of the copy pooled at cells of `edge` voxels of a grid whose lowest
/// corner is `corner`.
pub const fn pooled_corner(corner: VoxelPos, edge: usize) -> [i32; 3] {
    let edge = edge as i32;
    [corner.x.div_euclid(edge), corner.y.div_euclid(edge), corner.z.div_euclid(edge)]
}

/// The most voxels an actor's body spans on an axis: the largest body content may give
/// (`content::MAX_BODY_METRES`), a whole number of voxels long, meets one voxel more wherever it
/// starts.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)] // a few voxels, whole
pub const MAX_BODY_VOXELS: usize = (MAX_BODY_METRES * VOXELS_PER_METRE as f32) as usize + 1;
#[allow(clippy::cast_precision_loss, clippy::float_cmp)] // small whole numbers, exact in an f32
const _: () = assert!(
    (MAX_BODY_VOXELS - 1) as f32 == MAX_BODY_METRES * VOXELS_PER_METRE as f32,
    "the largest body is a whole number of voxels long"
);
/// The side of the box an actor is lit in: its body and every voxel within `CARRIED_REACH` of it,
/// which holds every source a voxel of the body is lit from, and the grid around its eye, as the
/// eye is in the body.
pub const ACTOR_BOX_SIDE: usize = MAX_BODY_VOXELS + 2 * CARRIED_REACH;
/// The chunks an actor's box meets on each axis, wherever it starts. Its chunks and columns are
/// numbered from the chunk of its lowest corner, x fastest, then z, then y.
pub const ACTOR_BOX_CHUNKS_A_SIDE: usize = (ACTOR_BOX_SIDE - 1).div_ceil(EDGE) + 1;
pub const ACTOR_BOX_CHUNKS: usize = ACTOR_BOX_CHUNKS_A_SIDE.pow(3);
pub const ACTOR_BOX_COLUMNS: usize = ACTOR_BOX_CHUNKS_A_SIDE.pow(2);

/// The number among an actor box's chunks of the one `dx`, `dy`, `dz` chunks from its first.
pub const fn box_chunk(dx: usize, dy: usize, dz: usize) -> usize {
    dx + ACTOR_BOX_CHUNKS_A_SIDE * (dz + ACTOR_BOX_CHUNKS_A_SIDE * dy)
}

/// How many chunks from the box's first its chunk `n` is on each axis.
pub const fn box_chunk_offset(n: usize) -> [usize; 3] {
    let side = ACTOR_BOX_CHUNKS_A_SIDE;
    [n % side, n / (side * side), n / side % side]
}

/// The number among an actor box's columns of the one `dx`, `dz` chunks from its first.
pub const fn box_column(dx: usize, dz: usize) -> usize {
    dx + ACTOR_BOX_CHUNKS_A_SIDE * dz
}

/// The voxels an actor's body spans: its lowest and its highest on each axis, both included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Body {
    pub low: VoxelPos,
    pub high: VoxelPos,
}

impl Body {
    /// The voxels an actor of `habitus` standing at `feet` spans; `None` if its box does not fit
    /// in the world.
    #[allow(clippy::float_arithmetic)] // negating habitus radius to form the body's lower corner
    pub fn of_actor(habitus: &MorkHabitus, feet: &MorkPosition) -> Option<Self> {
        let voxel = |delta: [f32; 3]| {
            let [x, y, z] = feet.moved(delta)?.voxel();
            Some(VoxelPos::new(x, y, z))
        };
        let (radius, height) = (habitus.radius, habitus.height);
        Some(Self { low: voxel([-radius, 0.0, -radius])?, high: voxel([radius, height, radius])? })
    }

    /// The lowest corner of the box the body is lit in.
    pub const fn box_origin(self) -> VoxelPos {
        let reach = CARRIED_REACH as i32;
        VoxelPos::new(self.low.x - reach, self.low.y - reach, self.low.z - reach)
    }

    /// The inclusive chunk range `(first, last)` that this body's light box intersects.
    pub fn box_chunks(self) -> (ChunkPos, ChunkPos) {
        let origin = self.box_origin();
        let high = ACTOR_BOX_SIDE as i32 - 1;
        let last = VoxelPos::new(origin.x + high, origin.y + high, origin.z + high);
        (origin.chunk(), last.chunk())
    }

    /// Whether the body fits its box: at most `MAX_BODY_VOXELS` on each axis.
    pub fn fits(self) -> bool {
        let fits = |low: i32, high: i32| low <= high && high - low < MAX_BODY_VOXELS as i32;
        fits(self.low.x, self.high.x) && fits(self.low.y, self.high.y) && fits(self.low.z, self.high.z)
    }

    /// Whether `v` is one of the body's voxels.
    pub fn holds(self, v: VoxelPos) -> bool {
        let within = |at: i32, low: i32, high: i32| low <= at && at <= high;
        within(v.x, self.low.x, self.high.x)
            && within(v.y, self.low.y, self.high.y)
            && within(v.z, self.low.z, self.high.z)
    }
}

/// The light an actor is drawn by: the brightest sky light and the brightest block light over the
/// voxels its body spans, each on its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActorLight {
    pub sky: u8,
    pub block: u8,
}

/// The box around one actor's body, laid from the chunks and column tops it meets as a chunk's
/// neighbourhood is, and lit twice: by the sky and the blocks for the light its body stands in, and
/// by its carried point light alone for the grid around its eye. Made once a worker, and reused.
pub struct ActorBox<S: Store = Heap> {
    origin: VoxelPos,
    /// The voxels about a body that a box begun by `begin_from` lights.
    reach_voxels: usize,
    /// What the box as last begun lays and lights.
    region: Region,
    ids: S::Buf<MorkBlockId>,
    /// Column tops by `x + ACTOR_BOX_SIDE * z`.
    tops: S::Buf<i32>,
    sources: List<u32, S>,
    flood: Flood<ACTOR_BOX_SIDE, S>,
}

impl Default for ActorBox {
    fn default() -> Self {
        Self::new()
    }
}

impl ActorBox {
    pub fn new() -> Self {
        Self::made_in(&Heap).expect("the heap makes any buffer")
    }

    /// The heap bytes an `ActorBox` allocates for its buffers.
    pub const fn heap_bytes() -> usize {
        let volume = Flood::<ACTOR_BOX_SIDE>::VOLUME;
        volume * size_of::<MorkBlockId>()
            + ACTOR_BOX_SIDE * ACTOR_BOX_SIDE * size_of::<i32>()
            + volume * size_of::<u32>()
            + Flood::<ACTOR_BOX_SIDE>::heap_bytes()
    }
}

impl<S: Store> ActorBox<S> {
    pub fn made_in(store: &S) -> Result<Self, Full> {
        let volume = Flood::<ACTOR_BOX_SIDE, S>::VOLUME;
        Ok(Self {
            origin: VoxelPos::new(0, 0, 0),
            reach_voxels: CARRIED_REACH,
            region: Region::whole(ACTOR_BOX_SIDE),
            ids: store.buf(volume, AIR)?,
            tops: store.buf(ACTOR_BOX_SIDE * ACTOR_BOX_SIDE, NO_TOP)?,
            sources: List::made_in(store, volume, 0)?,
            flood: Flood::made_in(store)?,
        })
    }

    /// Starts the box of `body` from the tops of the columns it meets, by `box_column` from the
    /// column of `body.box_origin()`. Until a chunk is laid in, its voxels are what the tops make of
    /// them, as in a chunk's neighbourhood.
    pub fn begin(&mut self, body: Body, tops: [&ColumnTops; ACTOR_BOX_COLUMNS]) {
        assert!(body.fits(), "a body fits its box");
        let origin = body.box_origin();
        self.origin = origin;
        self.region = Region::whole(ACTOR_BOX_SIDE);
        let first = origin.chunk();
        let n = ACTOR_BOX_SIDE;
        for z in 0..n {
            for x in 0..n {
                let at = VoxelPos::new(origin.x + x as i32, 0, origin.z + z as i32);
                let column = box_column((at.chunk().x - first.x) as usize, (at.chunk().z - first.z) as usize);
                self.tops[x + n * z] = tops[column][at.column_index()];
            }
        }
        for y in 0..n {
            for z in 0..n {
                let row = Flood::<ACTOR_BOX_SIDE>::index(0, y, z);
                for x in 0..n {
                    self.ids[row + x] = AIR;
                    self.flood.opaque[row + x] = origin.y + y as i32 <= self.tops[x + n * z];
                }
            }
        }
    }

    /// Has boxes begun by `begin_from` light only what lies within `reach_voxels` of the body on
    /// each axis, at most `CARRIED_REACH`, which is as far as any light comes from. A body voxel
    /// then reads as in the whole box wherever its light is at least `MAX_LIGHT - reach_voxels`
    /// there, as every path of such light is that short, and may read lower elsewhere.
    pub fn set_reach(&mut self, reach_voxels: usize) {
        assert!(reach_voxels <= CARRIED_REACH, "no light comes from farther than {CARRIED_REACH} voxels");
        self.reach_voxels = reach_voxels;
    }

    /// Starts the box of `body` from the tops `column_tops` writes for each chunk column the box
    /// intersects, returning `false` if any intersecting column's tops are unavailable. It lays
    /// and lights only the box's reach (`set_reach`), but needs the tops of the whole box.
    pub fn begin_from(&mut self, body: Body, mut column_tops: impl FnMut(ColumnPos, &mut ColumnTops) -> bool) -> bool {
        assert!(body.fits(), "a body fits its box");
        let origin = body.box_origin();
        self.origin = origin;
        let (first, last) = body.box_chunks();
        let n = ACTOR_BOX_SIDE;
        let mut col_tops = [NO_TOP; AREA];
        for cz in first.z..=last.z {
            for cx in first.x..=last.x {
                let col = ColumnPos::new(cx, cz);
                if !column_tops(col, &mut col_tops) {
                    return false;
                }
                let x_low = ((col.x << SHIFT) - origin.x).max(0);
                let x_high = ((col.x << SHIFT) + EDGE as i32 - origin.x).min(n as i32);
                let z_low = ((col.z << SHIFT) - origin.z).max(0);
                let z_high = ((col.z << SHIFT) + EDGE as i32 - origin.z).min(n as i32);
                for z in z_low..z_high {
                    let lz = (origin.z + z).rem_euclid(EDGE as i32) as usize;
                    for x in x_low..x_high {
                        let lx = (origin.x + x).rem_euclid(EDGE as i32) as usize;
                        self.tops[x as usize + n * z as usize] = col_tops[column_index(lx, lz)];
                    }
                }
            }
        }
        // The body's lowest voxel is `CARRIED_REACH` into the box on each axis.
        let low = CARRIED_REACH - self.reach_voxels;
        let span = [body.high.x - body.low.x, body.high.y - body.low.y, body.high.z - body.low.z];
        let high = span.map(|span| CARRIED_REACH + span as usize + self.reach_voxels + 1);
        self.region = Region { low: [low; 3], high };
        self.flood.opaque.fill(true);
        for y in low..high[1] {
            for z in low..high[2] {
                let row = Flood::<ACTOR_BOX_SIDE>::index(0, y, z);
                for x in low..high[0] {
                    self.ids[row + x] = AIR;
                    self.flood.opaque[row + x] = origin.y + y as i32 <= self.tops[x + n * z];
                }
            }
        }
        true
    }

    /// Lays in the box's voxels of its chunk `n` (`box_chunk`), `block` giving the chunk's block at
    /// each voxel index.
    pub fn lay(&mut self, n: usize, block: impl Fn(usize) -> MorkBlockId, table: &MorkBlockTable) {
        let first = self.origin.chunk();
        let [dx, dy, dz] = box_chunk_offset(n);
        let chunk = [first.x + dx as i32, first.y + dy as i32, first.z + dz as i32];
        let origin = [self.origin.x, self.origin.y, self.origin.z];
        // The voxels of the box's region inside the chunk on `axis`, in the box's coordinates.
        let region = self.region;
        let span = |axis: usize| {
            let low = (chunk[axis] << SHIFT) - origin[axis];
            low.max(region.low[axis] as i32)..(low + EDGE as i32).min(region.high[axis] as i32)
        };
        let local = |at: i32, axis: usize| (at + origin[axis]).rem_euclid(EDGE as i32) as usize;
        for y in span(1) {
            for z in span(2) {
                for x in span(0) {
                    let id = block(local_index(local(x, 0), local(y, 1), local(z, 2)));
                    let v = Flood::<ACTOR_BOX_SIDE>::index(x as usize, y as usize, z as usize);
                    self.ids[v] = id;
                    self.flood.opaque[v] = table.opaque(id);
                }
            }
        }
    }

    /// The box's index of world voxel `v`, if it lies in the box.
    fn index_of(&self, v: VoxelPos) -> Option<usize> {
        let (x, y, z) = (v.x - self.origin.x, v.y - self.origin.y, v.z - self.origin.z);
        let inside = |c: i32| (0..ACTOR_BOX_SIDE as i32).contains(&c);
        (inside(x) && inside(y) && inside(z))
            .then(|| Flood::<ACTOR_BOX_SIDE>::index(x as usize, y as usize, z as usize))
    }

    /// Lights the box by the sky and the blocks for `body` without reading out the body's voxels;
    /// callers then read individual voxels with `voxel_light`.
    pub fn flood_world(&mut self, table: &MorkBlockTable, body: Body) {
        assert_eq!(body.box_origin(), self.origin, "the box is the body's");
        self.flood.flood_all(&self.tops, self.origin.y, &self.ids, table, &mut self.sources, &self.region);
    }

    /// The light at world voxel `v` from the box's last flood; `v` must lie inside the box.
    pub fn voxel_light(&self, v: VoxelPos) -> Light {
        let at = self.index_of(v).expect("voxel is in the box");
        self.flood.light(at)
    }

    /// Lights the box by the sky and the blocks and gives the light over the voxels of `body`, the
    /// box was begun for: exact in a box begun whole (`begin`), as every path of light to them lies
    /// in it.
    pub fn actor_light(&mut self, table: &MorkBlockTable, body: Body) -> ActorLight {
        self.flood_world(table, body);
        let mut lit = ActorLight::default();
        for y in body.low.y..=body.high.y {
            for z in body.low.z..=body.high.z {
                for x in body.low.x..=body.high.x {
                    let light = self.voxel_light(VoxelPos::new(x, y, z));
                    lit = ActorLight { sky: lit.sky.max(sky(light)), block: lit.block.max(block(light)) };
                }
            }
        }
        lit
    }

    /// Lights the box's block channel by every carried point light `(eye, level)` in `point_lights`
    /// that falls in an open voxel of the box, in one multi-source flood; callers read the carried
    /// level of each voxel with `block(self.voxel_light(v))`.
    pub fn flood_carried(&mut self, point_lights: &[(VoxelPos, u8)]) {
        let origin = self.origin;
        self.flood.light.fill(0);
        self.sources.clear();
        for &(eye, level) in point_lights {
            if level == 0 {
                continue;
            }
            let Some(v) = self.index_of(eye) else { continue };
            if !self.flood.opaque(v) {
                self.sources.push(v as u32);
            }
        }
        self.flood.flood_blocks(&mut self.sources, |v| {
            let v = v as usize;
            let (x, rest) = (v % ACTOR_BOX_SIDE, v / ACTOR_BOX_SIDE);
            let (z, y) = (rest % ACTOR_BOX_SIDE, rest / ACTOR_BOX_SIDE);
            let world = VoxelPos::new(origin.x + x as i32, origin.y + y as i32, origin.z + z as i32);
            point_lights
                .iter()
                .filter(|&&(eye, _)| eye == world)
                .map(|&(_, level)| level.min(MAX_LIGHT))
                .max()
                .unwrap_or(0)
        });
    }

    /// Lights the box by a point light of `level` at `eye` alone. An eye in an opaque voxel lights
    /// nothing, as a lamp there would not.
    fn flood_point(&mut self, eye: VoxelPos, level: u8) {
        assert!((1..=MAX_LIGHT).contains(&level), "a carried light's level is a light level");
        self.flood.light.fill(0);
        let source = self.index_of(eye).expect("the eye is in its body's box");
        self.sources.clear();
        if !self.flood.opaque(source) {
            self.sources.push(source as u32);
        }
        self.flood.flood_blocks(&mut self.sources, |_| level);
    }

    /// Lights the box by a point light of `level` at `eye` alone (`flood_point`), and writes the level
    /// of every voxel of the grid centred on `eye` into `out`, `CARRIED_GRID_VOXELS` long, by
    /// `grid_index`: what `carried` packs for the client, as the flood gives it.
    pub fn carried_voxels(&mut self, eye: VoxelPos, level: u8, out: &mut [u8]) {
        assert_eq!(out.len(), CARRIED_GRID_VOXELS, "a level for every voxel of a grid");
        self.flood_point(eye, level);
        let first = self.index_of(carried_corner(eye)).expect("the grid is in its body's box");
        for y in 0..CARRIED_GRID_SIDE {
            for z in 0..CARRIED_GRID_SIDE {
                let row = first + Flood::<ACTOR_BOX_SIDE>::index(0, y, z);
                for x in 0..CARRIED_GRID_SIDE {
                    out[grid_index(x, y, z)] = block(self.flood.light(row + x));
                }
            }
        }
    }

    /// Lights the box by a point light of `level` at `eye` alone (`flood_point`), and writes its grid,
    /// centred on `eye`, packed, and the grid's pooled copies into `out`, `CARRIED_LIGHT_BYTES` long.
    pub fn carried(&mut self, eye: VoxelPos, level: u8, out: &mut [u8]) {
        self.flood_point(eye, level);
        let corner = carried_corner(eye);
        let first = self.index_of(corner).expect("the grid is in its body's box");
        pack(corner, |x, y, z| block(self.flood.light(first + Flood::<ACTOR_BOX_SIDE>::index(x, y, z))), out);
    }
}

/// Writes a carried light's bytes into `out`, `CARRIED_LIGHT_BYTES` long: the grid whose lowest corner
/// is `corner` and whose voxel `x`, `y`, `z` is lit at `level`, packed, and its pooled copies.
pub(crate) fn pack(corner: VoxelPos, level: impl Fn(usize, usize, usize) -> u8, out: &mut [u8]) {
    assert_eq!(out.len(), CARRIED_LIGHT_BYTES, "a carried light's bytes");
    out.fill(0);
    // How far into its first block the grid starts on each axis.
    let [odd_x, odd_y, odd_z] = [corner.x, corner.y, corner.z].map(|c| c.rem_euclid(2) as usize);
    for y in 0..CARRIED_GRID_SIDE {
        for z in 0..CARRIED_GRID_SIDE {
            let (in_y, in_z) = (y + odd_y, z + odd_z);
            let row = CARRIED_BLOCKS_SIDE * (in_z / 2 + CARRIED_BLOCKS_SIDE * (in_y / 2));
            let row = CARRIED_BLOCK_BYTES * row + in_z % 2 + 2 * (in_y % 2);
            for x in 0..CARRIED_GRID_SIDE {
                let in_x = x + odd_x;
                out[row + CARRIED_BLOCK_BYTES * (in_x / 2)] |= level(x, y, z) << (4 * (in_x % 2));
            }
        }
    }
    pool(corner, out);
}

/// The level at world voxel `voxel` of the carried light of `bytes` whose grid's lowest corner is
/// `corner`; 0 outside the grid.
pub fn carried_level(bytes: &[u8], corner: VoxelPos, voxel: VoxelPos) -> u8 {
    let first = pooled_corner(corner, 2);
    let at = [voxel.x, voxel.y, voxel.z];
    let block: [i32; 3] = std::array::from_fn(|axis| at[axis].div_euclid(2) - first[axis]);
    if block.iter().any(|c| !(0..CARRIED_BLOCKS_SIDE as i32).contains(c)) {
        return 0;
    }
    let [bx, by, bz] = block.map(|c| c as usize);
    let word = CARRIED_BLOCK_BYTES * (bx + CARRIED_BLOCKS_SIDE * (bz + CARRIED_BLOCKS_SIDE * by));
    let [x, y, z] = at.map(|c| c.rem_euclid(2) as usize);
    bytes[word + z + 2 * y] >> (4 * x) & 15
}

/// Fills a carried light's pooled copies from its packed grid, whose lowest corner is `corner`: each
/// cell the brightest of the grid's voxels in it, a block's of its word, a coarser one's of the cells
/// of the first copy it holds.
pub(crate) fn pool(corner: VoxelPos, bytes: &mut [u8]) {
    let (grid, pooled) = bytes.split_at_mut(POOLED_OFFSETS[0]);
    let (first, second) = pooled.split_at_mut(POOLED_OFFSETS[1] - POOLED_OFFSETS[0]);
    for (cell, word) in first.iter_mut().zip(grid.as_chunks::<CARRIED_BLOCK_BYTES>().0) {
        *cell = word.iter().fold(0, |most, pair| most.max(pair & 15).max(pair >> 4));
    }
    second.fill(0);
    let (side, coarse_side) = (CARRIED_BLOCKS_SIDE, pooled_side(POOLED_EDGES[1]));
    let (from, to) = (pooled_corner(corner, POOLED_EDGES[0]), pooled_corner(corner, POOLED_EDGES[1]));
    let step = (POOLED_EDGES[1] / POOLED_EDGES[0]) as i32;
    // The coarser cell on `axis` of the first copy's cell `at` along it.
    let cell = |at: usize, axis: usize| ((from[axis] + at as i32).div_euclid(step) - to[axis]) as usize;
    for y in 0..side {
        for z in 0..side {
            let into = coarse_side * (cell(z, 2) + coarse_side * cell(y, 1));
            for (x, &level) in first[side * (z + side * y)..][..side].iter().enumerate() {
                let at = into + cell(x, 0);
                second[at] = second[at].max(level);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::coords::{VOLUME, local_xyz};
    use super::super::voxel::RampMode;
    use super::*;
    use crate::content::tests_support::{shaped_blocks, test_block, test_shared};

    const VOLUME_VOXELS: usize = Flood::<SIDE>::VOLUME;

    fn table() -> MorkBlockTable {
        test_shared().table()
    }

    /// The light at `v` by its definition: the brightest of every source less the shortest open
    /// path from it, found by a search that knows nothing of waves or seeding shortcuts.
    fn reference(volume: &LightVolume, table: &MorkBlockTable, v: usize) -> Light {
        if volume.opaque(v) {
            return 0;
        }
        let mut distance = vec![u32::MAX; VOLUME_VOXELS];
        let mut queue = std::collections::VecDeque::from([v]);
        distance[v] = 0;
        let (mut sky_level, mut block_level) = (0u8, 0u8);
        let y0 = volume.min_y();
        while let Some(at) = queue.pop_front() {
            let d = distance[at];
            if d >= u32::from(MAX_LIGHT) {
                continue;
            }
            let (x, y, z) = (at % SIDE, at / (SIDE * SIDE), at / SIDE % SIDE);
            if y0 + y as i32 > volume.tops[x + SIDE * z] {
                sky_level = sky_level.max(MAX_LIGHT - d as u8);
            }
            block_level = block_level.max(table.emission(volume.id(at)).saturating_sub(d as u8));
            for (axis, size) in [(x, 1), (y, SIDE * SIDE), (z, SIDE)] {
                for n in [(axis > 0).then(|| at - size), (axis + 1 < SIDE).then(|| at + size)].into_iter().flatten() {
                    if !volume.opaque(n) && distance[n] == u32::MAX {
                        distance[n] = d + 1;
                        queue.push_back(n);
                    }
                }
            }
        }
        sky_level << 4 | block_level
    }

    /// Whatever words a chunk is of, and wherever it lies in the volume, each lands on its own voxel and on no other.
    #[test]
    fn chunks_laid_by_rows_lie_as_if_laid_voxel_by_voxel() {
        let (table, _) = shaped_blocks();
        let modes = [RampMode::Default, RampMode::Off, RampMode::On(1), RampMode::On(15)]
            .into_iter()
            .chain(Facing::all().map(RampMode::Faced))
            .collect::<Vec<_>>();
        let legal: Vec<Voxel> = (0..table.kinds as MorkBlockId)
            .flat_map(|id| modes.iter().filter_map(move |&mode| Voxel::new(id, mode)))
            .filter(|voxel| voxel.legal(&table, true))
            .collect();
        let mut state = 0x5eed_u64;
        let mut words = || {
            // An xorshift, so that a failure is run again as it was.
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            legal[(state >> 32) as usize % legal.len()].bits()
        };
        // Rows of words of their own, of one word, and of one word but at either end.
        let mut row = |at: usize| {
            let mut row = [words(); EDGE];
            match at % 4 {
                0 => row = std::array::from_fn(|_| words()),
                1 => row[0] = words(),
                2 => row[EDGE - 1] = words(),
                _ => {}
            }
            row
        };
        let chunks: [Vec<u16>; NEIGHBOURS] = std::array::from_fn(|_| (0..AREA).flat_map(&mut row).collect());
        let slots =
            chunks.each_ref().map(|chunk| chunk.iter().flat_map(|word| word.to_le_bytes()).collect::<Vec<u8>>());
        // A column's top in each chunk's midst, so that what is not laid is part open and part shut.
        let tops = [8; AREA];
        // Alone, so that a word laid past a chunk's own voxels is seen in the border left as it was, and all together.
        let sets = (0..NEIGHBOURS).map(|n| n..n + 1).chain(std::iter::once(0..NEIGHBOURS));
        for (laid, stored) in sets.flat_map(|laid| [(laid.clone(), false), (laid, true)]) {
            let mut volume = LightVolume::new();
            volume.begin(ChunkPos::new(0, 0, 0), [&tops; NEIGHBOUR_COLUMNS]);
            for n in laid.clone() {
                if stored {
                    volume.lay_slot(n, &slots[n], &table);
                } else {
                    volume.lay(n, chunks[n].iter().copied(), &table);
                }
            }
            for v in 0..VOLUME_VOXELS {
                let at = [v % SIDE, v / (SIDE * SIDE), v / SIDE % SIDE];
                let chunk = at.map(|c| (c / EDGE) as i32 - 1);
                let n = (0..NEIGHBOURS).find(|&n| neighbour_offset(n) == chunk).expect("one of them");
                let own = laid.contains(&n).then(|| {
                    let [x, y, z] = at.map(|c| c % EDGE);
                    Voxel::from_bits(chunks[n][x + EDGE * (z + EDGE * y)]).expect("a word")
                });
                let wanted = own.map_or((AIR, at[1] as i32 - EDGE as i32 <= 8, PackedShape::CUBE, None, None), |own| {
                    let (id, shape) = (own.block(), table.shape(own.block()));
                    let (ladder, solid) = (Facing::of_shape(shape), SolidShape::of(own, &table));
                    (id, table.opaque(id), PackedShape::new(shape, own.bits()), ladder, solid)
                });
                let found = (volume.id(v), volume.opaque(v), volume.shapes[v], volume.ladder(v), volume.shape(v));
                assert_eq!(found, wanted, "{at:?} of chunks {laid:?}, stored {stored}");
            }
        }
    }

    #[test]
    fn the_flood_is_the_light_of_the_nearest_sources() {
        let table = table();
        let mut tops = [0; AREA];
        for (c, top) in tops.iter_mut().enumerate() {
            *top = 8 + (c % 5) as i32;
        }
        // Over the centre a roof inside the volume, above the centre chunk, but for one open shaft.
        let mut cave = [40; AREA];
        cave[3] = NO_TOP;
        let mut volume = LightVolume::new();
        let columns = std::array::from_fn(|c| if c == 4 { &cave } else { &tops });
        volume.begin(ChunkPos::new(0, 1, 0), columns);
        // The centre chunk: stone with a pocket of air holding a lamp, and a glass pane.
        let (lamp, glass, stone) = (test_block("lamp"), test_block("glass"), test_block("stone"));
        let blocks = (0..VOLUME).map(|i| {
            let (x, y, z) = local_xyz(i);
            match (x, y, z) {
                (4..=9, 2..=7, 4..=9) if (x, y, z) == (6, 3, 6) => lamp,
                (4..=9, 2..=7, 4..=9) => AIR,
                (_, 12.., _) => glass,
                _ => stone,
            }
        });
        volume.lay(neighbour(0, 0, 0), blocks, &table);
        volume.flood(&table);
        // The centre and its shell, sampled: the reference search is slow.
        let inner = (EDGE - 1..=2 * EDGE).step_by(2);
        for y in inner.clone() {
            for z in inner.clone() {
                for x in inner.clone() {
                    let v = volume_index(x, y, z);
                    assert_eq!(volume.light(v), reference(&volume, &table, v), "at {x} {y} {z}");
                }
            }
        }
        assert_eq!(block(volume.light(volume_index(EDGE + 6, EDGE + 3, EDGE + 6))), 14);
    }

    #[test]
    fn perception_rounds_the_sky_down_and_takes_the_brighter_channel() {
        let (day, moon) = (SkyLevels { level: 15, floor: 0 }, SkyLevels { level: 4, floor: 0 });
        assert_eq!(perceived(15 << 4, day), 15);
        assert_eq!(perceived(15 << 4 | 3, moon), 4);
        assert_eq!(perceived(7 << 4 | 3, moon), 3, "7 * 4 / 15 rounds down to 1");
        assert_eq!(perceived(0, day), 0);
        assert_eq!(perceived_with(7 << 4 | 3, moon, 6), 6, "a carried light brighter than both");
        assert_eq!(perceived_with(15 << 4, day, 6), 15, "and one darker than the sky adds nothing");
    }

    /// The owner's night-tune answer: moonlight is not unlit, so a place the sky's light reaches by
    /// any path is lit at the sky's floor at least; only one no sky light reaches is black.
    #[test]
    fn sky_light_that_reaches_a_voxel_at_all_lights_it_at_the_sky_s_floor() {
        let moonlit = SkyLevels { level: 4, floor: 1 };
        assert_eq!(perceived(15 << 4, moonlit), 4, "open sky, above the floor");
        assert_eq!(perceived(3 << 4, moonlit), 1, "3 * 4 / 15 rounds down to 0, lifted to the floor");
        assert_eq!(perceived(1 << 4, moonlit), 1, "the last voxel sky light reaches");
        assert_eq!(perceived(0, moonlit), 0, "a sealed cave stays black");
        assert_eq!(perceived(2, moonlit), 2, "block light brighter than the floor");
    }

    #[test]
    fn neighbours_are_numbered_as_voxels_are() {
        for n in 0..NEIGHBOURS {
            let [dx, dy, dz] = neighbour_offset(n);
            assert_eq!(neighbour(dx, dy, dz), n);
        }
        assert_eq!(neighbour(0, 0, 0), 13);
        for c in 0..NEIGHBOUR_COLUMNS {
            let [dx, dz] = neighbour_column_offset(c);
            assert_eq!(neighbour_column(dx, dz), c);
        }
        assert_eq!(neighbour_column(0, 0), 4);
        for n in 0..ACTOR_BOX_CHUNKS {
            let [dx, dy, dz] = box_chunk_offset(n);
            assert_eq!(box_chunk(dx, dy, dz), n);
        }
    }

    /// A world for comparing boxes with chunk neighbourhoods: rough rock, some glass, under column
    /// tops that vary, with lamps where `lamps` says.
    struct World {
        stone: MorkBlockId,
        glass: MorkBlockId,
        lamp: MorkBlockId,
        lamps: fn(VoxelPos) -> bool,
        /// Voxels kept open, whatever the rock does there.
        open: Body,
    }

    fn mix(x: i32, y: i32, z: i32) -> u32 {
        let h = (x as u32).wrapping_mul(0x9e37_79b1)
            ^ (y as u32).wrapping_mul(0x85eb_ca77)
            ^ (z as u32).wrapping_mul(0xc2b2_ae3d);
        let h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
        h ^ h >> 12
    }

    impl World {
        fn new(lamps: fn(VoxelPos) -> bool, open: Body) -> Self {
            Self { stone: test_block("stone"), glass: test_block("glass"), lamp: test_block("lamp"), lamps, open }
        }

        fn at(&self, v: VoxelPos) -> MorkBlockId {
            if (self.lamps)(v) {
                return self.lamp;
            }
            if self.open.holds(v) {
                return AIR;
            }
            match mix(v.x, v.y, v.z) % 100 {
                0..30 => self.stone,
                30..35 => self.glass,
                _ => AIR,
            }
        }

        fn tops(column: ColumnPos) -> ColumnTops {
            std::array::from_fn(|c| {
                let (x, z) = column.voxel_column(c);
                30 + (mix(x, 0, z) % 7) as i32
            })
        }

        fn chunk(&self, chunk: ChunkPos) -> impl Fn(usize) -> MorkBlockId + '_ {
            move |i| self.at(chunk.voxel(i))
        }

        /// The neighbourhood of `centre`, every chunk laid, lit.
        fn volume(&self, table: &MorkBlockTable, centre: ChunkPos) -> LightVolume {
            let tops: Vec<ColumnTops> = (0..NEIGHBOUR_COLUMNS)
                .map(|c| {
                    let [dx, dz] = neighbour_column_offset(c);
                    Self::tops(ColumnPos::new(centre.x + dx, centre.z + dz))
                })
                .collect();
            let mut volume = LightVolume::new();
            volume.begin(centre, std::array::from_fn(|c| &tops[c]));
            for n in 0..NEIGHBOURS {
                let [dx, dy, dz] = neighbour_offset(n);
                let chunk = ChunkPos::new(centre.x + dx, centre.y + dy, centre.z + dz);
                volume.lay(n, (0..VOLUME).map(self.chunk(chunk)), table);
            }
            volume.flood(table);
            volume
        }

        /// The box of `body`, every chunk laid.
        fn actor_box(&self, table: &MorkBlockTable, body: Body) -> ActorBox {
            let first = body.box_origin().chunk();
            let tops: Vec<ColumnTops> = (0..ACTOR_BOX_COLUMNS)
                .map(|c| {
                    let (dx, dz) = (c % ACTOR_BOX_CHUNKS_A_SIDE, c / ACTOR_BOX_CHUNKS_A_SIDE);
                    Self::tops(ColumnPos::new(first.x + dx as i32, first.z + dz as i32))
                })
                .collect();
            let mut lit = ActorBox::new();
            lit.begin(body, std::array::from_fn(|c| &tops[c]));
            for n in 0..ACTOR_BOX_CHUNKS {
                let [dx, dy, dz] = box_chunk_offset(n);
                let chunk = ChunkPos::new(first.x + dx as i32, first.y + dy as i32, first.z + dz as i32);
                lit.lay(n, self.chunk(chunk), table);
            }
            lit
        }
    }

    use super::super::coords::ColumnPos;

    /// A body in the centre chunk of the neighbourhood of chunk 0 1 0, across a chunk's edge in
    /// neither, and its eye.
    const BODY: Body = Body { low: VoxelPos::new(5, 18, 6), high: VoxelPos::new(6, 21, 7) };
    const EYE: VoxelPos = VoxelPos::new(6, 21, 7);
    const CENTRE_CHUNK: ChunkPos = ChunkPos::new(0, 1, 0);

    fn at_eye(v: VoxelPos) -> bool {
        v == EYE
    }

    #[test]
    fn a_carried_light_lights_as_a_lamp_of_its_level_at_its_eye() {
        let table = table();
        let world = World::new(at_eye, BODY);
        // The lamp at the eye is the only emitter, so the volume's block light is its alone.
        let volume = world.volume(&table, CENTRE_CHUNK);
        let mut lit = world.actor_box(&table, BODY);
        let mut grid = vec![0; CARRIED_LIGHT_BYTES];
        let lamp = table.emission(world.lamp);
        for level in [lamp, 8, 1] {
            lit.carried(EYE, level, &mut grid);
            let corner = carried_corner(EYE);
            let mut reached = 0;
            for y in 0..CARRIED_GRID_SIDE {
                for z in 0..CARRIED_GRID_SIDE {
                    for x in 0..CARRIED_GRID_SIDE {
                        let at = VoxelPos::new(corner.x + x as i32, corner.y + y as i32, corner.z + z as i32);
                        let lamp_lit = block(volume.light(volume.index_of(at).expect("the grid is in the volume")));
                        let expected = lamp_lit.saturating_sub(lamp - level);
                        assert_eq!(carried_level(&grid, corner, at), expected, "level {level} at {at:?}");
                        reached += usize::from(expected > 0);
                    }
                }
            }
            assert_eq!(carried_level(&grid, corner, EYE), level, "full at the eye");
            assert!(level == 1 || reached > 7, "level {level} spreads past its eye: {reached}");
        }
    }

    #[test]
    fn a_wall_stops_a_carried_light_and_an_eye_in_rock_lights_nothing() {
        let table = table();
        let stone = test_block("stone");
        let air = |_: usize| AIR;
        // Open air, but for a wall of stone two voxels from the eye on x.
        let mut lit = ActorBox::new();
        lit.begin(BODY, [&[NO_TOP; AREA]; ACTOR_BOX_COLUMNS]);
        let wall_x = EYE.x + 2;
        for n in 0..ACTOR_BOX_CHUNKS {
            let first = BODY.box_origin().chunk();
            let chunk_x = first.x + box_chunk_offset(n)[0] as i32;
            lit.lay(n, |i| if (chunk_x << SHIFT) + local_xyz(i).0 as i32 == wall_x { stone } else { AIR }, &table);
        }
        let mut grid = vec![0; CARRIED_LIGHT_BYTES];
        lit.carried(EYE, MAX_LIGHT, &mut grid);
        // The level `x`, `y`, `z` voxels from the eye.
        let at = |x: i32, y: i32, z: i32| {
            carried_level(&grid, carried_corner(EYE), VoxelPos::new(EYE.x + x, EYE.y + y, EYE.z + z))
        };
        let reach = CARRIED_REACH as i32;
        assert_eq!(at(1, 0, 0), MAX_LIGHT - 1);
        assert_eq!(at(2, 0, 0), 0, "the wall is dark");
        for x in 2..=reach {
            for y in -reach..=reach {
                for z in -reach..=reach {
                    assert_eq!(at(x, y, z), 0, "behind the wall at {x} {y} {z}");
                }
            }
        }
        assert_eq!(at(-14, 0, 0), 1, "the open side is lit to its reach");
        // The same air without the wall, but the eye in stone.
        lit.begin(BODY, [&[NO_TOP; AREA]; ACTOR_BOX_COLUMNS]);
        for n in 0..ACTOR_BOX_CHUNKS {
            lit.lay(n, air, &table);
        }
        lit.lay(
            box_chunk(
                (EYE.chunk().x - BODY.box_origin().chunk().x) as usize,
                (EYE.chunk().y - BODY.box_origin().chunk().y) as usize,
                (EYE.chunk().z - BODY.box_origin().chunk().z) as usize,
            ),
            |i| if i == EYE.index() { stone } else { AIR },
            &table,
        );
        lit.carried(EYE, MAX_LIGHT, &mut grid);
        assert!(grid.iter().all(|&level| level == 0), "an eye in rock lights nothing");
    }

    #[test]
    fn each_pooled_copy_holds_the_brightest_of_its_cells() {
        // Corners on both sides of zero, so that cells floor rather than truncate.
        for corner in [VoxelPos::new(-3, -17, 5), VoxelPos::new(1, 0, -2), VoxelPos::new(-14, 7, -1)] {
            let mut bytes = vec![0xee; CARRIED_LIGHT_BYTES];
            let level = |x: usize, y: usize, z: usize| (mix(grid_index(x, y, z) as i32, corner.x, corner.z) % 16) as u8;
            pack(corner, level, &mut bytes);
            for (&edge, &offset) in POOLED_EDGES.iter().zip(&POOLED_OFFSETS) {
                let (side, first) = (pooled_side(edge), pooled_corner(corner, edge));
                let mut expected = vec![0u8; side.pow(3)];
                for y in 0..CARRIED_GRID_SIDE {
                    for z in 0..CARRIED_GRID_SIDE {
                        for x in 0..CARRIED_GRID_SIDE {
                            let world = [corner.x + x as i32, corner.y + y as i32, corner.z + z as i32];
                            let [cx, cy, cz] = std::array::from_fn(|a| world[a].div_euclid(edge as i32) - first[a])
                                .map(|c| {
                                    assert!((0..side as i32).contains(&c), "every voxel has its cell");
                                    c as usize
                                });
                            let cell = &mut expected[cx + side * (cz + side * cy)];
                            *cell = (*cell).max(level(x, y, z));
                        }
                    }
                }
                assert_eq!(&bytes[offset..offset + side.pow(3)], &expected[..], "cells of {edge} at {corner:?}");
            }
        }
    }

    #[test]
    fn a_light_job_s_box_allocates_nothing_once_made() {
        use mork_test_support::thread_allocations;
        let table = table();
        let world = World::new(at_eye, BODY);
        let bodies = [BODY, Body { low: VoxelPos::new(2, 16, 3), high: VoxelPos::new(10, 24, 11) }];
        // The tops a job reads from the session, made before the stretch counted.
        let tops: Vec<Vec<ColumnTops>> = bodies
            .iter()
            .map(|body| {
                let first = body.box_origin().chunk();
                (0..ACTOR_BOX_COLUMNS)
                    .map(|c| {
                        let (dx, dz) = (c % ACTOR_BOX_CHUNKS_A_SIDE, c / ACTOR_BOX_CHUNKS_A_SIDE);
                        World::tops(ColumnPos::new(first.x + dx as i32, first.z + dz as i32))
                    })
                    .collect()
            })
            .collect();
        // What a worker makes before the core freezes.
        let mut lit = ActorBox::new();
        let mut grid = vec![0; CARRIED_LIGHT_BYTES];

        let before = thread_allocations();
        for (body, tops) in bodies.iter().zip(&tops) {
            lit.begin(*body, std::array::from_fn(|c| &tops[c]));
            let first = body.box_origin().chunk();
            for n in 0..ACTOR_BOX_CHUNKS {
                let [dx, dy, dz] = box_chunk_offset(n);
                lit.lay(
                    n,
                    world.chunk(ChunkPos::new(first.x + dx as i32, first.y + dy as i32, first.z + dz as i32)),
                    &table,
                );
            }
            std::hint::black_box(lit.actor_light(&table, *body));
            lit.carried(body.high, 8, &mut grid);
        }
        assert_eq!(thread_allocations() - before, 0, "a light job allocated");
        // The control: one allocation here is counted as one.
        let before = thread_allocations();
        std::hint::black_box(Box::new(0u64));
        assert_eq!(thread_allocations() - before, 1, "the counting allocator counts this thread's allocations");
    }

    #[test]
    fn an_actor_is_lit_by_the_brightest_light_over_its_body() {
        let table = table();
        // Lamps here and there, sky above the tops: both channels vary over the body.
        let world = World::new(|v| mix(v.x, v.y, v.z).is_multiple_of(97), BODY);
        let volume = world.volume(&table, CENTRE_CHUNK);
        let mut seen = Vec::new();
        for body in [
            BODY,
            Body { low: VoxelPos::new(2, 16, 3), high: VoxelPos::new(10, 24, 11) },
            Body { low: VoxelPos::new(9, 26, 1), high: VoxelPos::new(9, 27, 1) },
        ] {
            let mut lit = world.actor_box(&table, body);
            let mut expected = ActorLight::default();
            for y in body.low.y..=body.high.y {
                for z in body.low.z..=body.high.z {
                    for x in body.low.x..=body.high.x {
                        let light = volume.light(volume.index_of(VoxelPos::new(x, y, z)).expect("in the volume"));
                        expected =
                            ActorLight { sky: expected.sky.max(sky(light)), block: expected.block.max(block(light)) };
                    }
                }
            }
            assert_eq!(lit.actor_light(&table, body), expected, "{body:?}");
            seen.push(expected);
        }
        // Lit by neither channel alone nor alike everywhere, or the comparison shows little.
        assert!(seen.iter().any(|lit| lit.sky > 0) && seen.iter().any(|lit| lit.block > 0), "{seen:?}");
        assert!(
            seen.iter().any(|lit| lit.sky < MAX_LIGHT && lit.sky > 0 || lit.block > 0 && lit.block < MAX_LIGHT),
            "{seen:?}"
        );
    }
}
