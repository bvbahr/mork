//! Integer-only worldgen (D-276Z5EFVMZJ73CIW): rolling terrain with mountains, overhangs from a
//! 3D noise band around the surface, caves, and buildings up to towers.
//!
//! Every block is a function of its world voxel position alone, never of chunk layout.
//! `block_at` is the per-voxel definition; `generate_chunk` is the same arithmetic with each
//! chunk's noise lattices and building plots cached.
//!
//! Only terrain is placed from the terrain seed that clients receive (D-FM5HROUS7T3JWQNK).

use serde::Deserialize;

use super::block::{AIR, Facing, MORK_SHAPE_CUBE, MORK_SHAPE_LADDER_FIRST, MorkBlockId, MorkBlockTable};
use super::chunk::Blocks;
use super::coords::{AREA, ChunkPos, EDGE, MAX_Y, MIN_Y, SHIFT, VoxelPos, column_index, local_index};
use super::light::{ColumnTops, Heap, NO_TOP, Store};
use super::map::Layers;
use super::voxel::Voxel;
use crate::actors::arena::Full;
use crate::content::{between, within};
use crate::movement::facets::Limit;

/// Which terrain this code makes from a seed. A server and a client that differ here disagree on
/// every untouched chunk, so the handshake declines them, and a save is to record it
/// (D-D6P6OYIFXHKOTV7Z). Raise it with every change of the terrain, and so with the values
/// `worldgen_is_pinned_across_builds` and the map's `the_map_is_pinned_across_builds` pin.
pub const WORLDGEN_VERSION: u32 = 9;

/// Building plots are 128 voxels (64 m) square; at most one building per plot. A chunk's plots
/// are cached on the assumption that it touches at most four, so this is mechanism, not content.
const PLOT_SHIFT: u32 = 7;

/// The most blocks the walls role lists.
pub const MORK_MAX_WALLS: usize = 4;

/// What terrain is made of and how its shapes are sized, resolved from content
/// (D-4E4CXEBLW34HYYGO): the block that fills each of worldgen's roles, and the shape numbers.
/// Plain data, so that it crosses the C API from the client's content to the session generating
/// its chunks; generators are made before content is known and are handed it per call.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkWorldgen {
    /// The top voxel of open ground.
    pub surface: MorkBlockId,
    /// The ground under the surface, `subsoil_depth` deep.
    pub subsoil: MorkBlockId,
    /// The ground below the subsoil.
    pub rock: MorkBlockId,
    /// A building's foundation and the slab of each storey.
    pub slab: MorkBlockId,
    /// The ladder up a building's shaft, the facing a climber on it has toward +z, the shaft's wall.
    pub ladder: MorkBlockId,
    /// The windows in a building's walls, a band of them on each storey.
    pub window: MorkBlockId,
    /// Hangs from some storeys' ceilings.
    pub lamp: MorkBlockId,
    /// What a building's walls may be built of; each building's plot picks one.
    pub walls: [MorkBlockId; MORK_MAX_WALLS],
    /// How many of `walls` are blocks, from 1.
    pub wall_kinds: u32,
    pub shape: MorkShape,
    /// Ground laid over the seed's for a bench to stand its crowd on; none in play.
    pub stepped: MorkSteppedGround,
    /// Non-zero (1) when this set uses map-driven faceted ground; 0 for the existing voxel ground.
    /// Crosses the C API as `uint8_t`, 0 or 1.
    pub faceted: u8,
    /// The steepest natural ground that is walked up: the squared tangent of its slope in 65536ths, 0 where content
    /// names none, which only a set without faceted ground may do (`walk_limit`).
    pub walk_slope_sq: u32,
}

/// Ground of one-voxel steps, in voxels: within `reach` of (`x`, `z`) on either axis, each square of `tile` voxels a
/// side is filled with the slab block at `floor`, or at `floor` and one over it, about half of them each. The squares
/// within `flat_reach` of (`flat_x`, `flat_z`) are never raised, so that what stands there stands at a known height.
/// A `reach` of 0 is no such ground.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MorkSteppedGround {
    pub x: i32,
    pub z: i32,
    pub reach: i32,
    pub floor: i32,
    pub tile: i32,
    pub flat_x: i32,
    pub flat_z: i32,
    pub flat_reach: i32,
}

impl MorkSteppedGround {
    /// Whether there is any such ground.
    pub fn is_laid(&self) -> bool {
        self.reach > 0
    }

    /// Lays this ground over the chunk at `pos`, generated into `out`.
    fn lay_over(&self, slab: MorkBlockId, pos: ChunkPos, out: &mut Blocks) {
        let slab = Voxel::bare(slab).expect("worldgen places the palette's blocks");
        for z in 0..EDGE {
            for x in 0..EDGE {
                let column = pos.voxel(local_index(x, 0, z));
                let Some(top) = self.top(column.x, column.z) else { continue };
                for y in 0..EDGE {
                    if (self.floor..=top).contains(&pos.voxel(local_index(x, y, z)).y) {
                        out[local_index(x, y, z)] = slab;
                    }
                }
            }
        }
    }

    /// The topmost voxel this ground fills in column (`x`, `z`), or `None` where it is not laid.
    pub fn top(&self, x: i32, z: i32) -> Option<i32> {
        let within = |at: i32, centre: i32, reach: i32| at.abs_diff(centre) < reach.unsigned_abs();
        if !(within(x, self.x, self.reach) && within(z, self.z, self.reach)) {
            return None;
        }
        let flat = within(x, self.flat_x, self.flat_reach) && within(z, self.flat_z, self.flat_reach);
        let raised = mix(0, SALT_STEPPED, x.div_euclid(self.tile), 0, z.div_euclid(self.tile)) & 1 == 1;
        Some(self.floor + i32::from(raised && !flat))
    }

    /// Whether this ground fills `v`.
    fn fills(&self, v: VoxelPos) -> bool {
        self.top(v.x, v.z).is_some_and(|top| (self.floor..=top).contains(&v.y))
    }

    /// Fails with the reason when worldgen cannot lay it.
    pub fn validate(&self) -> Result<(), String> {
        let Self { reach, floor, tile, flat_reach, .. } = *self;
        between("reach", reach, 0, 512)?;
        if reach == 0 {
            return Ok(());
        }
        between("floor", floor, MIN_Y, MAX_Y - 2)?;
        between("tile", tile, 1, 64)?;
        between("flat_reach", flat_reach, 0, 512)
    }
}

/// The numbers worldgen's shapes are sized by, in voxels.
#[repr(C)]
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MorkShape {
    /// Half-height of the band around the surface where 3D noise carves overhangs.
    pub overhang: i32,
    /// Caves start this far below the surface, so the ground keeps a skin.
    pub cave_skin: i32,
    /// How deep the subsoil goes under the surface voxel.
    pub subsoil_depth: i32,
    /// The least gap between a building and the edge of its plot.
    pub plot_margin: i32,
    /// One storey's height, slab included.
    pub storey: i32,
    /// How deep a building's slab goes below its ground floor.
    pub foundation: i32,
    /// The height of the door in a building's ground floor, above its slab.
    pub door_height: i32,
    /// How far the wall behind a roof's hatch rises above the roof: a wall to a climber walking off the shaft.
    pub roof_wall_rise: i32,
}

