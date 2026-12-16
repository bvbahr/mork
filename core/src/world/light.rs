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

use super::block::{AIR, MorkBlockId, MorkBlockTable};
use super::coords::{
    AREA, ChunkPos, ColumnPos, EDGE, MIN_Y, SHIFT, VOLUME, VOXELS_PER_METRE, VoxelPos, column_index, local_index,
    local_xyz,
};
use crate::actors::arena::{Arena, Full};
use crate::actors::position::MorkPosition;
use crate::content::{MAX_BODY_METRES, MorkHabitus};
use std::ops::DerefMut;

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

/// Where a lit box's buffers are made, once, when the box is: on the heap (`Heap`), as a worker's
/// are, or laid in a block (`Arena`), as the core's light check's are in the process block
/// (D-PSG42SGCEEZ762OS).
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

/// Voxel indices, at most a box's volume of them, pushed and popped in a buffer made once.
struct Indices<S: Store> {
    items: S::Buf<u32>,
    len: usize,
}

impl<S: Store> Indices<S> {
    fn made_in(store: &S, capacity: usize) -> Result<Self, Full> {
        Ok(Self { items: store.buf(capacity, 0)?, len: 0 })
    }

    fn as_slice(&self) -> &[u32] {
        &self.items[..self.len]
    }

    fn push(&mut self, v: u32) {
        self.items[self.len] = v;
        self.len += 1;
    }

    fn last(&self) -> Option<&u32> {
        self.as_slice().last()
    }

    fn pop(&mut self) {
        self.len -= 1;
    }

    fn clear(&mut self) {
        self.len = 0;
    }