impl MorkShape {
    /// Fails with the reason when worldgen cannot draw these shapes: a number outside what its
    /// arithmetic holds.
    pub fn validate(&self) -> Result<(), String> {
        let Self { overhang, cave_skin, subsoil_depth, plot_margin, storey, foundation, door_height, roof_wall_rise } =
            *self;
        within("overhang", overhang, 64)?;
        within("cave_skin", cave_skin, 64)?;
        within("subsoil_depth", subsoil_depth, 16)?;
        // The widest building, 39 voxels, fits a plot inside its margins.
        between("plot_margin", plot_margin, 0, 32)?;
        // A storey holds windows on its fourth to sixth voxels, slab first, and a lamp above them.
        between("storey", storey, 7, 32)?;
        between("foundation", foundation, 0, 32)?;
        // The door stays under the ground floor's ceiling, the next storey's slab.
        within("door_height", door_height, storey - 1)?;
        // One voxel is a step a walker takes (D-4DJW22T654YXHX4K), so the climber meets a wall from two.
        between("roof_wall_rise", roof_wall_rise, 2, 16)
    }
}

/// Fails with the reason when `squared_tangent` is no slope to walk up: at 0 a body that walks on faceted ground
/// climbs nothing, and past [`Limit::MOST_SQUARED_TANGENT`] a fixed window read for the content's greatest body is
/// more than a gather holds. Short of that, each kind of body is held to what its step can gather at the slope
/// (`walks_on_facets`).
pub(crate) fn walk_slope(squared_tangent: u32) -> Result<(), String> {
    between("walk_slope_sq", squared_tangent, 1, Limit::MOST_SQUARED_TANGENT)
}

impl MorkWorldgen {
    /// Whether this set generates and plays on map-driven faceted ground.
    pub const fn is_faceted(&self) -> bool {
        self.faceted != 0
    }

    /// The steepest natural ground that is walked up, or `None` where content names no slope.
    pub const fn walk_limit(&self) -> Option<Limit> {
        if self.walk_slope_sq == 0 { None } else { Limit::new(self.walk_slope_sq) }
    }

    /// What a country's ground is made of that names nothing itself.
    pub const fn layers(&self) -> Layers {
        Layers { surface: self.surface, subsoil: self.subsoil }
    }

    /// Fails with the reason when generating cannot place what this names: a role that is no block
    /// of `table`'s, walls to choose from that are none or more than are held, or a shape out of
    /// bounds.
    pub fn validate_against_blocks(&self, table: &MorkBlockTable) -> Result<(), String> {
        let Self {
            surface,
            subsoil,
            rock,
            slab,
            ladder,
            window,
            lamp,
            walls,
            wall_kinds,
            shape,
            stepped,
            faceted,
            walk_slope_sq,
        } = *self;
        if faceted > 1 {
            return Err(format!("faceted {faceted} is outside 0..=1"));
        }
        if faceted != 0 || walk_slope_sq != 0 {
            walk_slope(walk_slope_sq)?;
        }
        // As the content's own check does, for a worldgen that was changed after its load: a server and a session
        // are started on it through this, and a faceted world's floor would not be laid.
        if faceted != 0 && stepped.is_laid() {
            return Err("faceted is set with stepped, whose floor only the noise ground is laid over".to_owned());
        }
        let wall_kinds = usize::try_from(wall_kinds).unwrap_or(usize::MAX);
        within("wall_kinds", wall_kinds, MORK_MAX_WALLS)?;
        let mut placed =
            [surface, subsoil, rock, slab, window, lamp].into_iter().chain(walls[..wall_kinds].iter().copied());
        if let Some(id) = placed.clone().find(|&id| !table.knows(id)) {
            return Err(format!("block {id} is not in the palette"));
        }
        // The generators write their blocks bare, which leaves a shape without the way it lies, and make ground and
        // walls of them, which a ladder is not.
        if let Some(id) = placed.find(|&id| table.shape(id) != MORK_SHAPE_CUBE) {
            return Err(format!("block {id} is a slant, a post, a panel or a ladder, which only a building lays"));
        }
        if table.ladder(ladder) != Facing::of_shape(MORK_SHAPE_LADDER_FIRST) {
            return Err(format!("block {ladder} is not a ladder facing +z"));
        }
        shape.validate().map_err(|why| format!("shape.{why}"))?;
        stepped.validate().map_err(|why| format!("stepped.{why}"))
    }
}

// Salts keep the noise fields independent.
const SALT_BROAD: u64 = 1;
const SALT_HILLS: u64 = 2;
const SALT_BUMPS: u64 = 3;
const SALT_MOUNTAIN: u64 = 4;
const SALT_OVERHANG: u64 = 5;
const SALT_TUNNEL_A: u64 = 6;
const SALT_TUNNEL_B: u64 = 7;
const SALT_CAVERN: u64 = 8;
const SALT_PLOT: u64 = 9;
const SALT_LAMP: u64 = 10;
const SALT_STEPPED: u64 = 11;

/// 3D fields and their lattice cell sizes (log2, in voxels).
const OVERHANG_SHIFT: u32 = 4;
const TUNNEL_SHIFT: u32 = 4;
const CAVERN_SHIFT: u32 = 5;

pub(super) fn mix(seed: u64, salt: u64, x: i32, y: i32, z: i32) -> u64 {
    let mut h = seed ^ salt.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    for v in [x, y, z] {
        h = (h ^ u64::from(v as u32)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h ^= h >> 31;
    }
    h = h.wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^ (h >> 29)
}

fn lattice(seed: u64, salt: u64, x: i32, y: i32, z: i32) -> u32 {
    (mix(seed, salt, x, y, z) & 0xff) as u32
}

/// Integer smoothstep of `t` in `0..1 << shift`, same scale.
fn smooth(t: u32, shift: u32) -> u32 {
    let s = 1u64 << shift;
    let t = u64::from(t);
    ((t * t * (3 * s - 2 * t)) >> (2 * shift)) as u32
}

fn lerp(a: u32, b: u32, t: u32, shift: u32) -> u32 {
    a * ((1 << shift) - t) + b * t
}

/// The lattice values at the corners of the 2D cell `cell`, indexed `dx | dz << 1`.
fn corners2(seed: u64, salt: u64, cell: [i32; 2]) -> [u32; 4] {
    std::array::from_fn(|i| lattice(seed, salt, cell[0] + (i & 1) as i32, 0, cell[1] + (i >> 1) as i32))
}

/// Smoothstepped bilinear interpolation of a cell's corners at column (`x`, `z`).
fn blend2(c: [u32; 4], x: i32, z: i32, shift: u32) -> u32 {
    let mask = (1 << shift) - 1;
    let (fx, fz) = (smooth((x & mask) as u32, shift), smooth((z & mask) as u32, shift));
    let a = lerp(c[0], c[1], fx, shift);
    let b = lerp(c[2], c[3], fx, shift);
    // Two scalings by 1 << shift; u64 keeps the 256-voxel octave exact.
    ((u64::from(a) * u64::from((1u32 << shift) - fz) + u64::from(b) * u64::from(fz)) >> (2 * shift)) as u32
}

/// 2D value noise in 0..=255 with smoothstepped bilinear interpolation.
fn noise2(seed: u64, salt: u64, x: i32, z: i32, shift: u32) -> u32 {
    blend2(corners2(seed, salt, [x >> shift, z >> shift]), x, z, shift)
}

/// Trilinear interpolation of a cell's eight corners, indexed `dx | dy << 1 | dz << 2`.
fn trilerp(c: [u32; 8], fx: u32, fy: u32, fz: u32, shift: u32) -> u32 {
    let x00 = lerp(c[0], c[1], fx, shift);
    let x10 = lerp(c[2], c[3], fx, shift);
    let x01 = lerp(c[4], c[5], fx, shift);
    let x11 = lerp(c[6], c[7], fx, shift);
    let y0 = u64::from(lerp(x00, x10, fy, shift));
    let y1 = u64::from(lerp(x01, x11, fy, shift));
    let s = 1u64 << shift;
    ((y0 * (s - u64::from(fz)) + y1 * u64::from(fz)) >> (3 * shift)) as u32
}

/// The lattice values at the corners of the 3D cell `cell`, indexed as `trilerp` takes them.
fn corners3(seed: u64, salt: u64, cell: [i32; 3]) -> [u32; 8] {
    std::array::from_fn(|i| {
        let (dx, dy, dz) = ((i & 1) as i32, (i >> 1 & 1) as i32, (i >> 2) as i32);
        lattice(seed, salt, cell[0] + dx, cell[1] + dy, cell[2] + dz)
    })
}

/// A cell's corners interpolated at `v`.
fn blend3(c: [u32; 8], v: VoxelPos, shift: u32) -> u32 {
    let mask = (1 << shift) - 1;
    trilerp(c, (v.x & mask) as u32, (v.y & mask) as u32, (v.z & mask) as u32, shift)
}

fn noise3(seed: u64, salt: u64, v: VoxelPos, shift: u32) -> u32 {
    blend3(corners3(seed, salt, [v.x >> shift, v.y >> shift, v.z >> shift]), v, shift)
}

/// One noise field's lattice over a chunk, so the chunk path hashes each lattice point once. Its values lie in a
/// generator's buffer.
struct Lattice<'a> {
    salt: u64,
    shift: u32,
    origin: [i32; 3],
    points: usize,
    values: &'a mut [u32],
}

impl<'a> Lattice<'a> {
    /// A chunk spans at most EDGE >> shift + 1 cells (unaligned), so this many points per axis.
    const fn points(shift: u32) -> usize {
        (EDGE >> shift) + 2
    }

    /// The values the lattice of a field with this cell size holds.
    const fn len(shift: u32) -> usize {
        Self::points(shift).pow(3)
    }

    /// The field's lattice in `values`, which hold nothing of it until it is filled.
    fn over(values: &'a mut [u32], salt: u64, shift: u32) -> Self {
        Self { salt, shift, origin: [0; 3], points: Self::points(shift), values }
    }

    fn fill(&mut self, seed: u64, chunk: ChunkPos) {
        let min = chunk.voxel(0);
        self.origin = [min.x >> self.shift, min.y >> self.shift, min.z >> self.shift];
        let n = self.points;
        for k in 0..n {
            for j in 0..n {
                for i in 0..n {
                    let [ox, oy, oz] = self.origin;
                    self.values[i + n * (j + n * k)] =
                        lattice(seed, self.salt, ox + i as i32, oy + j as i32, oz + k as i32);
                }
            }
        }
    }

    fn sample(&self, v: VoxelPos) -> u32 {
        let mask = (1 << self.shift) - 1;
        let i = ((v.x >> self.shift) - self.origin[0]) as usize;
        let j = ((v.y >> self.shift) - self.origin[1]) as usize;
        let k = ((v.z >> self.shift) - self.origin[2]) as usize;
        let n = self.points;
        let mut c = [0u32; 8];
        for (corner, value) in c.iter_mut().enumerate() {
            let (dx, dy, dz) = (corner & 1, corner >> 1 & 1, corner >> 2);
            *value = self.values[(i + dx) + n * ((j + dy) + n * (k + dz))];
        }
        trilerp(c, (v.x & mask) as u32, (v.y & mask) as u32, (v.z & mask) as u32, self.shift)
    }
}

/// Fails where a faceted world asks this generator for its ground. That world's ground is its map's, and what the
/// noise answers instead is ground that no peer holds, which looks like any other: so this is checked in every build.
#[track_caller]
fn refuse_faceted(worldgen: &MorkWorldgen) {
    assert!(!worldgen.is_faceted(), "a faceted world's ground is its map's, not this generator's noise");
}

/// Ground height in voxels: broad rolling land, hills, bumps, and mountains where a slow field
/// passes a threshold.
pub fn surface_height(worldgen: &MorkWorldgen, seed: u64, x: i32, z: i32) -> i32 {
    refuse_faceted(worldgen);
    surface_of(|salt, shift| noise2(seed, salt, x, z, shift))
}