    fn sort_unstable_by_key<K: Ord>(&mut self, key: impl FnMut(&u32) -> K) {
        self.items[..self.len].sort_unstable_by_key(key);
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
    wave: Indices<S>,
    next: Indices<S>,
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
            wave: Indices::made_in(store, Self::VOLUME)?,
            next: Indices::made_in(store, Self::VOLUME)?,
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
    fn flood_sky(&mut self, tops: &[i32], y0: i32) {
        self.wave.clear();
        for z in 0..N {
            for x in 0..N {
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
                for y in first..N {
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
    fn flood_blocks(&mut self, sources: &mut Indices<S>, level_of: impl Fn(u32) -> u8) {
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
        for &v in self.wave.as_slice() {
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

    /// Lights the box by the sky above `tops` and by the blocks `ids` emit, its lowest voxel at
    /// height `y0`; `sources` is room for the emitting voxels.
    fn flood_all(
        &mut self,
        tops: &[i32],
        y0: i32,
        ids: &[MorkBlockId],
        table: &MorkBlockTable,
        sources: &mut Indices<S>,
    ) {
        self.light.fill(0);
        self.flood_sky(tops, y0);
        sources.clear();
        for (v, &id) in ids.iter().enumerate() {
            if !self.opaque[v] && table.emission(id) > 0 {
                sources.push(v as u32);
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
    /// Column tops by `x + SIDE * z`.
    tops: S::Buf<i32>,
    /// The open emitting voxels, which the block flood starts from.
    emitters: Indices<S>,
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
            tops: store.buf(SIDE * SIDE, NO_TOP)?,
            emitters: Indices::made_in(store, volume)?,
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
                for x in 0..SIDE {
                    self.ids[row + x] = AIR;
                    self.flood.opaque[row + x] = y0 + y as i32 <= self.tops[x + SIDE * z];
                }
            }
        }
    }

    /// Lays neighbour `n`'s blocks in, in voxel order.
    pub fn lay(&mut self, n: usize, blocks: impl Iterator<Item = MorkBlockId>, table: &MorkBlockTable) {
        let [dx, dy, dz] = neighbour_offset(n).map(|d| (d + 1) as usize * EDGE);
        for (i, id) in blocks.take(VOLUME).enumerate() {
            let (x, y, z) = local_xyz(i);
            let v = volume_index(dx + x, dy + y, dz + z);
            self.ids[v] = id;
            self.flood.opaque[v] = table.opaque(id);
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

    pub fn light(&self, v: usize) -> Light {
        self.flood.light(v)
    }

    /// The volume index of world voxel `v`, if it lies in the volume.
    pub fn index_of(&self, v: VoxelPos) -> Option<usize> {
        let low = |c: i32| (c - 1) << SHIFT;
        let (x, y, z) = (v.x - low(self.centre.x), v.y - low(self.centre.y), v.z - low(self.centre.z));
        let inside = |c: i32| (0..SIDE as i32).contains(&c);
        (inside(x) && inside(y) && inside(z)).then(|| volume_index(x as usize, y as usize, z as usize))
    }

    /// Lights the volume as laid. Exact within `MAX_LIGHT` voxels of its faces' insides, which
    /// holds the centre chunk and its shell: a path of light to them never leaves the volume.
    pub fn flood(&mut self, table: &MorkBlockTable) {
        let y0 = self.min_y();
        self.flood.flood_all(&self.tops, y0, &self.ids, table, &mut self.emitters);
    }
}

/// How far a carried light of the brightest level reaches from its source on each axis: it falls
/// one a voxel, and the last voxel it reaches gets 1.
pub const CARRIED_REACH: usize = MAX_LIGHT as usize - 1;
/// The side of a point light's grid in voxels, its source at the centre: every voxel a light of any
/// level reaches. A bound of the mechanism.
pub const CARRIED_GRID_SIDE: usize = 2 * CARRIED_REACH + 1;
/// The side of the lattice a grid is published as: the corners of its voxels, one more a side. Each
/// lattice point holds the brightest of the eight voxels around it, as the mesh lights its corners,
/// so that a face reads four values a light, one for each corner of its square (task/corner-grid).
pub const CARRIED_LATTICE_SIDE: usize = CARRIED_GRID_SIDE + 1;
pub const CARRIED_LATTICE_POINTS: usize = CARRIED_LATTICE_SIDE.pow(3);

/// The edge in voxels of the cells of each coarse step a chunk is meshed at (`mesh::COARSE_LEVELS`):
/// a coarse face is lit from the brightest of a cell, so a grid keeps a copy pooled at each.
pub const POOLED_EDGES: [usize; 2] = [2, 4];
const _: () = assert!(POOLED_EDGES.len() == super::mesh::COARSE_LEVELS, "a pooled copy for each coarse step");

/// How many cells a side a grid's copy pooled at cells of `edge` voxels has: the most cells, which
/// start where the world's voxels do, a grid's side meets wherever it starts.
pub const fn pooled_side(edge: usize) -> usize {
    (CARRIED_GRID_SIDE + edge - 2) / edge + 1
}

/// Where each pooled copy starts in a carried light's bytes, after the lattice.
pub const POOLED_OFFSETS: [usize; 2] =
    [CARRIED_LATTICE_POINTS, CARRIED_LATTICE_POINTS + pooled_side(POOLED_EDGES[0]).pow(3)];
/// A carried light's bytes: its lattice, then each pooled copy, a level a byte, x fastest, then z, then
/// y, padded to the whole words the shaders read.
pub const CARRIED_LIGHT_BYTES: usize = (POOLED_OFFSETS[1] + pooled_side(POOLED_EDGES[1]).pow(3)).next_multiple_of(4);

/// The index in a lattice, or in a grid as the job lays its voxels out (`ActorBox::carried_voxels`),
/// of its point or voxel `x`, `y`, `z`.
pub const fn lattice_index(x: usize, y: usize, z: usize) -> usize {
    cube_index(CARRIED_LATTICE_SIDE, x, y, z)
}

/// The index in a cube `side` cells across, x fastest, then z, then y, of its cell `x`, `y`, `z`.
pub const fn cube_index(side: usize, x: usize, y: usize, z: usize) -> usize {
    x + side * (z + side * y)
}

/// One of the three cubes of levels in a carried light's bytes: where it starts, its side, and the
/// world coordinates of its first cell on each axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section {
    pub offset: usize,
    pub side: usize,
    pub first: [i32; 3],
}

impl Section {
    /// The cube's range of a carried light's bytes.
    pub fn bytes(&self) -> std::ops::Range<usize> {
        self.offset..self.offset + self.side.pow(3)
    }
}

/// The sections of the carried light whose grid's lowest corner is `corner`: the lattice, whose
/// points lie at the voxels' corners, then each pooled copy.
pub fn sections(corner: VoxelPos) -> [Section; 3] {
    let pooled = |step: usize| Section {
        offset: POOLED_OFFSETS[step],
        side: pooled_side(POOLED_EDGES[step]),
        first: pooled_corner(corner, POOLED_EDGES[step]),
    };
    [Section { offset: 0, side: CARRIED_LATTICE_SIDE, first: [corner.x, corner.y, corner.z] }, pooled(0), pooled(1)]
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
    ids: S::Buf<MorkBlockId>,
    /// Column tops by `x + ACTOR_BOX_SIDE * z`.
    tops: S::Buf<i32>,
    sources: Indices<S>,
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
            ids: store.buf(volume, AIR)?,
            tops: store.buf(ACTOR_BOX_SIDE * ACTOR_BOX_SIDE, NO_TOP)?,
            sources: Indices::made_in(store, volume)?,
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

    /// Starts the box of `body` from the tops `column_tops` writes for each chunk column the box
    /// intersects, returning `false` if any intersecting column's tops are unavailable.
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
        for y in 0..n {
            for z in 0..n {
                let row = Flood::<ACTOR_BOX_SIDE>::index(0, y, z);
                for x in 0..n {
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
        // The box's voxels inside the chunk on `axis`, in the box's coordinates.
        let span = |axis: usize| {
            let low = (chunk[axis] << SHIFT) - origin[axis];
            low.max(0)..(low + EDGE as i32).min(ACTOR_BOX_SIDE as i32)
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
        self.flood.flood_all(&self.tops, self.origin.y, &self.ids, table, &mut self.sources);
    }

    /// The light at world voxel `v` from the box's last flood; `v` must lie inside the box.
    pub fn voxel_light(&self, v: VoxelPos) -> Light {
        let at = self.index_of(v).expect("voxel is in the box");
        self.flood.light(at)
    }

    /// Lights the box by the sky and the blocks and gives the light over the voxels of `body`, the
    /// box was begun for: exact, as every path of light to them lies in the box.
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

    /// Lights the box by a point light of `level` at `eye` alone, and writes its grid, centred on
    /// `eye`, as a lattice, and the grid's pooled copies into `out`, `CARRIED_LIGHT_BYTES` long. An
    /// eye in an opaque voxel lights nothing, as a lamp there would not.
    pub fn carried(&mut self, eye: VoxelPos, level: u8, out: &mut [u8]) {
        self.carried_voxels(eye, level, out);
        pool(carried_corner(eye), out);
        raise_to_lattice(out);
    }

    /// Lights the box as `carried` does, and writes only the grid's voxels into `out`, voxel `x`, `y`,
    /// `z` at `lattice_index`, the lattice's last plane on each axis 0.
    pub fn carried_voxels(&mut self, eye: VoxelPos, level: u8, out: &mut [u8]) {
        assert_eq!(out.len(), CARRIED_LIGHT_BYTES, "a carried light's bytes");
        assert!((1..=MAX_LIGHT).contains(&level), "a carried light's level is a light level");
        // All of it, the padding past the pooled copies too: the slot is uploaded whole.
        out.fill(0);
        self.flood.light.fill(0);
        let source = self.index_of(eye).expect("the eye is in its body's box");
        self.sources.clear();
        if !self.flood.opaque(source) {
            self.sources.push(source as u32);
        }
        self.flood.flood_blocks(&mut self.sources, |_| level);
        let corner = carried_corner(eye);
        let first = self.index_of(corner).expect("the grid is in its body's box");
        for y in 0..CARRIED_GRID_SIDE {
            for z in 0..CARRIED_GRID_SIDE {
                let row = first + Flood::<ACTOR_BOX_SIDE>::index(0, y, z);
                for x in 0..CARRIED_GRID_SIDE {
                    out[lattice_index(x, y, z)] = block(self.flood.light(row + x));
                }
            }
        }
    }
}

/// Turns a grid's voxels, laid out as `carried_voxels` leaves them, into its lattice: each point the
/// brightest of the eight voxels around it, the voxel at the point's own index and the seven before
/// it, those past the grid's low edge 0. One pass along each axis, each from the end of its line, so
/// that a point reads the voxels before it as they were laid.
pub(crate) fn raise_to_lattice(bytes: &mut [u8]) {
    let side = CARRIED_LATTICE_SIDE;
    let lattice = &mut bytes[..CARRIED_LATTICE_POINTS];
    for row in lattice.chunks_exact_mut(side) {
        for x in (1..side).rev() {
            row[x] = row[x].max(row[x - 1]);
        }
    }
    for plane in lattice.chunks_exact_mut(side * side) {
        for z in (1..side).rev() {
            let (before, row) = plane.split_at_mut(z * side);
            for (at, behind) in row[..side].iter_mut().zip(&before[(z - 1) * side..]) {
                *at = (*at).max(*behind);
            }
        }
    }
    for y in (1..side).rev() {
        let (before, plane) = lattice.split_at_mut(y * side * side);
        for (at, behind) in plane[..side * side].iter_mut().zip(&before[(y - 1) * side * side..]) {
            *at = (*at).max(*behind);
        }
    }
}

/// Fills a carried light's pooled copies from its grid's voxels, as `carried_voxels` leaves them,
/// the grid's lowest corner `corner`: each cell the brightest of the grid's voxels in it.
pub(crate) fn pool(corner: VoxelPos, bytes: &mut [u8]) {
    let corner_at = [corner.x, corner.y, corner.z];
    for (&edge, &offset) in POOLED_EDGES.iter().zip(&POOLED_OFFSETS) {
        let (side, first) = (pooled_side(edge), pooled_corner(corner, edge));
        bytes[offset..offset + side.pow(3)].fill(0);
        // The cell on `axis` of the grid's voxel `at` along it.
        let cell =
            |at: usize, axis: usize| ((corner_at[axis] + at as i32).div_euclid(edge as i32) - first[axis]) as usize;
        for y in 0..CARRIED_GRID_SIDE {
            for z in 0..CARRIED_GRID_SIDE {
                let row = offset + side * (cell(z, 2) + side * cell(y, 1));
                for x in 0..CARRIED_GRID_SIDE {
                    let (level, at) = (bytes[lattice_index(x, y, z)], row + cell(x, 0));
                    bytes[at] = bytes[at].max(level);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::tests_support::{test_block, test_shared};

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
            lit.carried_voxels(EYE, level, &mut grid);
            let corner = carried_corner(EYE);
            let mut reached = 0;
            for y in 0..CARRIED_GRID_SIDE {
                for z in 0..CARRIED_GRID_SIDE {
                    for x in 0..CARRIED_GRID_SIDE {
                        let at = VoxelPos::new(corner.x + x as i32, corner.y + y as i32, corner.z + z as i32);
                        let lamp_lit = block(volume.light(volume.index_of(at).expect("the grid is in the volume")));
                        let expected = lamp_lit.saturating_sub(lamp - level);
                        assert_eq!(grid[lattice_index(x, y, z)], expected, "level {level} at {at:?}");
                        reached += usize::from(expected > 0);
                    }
                }
            }
            assert_eq!(grid[lattice_index(CARRIED_REACH, CARRIED_REACH, CARRIED_REACH)], level, "full at the eye");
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
        lit.carried_voxels(EYE, MAX_LIGHT, &mut grid);
        let c = CARRIED_REACH;
        assert_eq!(grid[lattice_index(c + 1, c, c)], MAX_LIGHT - 1);
        assert_eq!(grid[lattice_index(c + 2, c, c)], 0, "the wall is dark");
        for x in c + 2..CARRIED_GRID_SIDE {
            for y in 0..CARRIED_GRID_SIDE {
                for z in 0..CARRIED_GRID_SIDE {
                    assert_eq!(grid[lattice_index(x, y, z)], 0, "behind the wall at {x} {y} {z}");
                }
            }
        }
        assert_eq!(grid[lattice_index(c - 14, c, c)], 1, "the open side is lit to its reach");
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
    fn a_carried_light_is_published_as_the_brightest_voxel_around_each_lattice_point() {
        let table = table();
        let world = World::new(|v| mix(v.x, v.y, v.z).is_multiple_of(53), BODY);
        let mut lit = world.actor_box(&table, BODY);
        // Filled with what no light is, so that a byte left unwritten, the padding among them, shows.
        let (mut voxels, mut published) = (vec![0xee; CARRIED_LIGHT_BYTES], vec![0xee; CARRIED_LIGHT_BYTES]);
        lit.carried_voxels(EYE, 12, &mut voxels);
        lit.carried(EYE, 12, &mut published);
        // The voxel at `(x, y, z)`, 0 past the grid's edge.
        let voxel = |x: usize, y: usize, z: usize| {
            if x.max(y).max(z) < CARRIED_GRID_SIDE { voxels[lattice_index(x, y, z)] } else { 0 }
        };
        let mut lit_points = 0;
        for y in 0..CARRIED_LATTICE_SIDE {
            for z in 0..CARRIED_LATTICE_SIDE {
                for x in 0..CARRIED_LATTICE_SIDE {
                    let around = (0..8).filter_map(|k| {
                        Some(voxel(x.checked_sub(k & 1)?, y.checked_sub(k >> 2)?, z.checked_sub(k >> 1 & 1)?))
                    });
                    let brightest = around.max().expect("a point touches a voxel");
                    assert_eq!(published[lattice_index(x, y, z)], brightest, "point {x} {y} {z}");
                    lit_points += usize::from(brightest > 0);
                }
            }
        }
        assert!(lit_points > CARRIED_GRID_SIDE.pow(2), "the light spreads: {lit_points}");
        // The lattice is the light's, and the pooled copies are of the voxels it was made from.
        let mut pooled = voxels.clone();
        pool(carried_corner(EYE), &mut pooled);
        assert_eq!(pooled[CARRIED_LATTICE_POINTS..], published[CARRIED_LATTICE_POINTS..]);
        let payload = POOLED_OFFSETS[1] + pooled_side(POOLED_EDGES[1]).pow(3);
        assert!(published[payload..].iter().all(|&byte| byte == 0), "the padding is zero");
    }

    #[test]
    fn each_pooled_copy_holds_the_brightest_of_its_cells() {
        // Corners on both sides of zero, so that cells floor rather than truncate.
        for corner in [VoxelPos::new(-3, -17, 5), VoxelPos::new(1, 0, -2), VoxelPos::new(-14, 7, -1)] {
            let mut bytes = vec![0xee; CARRIED_LIGHT_BYTES];
            for y in 0..CARRIED_GRID_SIDE {
                for z in 0..CARRIED_GRID_SIDE {
                    for x in 0..CARRIED_GRID_SIDE {
                        let at = lattice_index(x, y, z);
                        bytes[at] = (mix(at as i32, corner.x, corner.z) % 16) as u8;
                    }
                }
            }
            pool(corner, &mut bytes);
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
                            *cell = (*cell).max(bytes[lattice_index(x, y, z)]);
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