/// The ground height a column's octaves of noise make, each asked of `noise` by its salt and cell size.
fn surface_of(mut noise: impl FnMut(u64, u32) -> u32) -> i32 {
    let broad = noise(SALT_BROAD, 7) as i32 - 128;
    let hills = noise(SALT_HILLS, 5) as i32 - 128;
    let bumps = noise(SALT_BUMPS, 3) as i32 - 128;
    let mountain = (noise(SALT_MOUNTAIN, 8) as i32 - 150).max(0);
    broad * 3 / 4 + hills / 4 + bumps / 16 + mountain * 3
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Building {
    pub min_x: i32,
    pub min_z: i32,
    /// Exclusive.
    pub max_x: i32,
    pub max_z: i32,
    pub base: i32,
    /// The roof slab's y.
    pub roof: i32,
    pub storeys: i32,
    /// The highest y the building puts anything at: the roof, and the wall that rises behind its hatch.
    pub top: i32,
    wall: MorkBlockId,
    plot_hash: u64,
}

impl Building {
    pub fn contains_column(&self, x: i32, z: i32) -> bool {
        (self.min_x..self.max_x).contains(&x) && (self.min_z..self.max_z).contains(&z)
    }

    /// Whether the column is in the shaft's hatch, the corner away from the door.
    fn in_hatch(&self, x: i32, z: i32) -> bool {
        (self.max_x - 3..self.max_x - 1).contains(&x) && (self.max_z - 3..self.max_z - 1).contains(&z)
    }

    /// The shaft's ladder runs up the hatch's row along the wall at `max_z - 1`.
    fn on_ladder_row(&self, z: i32) -> bool {
        z == self.max_z - 2
    }

    /// Whether the column is in the wall that rises behind the hatch: the hatch's width of the `max_z` wall and the
    /// `max_x` wall's length beside the hatch, so that a climber walking off the roof's hatch meets a wall.
    fn in_roof_wall(&self, x: i32, z: i32) -> bool {
        x >= self.max_x - 3 && z >= self.max_z - 3 && (x == self.max_x - 1 || z == self.max_z - 1)
    }

    /// The block this building puts at `v`, or `None` where it leaves the terrain alone. Assumes
    /// `v` is inside the footprint.
    fn block(&self, worldgen: &MorkWorldgen, seed: u64, v: VoxelPos) -> Option<MorkBlockId> {
        let &MorkWorldgen {
            slab, ladder, window, lamp, shape: MorkShape { storey, foundation, door_height, .. }, ..
        } = worldgen;
        if v.y < self.base - foundation || v.y > self.top {
            return None;
        }
        if v.y > self.roof {
            return self.in_roof_wall(v.x, v.z).then_some(self.wall);
        }
        let ry = v.y - self.base;
        if ry > 0 && self.in_hatch(v.x, v.z) {
            return Some(if self.on_ladder_row(v.z) { ladder } else { AIR });
        }
        if ry < 0 || ry % storey == 0 {
            return Some(slab);
        }
        let on_x = v.x == self.min_x || v.x == self.max_x - 1;
        let on_z = v.z == self.min_z || v.z == self.max_z - 1;
        let in_storey = ry % storey;
        if on_x || on_z {
            if on_x && on_z {
                return Some(self.wall);
            }
            let along = if on_x { v.z - self.min_z } else { v.x - self.min_x };
            let mid_x = (self.min_x + self.max_x) / 2;
            if v.z == self.min_z && (1..=door_height).contains(&ry) && (mid_x - 1..=mid_x).contains(&v.x) {
                return Some(AIR);
            }
            if (3..=5).contains(&in_storey) && along % 4 != 0 && along % 4 != 3 {
                return Some(window);
            }
            return Some(self.wall);
        }
        let centre = (v.x == (self.min_x + self.max_x) / 2) && (v.z == (self.min_z + self.max_z) / 2);
        if centre && in_storey == storey - 1 && mix(seed, SALT_LAMP, self.plot_hash as i32, ry / storey, 0) & 1 == 0 {
            return Some(lamp);
        }
        Some(AIR)
    }
}

/// The building on plot (`px`, `pz`), if any: about half the plots have one, a quarter of those a
/// tower.
pub fn plot_building(worldgen: &MorkWorldgen, seed: u64, px: i32, pz: i32) -> Option<Building> {
    refuse_faceted(worldgen);
    let &MorkWorldgen { walls, wall_kinds, shape: MorkShape { plot_margin, storey, roof_wall_rise, .. }, .. } =
        worldgen;
    let h = mix(seed, SALT_PLOT, px, 0, pz);
    if h % 100 >= 50 {
        return None;
    }
    let plot = 1 << PLOT_SHIFT;
    let width = 12 + ((h >> 8) % 28) as i32;
    let depth = 12 + ((h >> 16) % 28) as i32;
    let storeys = if (h >> 24).is_multiple_of(4) { 10 + ((h >> 28) % 21) as i32 } else { 1 + ((h >> 28) % 4) as i32 };
    let min_x = (px << PLOT_SHIFT) + plot_margin + ((h >> 36) % (plot - 2 * plot_margin - width) as u64) as i32;
    let min_z = (pz << PLOT_SHIFT) + plot_margin + ((h >> 46) % (plot - 2 * plot_margin - depth) as u64) as i32;
    let base = surface_height(worldgen, seed, min_x + width / 2, min_z + depth / 2);
    let roof = base + storeys * storey;
    Some(Building {
        min_x,
        min_z,
        max_x: min_x + width,
        max_z: min_z + depth,
        base,
        roof,
        top: roof + roof_wall_rise,
        storeys,
        wall: walls[((h >> 56) % u64::from(wall_kinds)) as usize],
        plot_hash: h,
    })
}

pub fn building_at(worldgen: &MorkWorldgen, seed: u64, x: i32, z: i32) -> Option<Building> {
    refuse_faceted(worldgen);
    plot_building(worldgen, seed, x >> PLOT_SHIFT, z >> PLOT_SHIFT).filter(|b| b.contains_column(x, z))
}

/// Whether open-land terrain at height `y` is solid before caves, given column `surface`,
/// overhang `band` (`1..=64`), and lazy 3D overhang noise in `0..=255`. Shared between chunk
/// generation and `PointReader::ground_height` so both agree on the open-land surface.
#[inline]
pub(super) fn open_land_solid(y: i32, surface: i32, band: i32, overhang: impl FnOnce() -> u32) -> bool {
    if y > surface + band {
        false
    } else if y < surface - band {
        true
    } else {
        #[allow(clippy::cast_possible_wrap, reason = "noise output is in 0..=255")]
        let noise = overhang() as i32;
        4 * (surface - y) + noise - 128 > 0
    }
}

/// Terrain without buildings, given the column's surface height and the voxel's 3D noise fields
/// (evaluated only where needed, so the chunk path and the voxel path agree).
fn terrain(
    worldgen: &MorkWorldgen,
    v: VoxelPos,
    surface: i32,
    overhang: impl FnOnce() -> u32,
    caves: impl FnOnce() -> (u32, u32, u32),
) -> MorkBlockId {
    let &MorkWorldgen {
        surface: top,
        subsoil,
        rock,
        shape: MorkShape { subsoil_depth, cave_skin, overhang: band, .. },
        ..
    } = worldgen;
    if !open_land_solid(v.y, surface, band, overhang) {
        return AIR;
    }
    if v.y < surface - cave_skin {
        let (a, b, cavern) = caves();
        if ((a as i32 - 128).abs() < 10 && (b as i32 - 128).abs() < 10) || cavern > 200 {
            return AIR;
        }
    }
    let depth = surface - v.y;
    if depth < 1 {
        top
    } else if depth <= subsoil_depth {
        subsoil
    } else {
        rock
    }
}

/// The generated block at `v`: the definition every other path must agree with.
pub fn block_at(worldgen: &MorkWorldgen, seed: u64, v: VoxelPos) -> MorkBlockId {
    refuse_faceted(worldgen);
    if worldgen.stepped.fills(v) {
        return worldgen.slab;
    }
    if let Some(block) = building_at(worldgen, seed, v.x, v.z).and_then(|b| b.block(worldgen, seed, v)) {
        return block;
    }
    terrain(
        worldgen,
        v,
        surface_height(worldgen, seed, v.x, v.z),
        || noise3(seed, SALT_OVERHANG, v, OVERHANG_SHIFT),
        || {
            (
                noise3(seed, SALT_TUNNEL_A, v, TUNNEL_SHIFT),
                noise3(seed, SALT_TUNNEL_B, v, TUNNEL_SHIFT),
                noise3(seed, SALT_CAVERN, v, CAVERN_SHIFT),
            )
        },
    )
}

/// The highest y the seed's world can generate at in column (`x`, `z`).
fn column_bound(worldgen: &MorkWorldgen, surface: i32, building: Option<Building>) -> i32 {
    let ground = surface + worldgen.shape.overhang;
    building.map_or(ground, |b| b.top.max(ground))
}

mod reader;
pub use reader::PointReader;

/// Reusable state for generating chunks: the noise lattices and the per-column fields. A worker
/// owns one, made before the core freezes, so generating allocates nothing.
pub struct Generator<S: Store = Heap> {
    overhang: S::Buf<u32>,
    tunnel_a: S::Buf<u32>,
    tunnel_b: S::Buf<u32>,
    cavern: S::Buf<u32>,
    columns: Columns,
}

impl Default for Generator {
    fn default() -> Self {
        Self::new()
    }
}

impl Generator {
    pub fn new() -> Self {
        Self::made_in(&Heap).expect("the heap makes any buffer")
    }

    /// The bytes a generator holds on the heap, its lattices, besides the `size_of` of the struct.
    pub const fn heap_bytes() -> usize {
        (Lattice::len(OVERHANG_SHIFT) + 2 * Lattice::len(TUNNEL_SHIFT) + Lattice::len(CAVERN_SHIFT)) * size_of::<u32>()
    }
}

impl<S: Store> Generator<S> {
    pub fn made_in(store: &S) -> Result<Self, Full> {
        Ok(Self {
            overhang: store.buf(Lattice::len(OVERHANG_SHIFT), 0)?,
            tunnel_a: store.buf(Lattice::len(TUNNEL_SHIFT), 0)?,
            tunnel_b: store.buf(Lattice::len(TUNNEL_SHIFT), 0)?,
            cavern: store.buf(Lattice::len(CAVERN_SHIFT), 0)?,
            columns: Columns { filled: None, surface: [0; AREA], bound: [0; AREA], building: [None; AREA] },
        })
    }

    fn work(&mut self) -> Work<'_> {
        Work {
            overhang: Lattice::over(&mut self.overhang, SALT_OVERHANG, OVERHANG_SHIFT),
            tunnel_a: Lattice::over(&mut self.tunnel_a, SALT_TUNNEL_A, TUNNEL_SHIFT),
            tunnel_b: Lattice::over(&mut self.tunnel_b, SALT_TUNNEL_B, TUNNEL_SHIFT),
            cavern: Lattice::over(&mut self.cavern, SALT_CAVERN, CAVERN_SHIFT),
            columns: &mut self.columns,
        }
    }

    /// Writes the terrain seed's chunk `pos` into `out`.
    pub fn generate_chunk(&mut self, worldgen: &MorkWorldgen, seed: u64, pos: ChunkPos, out: &mut Blocks) {
        self.work().generate_chunk(worldgen, seed, pos, out);
    }

    /// The topmost generated opaque voxel of every voxel column of chunk column (`cx`, `cz`),
    /// where the seed's sky light starts (D-DN5S2O3ILYK6OQWP): its chunks are generated from the
    /// highest bound down until every column has met one. `scratch` is overwritten.
    pub fn column_tops(
        &mut self,
        worldgen: &MorkWorldgen,
        seed: u64,
        cx: i32,
        cz: i32,
        table: &MorkBlockTable,
        scratch: &mut Blocks,
    ) -> ColumnTops {
        self.work().column_tops(worldgen, seed, cx, cz, table, scratch)
    }
}

/// The per-column fields of a chunk column, cached for the last column filled so vertical sweeps
/// (`column_tops`, multi-layer generation) do not recompute surface heights and building plots per chunk.
struct Columns {
    filled: Option<(u64, i32, i32, MorkWorldgen)>,
    surface: [i32; AREA],
    bound: [i32; AREA],
    building: [Option<Building>; AREA],
}

impl Columns {
    /// Fills the per-column fields for the chunk column (`cx`, `cz`); plots are looked up once each.
    fn fill(&mut self, worldgen: &MorkWorldgen, seed: u64, cx: i32, cz: i32) {
        // Here, where generating a chunk and finding a column's tops meet.
        refuse_faceted(worldgen);
        let key = (seed, cx, cz, *worldgen);
        if self.filled == Some(key) {
            return;
        }
        self.filled = Some(key);
        let (x0, z0) = (cx << SHIFT, cz << SHIFT);
        let mut plots: [(i32, i32, Option<Building>); 4] = [(i32::MIN, i32::MIN, None); 4];
        for z in 0..EDGE {
            for x in 0..EDGE {
                let (wx, wz) = (x0 + x as i32, z0 + z as i32);
                let plot = (wx >> PLOT_SHIFT, wz >> PLOT_SHIFT);
                // A chunk is narrower than a plot, so it touches at most four plots.
                let slot = (((plot.0 - (x0 >> PLOT_SHIFT)) & 1) | ((plot.1 - (z0 >> PLOT_SHIFT)) & 1) << 1) as usize;
                if (plots[slot].0, plots[slot].1) != plot {
                    plots[slot] = (plot.0, plot.1, plot_building(worldgen, seed, plot.0, plot.1));
                }
                let building = plots[slot].2.filter(|b| b.contains_column(wx, wz));
                let surface = surface_height(worldgen, seed, wx, wz);
                let c = column_index(x, z);
                self.surface[c] = surface;
                self.building[c] = building;
                self.bound[c] = column_bound(worldgen, surface, building);
            }
        }
        // Stepped ground may reach over all the seed generates.
        if worldgen.stepped.is_laid() {
            for z in 0..EDGE {
                for x in 0..EDGE {
                    let top = worldgen.stepped.top(x0 + x as i32, z0 + z as i32).unwrap_or(MIN_Y);
                    let bound = &mut self.bound[column_index(x, z)];
                    *bound = top.max(*bound);
                }
            }
        }
    }
}

/// A generator at work, its buffers borrowed. What generates is written against this and not against the generator,
/// whose store is a type parameter: a generic body is compiled in the crate that names the store, away from the
/// functions it calls for every voxel, and made the server's chunks a third dearer.
struct Work<'a> {
    overhang: Lattice<'a>,
    tunnel_a: Lattice<'a>,
    tunnel_b: Lattice<'a>,
    cavern: Lattice<'a>,
    columns: &'a mut Columns,
}

impl Work<'_> {
    fn generate_chunk(&mut self, worldgen: &MorkWorldgen, seed: u64, pos: ChunkPos, out: &mut Blocks) {
        self.columns.fill(worldgen, seed, pos.x, pos.z);
        let y0 = pos.voxel(0).y;
        if self.columns.bound.iter().all(|&b| b < y0) {
            out.fill(Voxel::default());
            return;
        }
        self.overhang.fill(seed, pos);
        let max_surface = self.columns.surface.iter().copied().max().unwrap_or(0);
        let caves = y0 < max_surface - worldgen.shape.cave_skin;
        if caves {
            self.tunnel_a.fill(seed, pos);
            self.tunnel_b.fill(seed, pos);
            self.cavern.fill(seed, pos);
        }
        for y in 0..EDGE {
            for z in 0..EDGE {
                for x in 0..EDGE {
                    let v = pos.voxel(local_index(x, y, z));
                    let c = column_index(x, z);
                    let block =
                        self.columns.building[c].and_then(|b| b.block(worldgen, seed, v)).unwrap_or_else(|| {
                            terrain(
                                worldgen,
                                v,
                                self.columns.surface[c],
                                || self.overhang.sample(v),
                                || (self.tunnel_a.sample(v), self.tunnel_b.sample(v), self.cavern.sample(v)),
                            )
                        });
                    out[local_index(x, y, z)] = Voxel::bare(block).expect("worldgen places the palette's blocks");
                }
            }
        }
        if worldgen.stepped.is_laid() {
            worldgen.stepped.lay_over(worldgen.slab, pos, out);
        }
    }

    fn column_tops(
        &mut self,
        worldgen: &MorkWorldgen,
        seed: u64,
        cx: i32,
        cz: i32,
        table: &MorkBlockTable,
        scratch: &mut Blocks,
    ) -> ColumnTops {
        self.columns.fill(worldgen, seed, cx, cz);
        let highest = self.columns.bound.iter().copied().max().unwrap_or(MIN_Y).min(MAX_Y - 1);
        let mut tops = [NO_TOP; AREA];
        let mut open = AREA;
        let mut pos = ChunkPos::new(cx, highest >> SHIFT, cz);
        while open > 0 && pos.in_world() {
            self.generate_chunk(worldgen, seed, pos, scratch);
            for (c, top) in tops.iter_mut().enumerate().filter(|(_, top)| **top == NO_TOP) {
                if let Some(y) = (0..EDGE).rev().find(|&y| table.opaque(scratch[c | y << (2 * SHIFT)].block())) {
                    *top = pos.voxel(0).y + y as i32;
                    open -= 1;
                }
            }
            pos.y -= 1;
        }
        tops
    }
}

/// The topmost generated voxel of one voxel column whose block `is` holds, found voxel by voxel, or
/// `NO_TOP` where there is none: for the opaque blocks, the definition `column_tops` must agree with.
pub fn column_top(worldgen: &MorkWorldgen, seed: u64, x: i32, z: i32, is: impl Fn(MorkBlockId) -> bool) -> i32 {
    refuse_faceted(worldgen);
    let building = building_at(worldgen, seed, x, z);
    let stepped = worldgen.stepped.top(x, z).unwrap_or(MIN_Y);
    let highest = column_bound(worldgen, surface_height(worldgen, seed, x, z), building).max(stepped).min(MAX_Y - 1);
    (MIN_Y..=highest).rev().find(|&y| is(block_at(worldgen, seed, VoxelPos::new(x, y, z)))).unwrap_or(NO_TOP)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::tests_support::test_shared;
    use crate::world::chunk::air;
    use crate::world::hash::{OFFSET_BASIS, fnv1a_step};

    fn chunk(worldgen: &MorkWorldgen, seed: u64, pos: ChunkPos) -> Box<Blocks> {
        let mut out = air();
        Generator::new().generate_chunk(worldgen, seed, pos, &mut out);
        out
    }

    #[test]
    fn chunk_path_matches_voxel_path() {
        let worldgen = test_shared().worldgen();
        let seed = 11;
        for pos in [ChunkPos::new(0, 0, 0), ChunkPos::new(-1, -1, 2), ChunkPos::new(3, -2, -5)] {
            let blocks = chunk(&worldgen, seed, pos);
            for (i, &voxel) in blocks.iter().enumerate() {
                let by_voxel = Voxel::bare(block_at(&worldgen, seed, pos.voxel(i)));
                assert_eq!(Some(voxel), by_voxel, "at {:?}", pos.voxel(i));
            }
        }
    }

    #[test]
    fn generator_column_cache_invalidates_across_column_seed_and_worldgen() {
        let plain = test_shared().worldgen();
        // Stepped ground placed above the seed's terrain bound so a stale `bound` skips laying it.
        let stepped = MorkWorldgen {
            stepped: MorkSteppedGround {
                x: 0,
                z: 0,
                reach: 16,
                floor: 191,
                tile: 4,
                flat_x: 0,
                flat_z: 0,
                flat_reach: 0,
            },
            ..plain
        };
        let cy = surface_height(&plain, 5, 0, 0) >> SHIFT;
        let high = ChunkPos::new(0, 12, 0);
        let mut reused = Generator::new();
        let mut actual = air();
        let mut expected = air();
        let mut prev = air();
        for (label, worldgen, seed, pos, must_alter) in [
            ("initial", &plain, 5, ChunkPos::new(0, cy - 1, 0), false),
            ("same column cache hit", &plain, 5, ChunkPos::new(0, cy, 0), false),
            ("change cx", &plain, 5, ChunkPos::new(1, cy, 0), true),
            ("change cz", &plain, 5, ChunkPos::new(1, cy, 1), true),
            ("change seed", &plain, 9, ChunkPos::new(1, cy, 1), true),
            ("prime above plain bound", &plain, 9, high, false),
            ("change worldgen to stepped", &stepped, 9, high, true),
            ("change worldgen back to plain", &plain, 9, high, true),
        ] {
            reused.generate_chunk(worldgen, seed, pos, &mut actual);
            Generator::new().generate_chunk(worldgen, seed, pos, &mut expected);
            if must_alter {
                assert_ne!(expected, prev, "{label}: chunk {pos:?} did not change");
            }
            assert_eq!(actual, expected, "{label}: seed {seed} at {pos:?}");
            std::mem::swap(&mut prev, &mut expected);
        }
    }

    #[test]
    fn stepped_ground_fills_its_squares_in_either_path_and_keeps_its_flat_one() {
        let plain = test_shared().worldgen();
        // A floor on a chunk's edge, far over the seed's ground, so that its raised squares are in the chunk above.
        let stepped =
            MorkSteppedGround { x: 0, z: 0, reach: 12, floor: 191, tile: 4, flat_x: 2, flat_z: 2, flat_reach: 3 };
        let worldgen = MorkWorldgen { stepped, ..plain };
        let (mut low, mut high) = (0, 0);
        let mut reader = PointReader::new(worldgen, 11);
        for pos in [ChunkPos::new(0, 11, 0), ChunkPos::new(0, 12, 0), ChunkPos::new(-1, 12, -1)] {
            for (i, &voxel) in chunk(&worldgen, 11, pos).iter().enumerate() {
                let v = pos.voxel(i);
                assert_eq!(Some(voxel), Voxel::bare(block_at(&worldgen, 11, v)), "at {v:?}");
                assert_eq!(voxel.block(), reader.block(v), "at {v:?}");
                let Some(top) = stepped.top(v.x, v.z) else { continue };
                assert_eq!(voxel.block() == worldgen.slab, (191..=top).contains(&v.y), "at {v:?}");
                if v.y == 192 {
                    (low, high) = (low + i32::from(top == 191), high + i32::from(top == 192));
                }
            }
        }
        assert!(low > 0 && high > 0, "both steps are laid: {low} low, {high} raised");
        assert_eq!((stepped.top(0, 0), stepped.top(4, 4), stepped.top(12, 0)), (Some(191), Some(191), None));
    }

    #[test]
    fn column_tops_match_the_voxel_scan() {
        let (table, worldgen) = (test_shared().table(), test_shared().worldgen());
        let seed = 5;
        let mut scratch = air();
        // A plain column, and one under the first plot's building.
        let building = plot_building(&worldgen, seed, 0, 0).expect("plot 0 0 has a building with seed 5");
        for (cx, cz) in [(1, -2), (building.min_x >> SHIFT, building.min_z >> SHIFT)] {
            let tops = Generator::new().column_tops(&worldgen, seed, cx, cz, &table, &mut scratch);
            for z in (0..EDGE).step_by(3) {
                for x in (0..EDGE).step_by(3) {
                    let (wx, wz) = ((cx << SHIFT) + x as i32, (cz << SHIFT) + z as i32);
                    assert_eq!(
                        tops[column_index(x, z)],
                        column_top(&worldgen, seed, wx, wz, |block| table.opaque(block)),
                        "at {wx} {wz}"
                    );
                }
            }
        }
    }

    /// The first building of some seed's plots that `wanted` accepts.
    fn find_building(worldgen: &MorkWorldgen, wanted: impl Fn(&Building) -> bool) -> (u64, Building) {
        (1..200)
            .flat_map(|seed| (-2..2).flat_map(move |pz| (-2..2).map(move |px| (seed, px, pz))))
            .find_map(|(seed, px, pz)| plot_building(worldgen, seed, px, pz).filter(&wanted).map(|b| (seed, b)))
            .expect("some seed has such a building")
    }

    /// Every voxel of the shaft's column pair, from the foundation to the top, by what the building makes of it.
    #[test]
    fn a_shaft_runs_the_height_of_a_one_storey_building_and_of_a_tower() {
        let worldgen = test_shared().worldgen();
        let storey = worldgen.shape.storey;
        for wanted in [|b: &Building| b.storeys == 1, |b: &Building| b.storeys >= 10] {
            let (seed, b) = find_building(&worldgen, wanted);
            let at = |x, y, z| block_at(&worldgen, seed, VoxelPos::new(x, y, z));
            let (hatch_x, ladder_z, wall_z) = (b.max_x - 3..b.max_x - 1, b.max_z - 2, b.max_z - 1);
            // The ladder is one unbroken run of the +z facing, from the first voxel above the ground slab to the roof.
            for (y, x) in (b.base + 1..=b.roof).flat_map(|y| hatch_x.clone().map(move |x| (y, x))) {
                assert_eq!(at(x, y, ladder_z), worldgen.ladder, "ladder at {x} {y}");
                assert_eq!(at(x, y, b.max_z - 3), AIR, "hatch at {x} {y}");
            }
            assert_ne!(at(b.max_x - 3, b.base + 1 - 1, ladder_z), worldgen.ladder, "none in the ground slab");
            for x in b.min_x + 1..b.max_x - 1 {
                for z in b.min_z + 1..b.max_z - 1 {
                    let hatch = hatch_x.contains(&x) && (b.max_z - 3..b.max_z - 1).contains(&z);
                    for floor in 0..=b.storeys {
                        let slab = at(x, b.base + floor * storey, z);
                        let whole = floor == 0 || !hatch;
                        assert_eq!(slab == worldgen.slab, whole, "slab of storey {floor} at {x} {z}");
                    }
                }
            }
            // The wall rises 1 m behind the roof's hatch and nowhere else.
            assert_eq!(b.top, b.roof + worldgen.shape.roof_wall_rise);
            for y in b.roof + 1..=b.top {
                for x in hatch_x.start..b.max_x {
                    assert_eq!(at(x, y, wall_z), b.wall, "wall at {x} {y}");
                }
                for z in b.max_z - 3..b.max_z {
                    assert_eq!(at(b.max_x - 1, y, z), b.wall, "side wall at {z} {y}");
                }
                assert_ne!(at(b.min_x, y, b.min_z), b.wall, "the far corner stays low");
            }
            assert_ne!(at(b.max_x - 1, b.top + 1, wall_z), b.wall, "the wall stops at the top");
        }
    }

    /// What the building makes of the columns of its shaft's corner, by every path: a raised wall's column tops at
    /// `Building::top` and a hatch column at the ground slab, in the voxel scan and in the chunks a column-top search
    /// reads, and the chunks agree with the voxel path at the roof wall's lowest and highest voxels.
    fn assert_shaft_corner_agrees(worldgen: &MorkWorldgen, seed: u64, b: &Building) {
        let table = test_shared().table();
        let edge = EDGE as i32;
        let columns: Vec<_> =
            (b.max_x - 3..b.max_x).flat_map(|x| (b.max_z - 3..b.max_z).map(move |z| (x, z))).collect();
        let mut scratch = air();
        let mut generator = Generator::new();
        for (cx, cz) in
            columns.iter().map(|&(x, z)| (x >> SHIFT, z >> SHIFT)).collect::<std::collections::BTreeSet<_>>()
        {
            let tops = generator.column_tops(worldgen, seed, cx, cz, &table, &mut scratch);
            for &(x, z) in columns.iter().filter(|&&(x, z)| (x >> SHIFT, z >> SHIFT) == (cx, cz)) {
                let expected = if b.in_roof_wall(x, z) { b.top } else { b.base };
                let scan = column_top(worldgen, seed, x, z, |block| table.opaque(block));
                let chunks = tops[column_index((x & (edge - 1)) as usize, (z & (edge - 1)) as usize)];
                assert_eq!((scan, chunks), (expected, expected), "column tops at {x} {z}");
            }
        }
        for pos in [b.roof + 1, b.top].map(|y| VoxelPos::new(b.max_x - 1, y, b.max_z - 1).chunk()) {
            let blocks = chunk(worldgen, seed, pos);
            for (i, &voxel) in blocks.iter().enumerate() {
                assert_eq!(Some(voxel), Voxel::bare(block_at(worldgen, seed, pos.voxel(i))), "at {:?}", pos.voxel(i));
            }
        }
    }

    /// A building tall enough that terrain never reaches its roof wall, so that its tops are the building's, and
    /// that `wanted` accepts.
    fn find_tall_building(worldgen: &MorkWorldgen, wanted: impl Fn(&Building) -> bool) -> (u64, Building) {
        let reach = worldgen.shape.overhang;
        (1..400)
            .flat_map(|seed| (-2..2).flat_map(move |pz| (-2..2).map(move |px| (seed, px, pz))))
            .find_map(|(seed, px, pz)| {
                let b = plot_building(worldgen, seed, px, pz)?;
                let clear = (b.max_x - 3..b.max_x)
                    .flat_map(|x| (b.max_z - 3..b.max_z).map(move |z| (x, z)))
                    .all(|(x, z)| surface_height(worldgen, seed, x, z) + reach < b.roof);
                (clear && wanted(&b)).then_some((seed, b))
            })
            .expect("some seed has such a tall building")
    }

    #[test]
    fn a_raised_roof_wall_agrees_across_an_x_chunk_edge() {
        let worldgen = test_shared().worldgen();
        let (seed, b) = find_tall_building(&worldgen, |b| (b.max_x - 3) >> SHIFT != (b.max_x - 1) >> SHIFT);
        assert_shaft_corner_agrees(&worldgen, seed, &b);
    }

    #[test]
    fn a_raised_roof_wall_agrees_across_a_z_chunk_edge() {
        let worldgen = test_shared().worldgen();
        let (seed, b) = find_tall_building(&worldgen, |b| (b.max_z - 3) >> SHIFT != (b.max_z - 1) >> SHIFT);
        assert_shaft_corner_agrees(&worldgen, seed, &b);
    }

    /// The roof's slab is the top voxel of its chunk, so the wall that rises 1 m behind its hatch is wholly in the
    /// chunk above, which a bound at the roof would leave unread.
    #[test]
    fn a_raised_roof_wall_agrees_when_the_roof_is_under_a_chunk_edge() {
        let worldgen = test_shared().worldgen();
        let (seed, b) = find_tall_building(&worldgen, |b| (b.roof + 1) % EDGE as i32 == 0);
        assert_ne!(b.roof >> SHIFT, b.top >> SHIFT);
        assert_shaft_corner_agrees(&worldgen, seed, &b);
    }

    /// Every way this generator answers for ground, asked of a faceted world. The check is in every build, since what
    /// the noise would answer there is ground that looks like any other; `--release` shows it is no debug assertion.
    #[test]
    fn every_way_of_asking_refuses_a_faceted_world() {
        let world = test_shared();
        let (table, worldgen) = (world.table(), MorkWorldgen { faceted: 1, ..world.worldgen() });
        let origin = VoxelPos::new(0, 0, 0);
        let refused = |entry: &str, ask: &dyn Fn()| {
            let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(ask))
                .expect_err(&format!("{entry} answered for a faceted world"));
            let why = panic.downcast_ref::<&str>().copied().expect("a fixed message");
            assert!(why.contains("a faceted world's ground is its map's"), "{entry}: {why}");
        };
        refused("generate_chunk", &|| {
            Generator::new().generate_chunk(&worldgen, 5, origin.chunk(), &mut air());
        });
        refused("column_tops", &|| {
            Generator::new().column_tops(&worldgen, 5, 0, 0, &table, &mut air());
        });
        refused("PointReader::ground_height", &|| {
            PointReader::new(worldgen, 5).ground_height(0, 0);
        });
        refused("PointReader::block", &|| {
            PointReader::new(worldgen, 5).block(origin);
        });
        refused("plot_building", &|| {
            plot_building(&worldgen, 5, 0, 0);
        });
        refused("building_at", &|| {
            building_at(&worldgen, 5, 0, 0);
        });
        refused("block_at", &|| {
            block_at(&worldgen, 5, origin);
        });
        refused("column_top", &|| {
            column_top(&worldgen, 5, 0, 0, |block| table.solid(block));
        });
        refused("surface_height", &|| {
            surface_height(&worldgen, 5, 0, 0);
        });
    }

    /// Boxes of 64 voxels a side, one around the door of the first plot's building and one around the top of its
    /// shaft, span terrain, caves and the building, and each hashes to one pinned value on every platform and
    /// build: the contract of D-276Z5EFVMZJ73CIW. It hashes each block's name, never its number
    /// (D-KXNRJ3JUHPPXMNEZ), so that a block added to content, which renumbers those after it, leaves the pin where
    /// it is while worldgen places the same blocks.
    #[test]
    fn worldgen_is_pinned_across_builds() {
        const SIDE: i32 = 64;
        let seed = 5;
        let world_content = test_shared();
        let worldgen = world_content.worldgen();
        let building = plot_building(&worldgen, seed, 0, 0).expect("plot 0 0 has a building with seed 5");
        let digest = |centre: VoxelPos| {
            // The box's low corner is on chunk edges, less than a chunk from the centre.
            let base = VoxelPos::new(centre.x - SIDE / 2, centre.y - SIDE / 2, centre.z - SIDE / 2).chunk().voxel(0);
            let mut generator = Generator::new();
            let mut out = air();
            let mut world = vec![AIR; (SIDE * SIDE * SIDE) as usize];
            let n = SIDE / EDGE as i32;
            for cz in 0..n {
                for cy in 0..n {
                    for cx in 0..n {
                        let pos = VoxelPos::new(
                            base.x + cx * EDGE as i32,
                            base.y + cy * EDGE as i32,
                            base.z + cz * EDGE as i32,
                        )
                        .chunk();
                        generator.generate_chunk(&worldgen, seed, pos, &mut out);
                        for (i, &voxel) in out.iter().enumerate() {
                            let v = pos.voxel(i);
                            let (x, y, z) = (v.x - base.x, v.y - base.y, v.z - base.z);
                            world[(x + SIDE * (z + SIDE * y)) as usize] = voxel.block();
                        }
                    }
                }
            }
            // Each name and a NUL after it, so that no two lists of names run together alike.
            let by_id = world_content.names();
            let bytes = world.iter().flat_map(|&block| by_id[usize::from(block)].bytes().chain([0]));
            bytes.fold(OFFSET_BASIS, fnv1a_step)
        };
        let door = VoxelPos::new((building.min_x + building.max_x) / 2, building.base + 1, building.min_z);
        let shaft_top = VoxelPos::new(building.max_x - 3, building.roof, building.max_z - 3);
        assert_eq!(
            (WORLDGEN_VERSION, digest(door), digest(shaft_top)),
            (9, 6_259_156_171_389_762_760, 1_811_591_351_082_794_606)
        );
    }
}
