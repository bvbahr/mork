//! Integer-only worldgen (D-276Z5EFVMZJ73CIW): rolling terrain with mountains, overhangs from a
//! 3D noise band around the surface, caves, and buildings up to towers.
//!
//! Every block is a function of its world voxel position alone, never of chunk layout.
//! `block_at` is the per-voxel definition; `generate_chunk` is the same arithmetic with each
//! chunk's noise lattices and building plots cached.
//!
//! Only terrain is placed from the terrain seed that clients receive (D-FM5HROUS7T3JWQNK).

use super::block::{AIR, BRICK, BlockId, CONCRETE, DIRT, GLASS, GRASS, LAMP, MorkBlockTable, STONE};
use super::chunk::Blocks;
use super::coords::{AREA, ChunkPos, EDGE, MAX_Y, MIN_Y, SHIFT, VoxelPos, column_index, local_index};
use super::light::{ColumnTops, NO_TOP};

/// Which terrain this code makes from a seed. A server and a client that differ here disagree on
/// every untouched chunk, so the handshake refuses them and a save records it (D-D6P6OYIFXHKOTV7Z).
/// Raise it with every change of the terrain, and so with the value `worldgen_is_pinned_across_builds` pins.
pub const WORLDGEN_VERSION: u32 = 1;

/// Half-height of the band around the surface where 3D noise carves overhangs.
const OVERHANG: i32 = 32;
/// Caves start this far below the surface, so the ground keeps a skin.
const CAVE_SKIN: i32 = 8;
/// Building plots are 128 voxels (64 m) square; at most one building per plot.
const PLOT_SHIFT: u32 = 7;
const PLOT_MARGIN: i32 = 8;
/// One storey is 8 voxels (4 m), slab included.
const STOREY: i32 = 8;
const FOUNDATION: i32 = 6;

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

/// 3D fields and their lattice cell sizes (log2, in voxels).
const OVERHANG_SHIFT: u32 = 4;
const TUNNEL_SHIFT: u32 = 4;
const CAVERN_SHIFT: u32 = 5;

fn mix(seed: u64, salt: u64, x: i32, y: i32, z: i32) -> u64 {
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

/// 2D value noise in 0..=255 with smoothstepped bilinear interpolation.
fn noise2(seed: u64, salt: u64, x: i32, z: i32, shift: u32) -> u32 {
    let mask = (1 << shift) - 1;
    let (cx, cz) = (x >> shift, z >> shift);
    let (fx, fz) = (smooth((x & mask) as u32, shift), smooth((z & mask) as u32, shift));
    let l = |dx, dz| lattice(seed, salt, cx + dx, 0, cz + dz);
    let a = lerp(l(0, 0), l(1, 0), fx, shift);
    let b = lerp(l(0, 1), l(1, 1), fx, shift);
    // Three scalings by 1 << shift; u64 keeps the 256-voxel octave exact.
    ((u64::from(a) * u64::from((1u32 << shift) - fz) + u64::from(b) * u64::from(fz)) >> (2 * shift)) as u32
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

fn noise3(seed: u64, salt: u64, v: VoxelPos, shift: u32) -> u32 {
    let mask = (1 << shift) - 1;
    let (cx, cy, cz) = (v.x >> shift, v.y >> shift, v.z >> shift);
    let mut c = [0u32; 8];
    for (i, corner) in c.iter_mut().enumerate() {
        let (dx, dy, dz) = ((i & 1) as i32, (i >> 1 & 1) as i32, (i >> 2) as i32);
        *corner = lattice(seed, salt, cx + dx, cy + dy, cz + dz);
    }
    trilerp(c, (v.x & mask) as u32, (v.y & mask) as u32, (v.z & mask) as u32, shift)
}

/// One noise field's lattice over a chunk, so the chunk path hashes each lattice point once.
struct LatticeCache {
    salt: u64,
    shift: u32,
    origin: [i32; 3],
    points: usize,
    values: Vec<u32>,
}

impl LatticeCache {
    /// A chunk spans at most EDGE >> shift + 1 cells (unaligned), so this many points per axis.
    const fn points(shift: u32) -> usize {
        (EDGE >> shift) + 2
    }

    /// The bytes the lattice of a field with this cell size holds.
    const fn bytes(shift: u32) -> usize {
        Self::points(shift).pow(3) * size_of::<u32>()
    }

    fn new(salt: u64, shift: u32) -> Self {
        let points = Self::points(shift);
        Self { salt, shift, origin: [0; 3], points, values: vec![0; points * points * points] }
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

/// Ground height in voxels: broad rolling land, hills, bumps, and mountains where a slow field
/// passes a threshold.
pub fn surface_height(seed: u64, x: i32, z: i32) -> i32 {
    let broad = noise2(seed, SALT_BROAD, x, z, 7) as i32 - 128;
    let hills = noise2(seed, SALT_HILLS, x, z, 5) as i32 - 128;
    let bumps = noise2(seed, SALT_BUMPS, x, z, 3) as i32 - 128;
    let mountain = (noise2(seed, SALT_MOUNTAIN, x, z, 8) as i32 - 150).max(0);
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
    wall: BlockId,
    plot_hash: u64,
}

impl Building {
    pub fn contains_column(&self, x: i32, z: i32) -> bool {
        (self.min_x..self.max_x).contains(&x) && (self.min_z..self.max_z).contains(&z)
    }

    pub fn storeys(&self) -> i32 {
        (self.roof - self.base) / STOREY
    }

    /// The block this building puts at `v`, or `None` where it leaves the terrain alone. Assumes
    /// `v` is inside the footprint.
    fn block(&self, seed: u64, v: VoxelPos) -> Option<BlockId> {
        if v.y < self.base - FOUNDATION || v.y > self.roof {
            return None;
        }
        let ry = v.y - self.base;
        if ry < 0 || ry % STOREY == 0 {
            return Some(CONCRETE);
        }
        let on_x = v.x == self.min_x || v.x == self.max_x - 1;
        let on_z = v.z == self.min_z || v.z == self.max_z - 1;
        let in_storey = ry % STOREY;
        if on_x || on_z {
            if on_x && on_z {
                return Some(self.wall);
            }
            let along = if on_x { v.z - self.min_z } else { v.x - self.min_x };
            let mid_x = (self.min_x + self.max_x) / 2;
            if v.z == self.min_z && ry < STOREY && (1..=3).contains(&ry) && (mid_x - 1..=mid_x).contains(&v.x) {
                return Some(AIR);
            }
            if (3..=5).contains(&in_storey) && along % 4 != 0 && along % 4 != 3 {
                return Some(GLASS);
            }
            return Some(self.wall);
        }
        let centre = (v.x == (self.min_x + self.max_x) / 2) && (v.z == (self.min_z + self.max_z) / 2);
        if centre && in_storey == STOREY - 1 && mix(seed, SALT_LAMP, self.plot_hash as i32, ry / STOREY, 0) & 1 == 0 {
            return Some(LAMP);
        }
        Some(AIR)
    }
}

/// The building on plot (`px`, `pz`), if any: about half the plots have one, a quarter of those a
/// tower.
pub fn plot_building(seed: u64, px: i32, pz: i32) -> Option<Building> {
    let h = mix(seed, SALT_PLOT, px, 0, pz);
    if h % 100 >= 50 {
        return None;
    }
    let plot = 1 << PLOT_SHIFT;
    let width = 12 + ((h >> 8) % 28) as i32;
    let depth = 12 + ((h >> 16) % 28) as i32;
    let storeys = if (h >> 24).is_multiple_of(4) { 10 + ((h >> 28) % 21) as i32 } else { 1 + ((h >> 28) % 4) as i32 };
    let min_x = (px << PLOT_SHIFT) + PLOT_MARGIN + ((h >> 36) % (plot - 2 * PLOT_MARGIN - width) as u64) as i32;
    let min_z = (pz << PLOT_SHIFT) + PLOT_MARGIN + ((h >> 46) % (plot - 2 * PLOT_MARGIN - depth) as u64) as i32;
    let base = surface_height(seed, min_x + width / 2, min_z + depth / 2);
    let wall = if (h >> 56) & 1 == 0 { BRICK } else { CONCRETE };
    Some(Building {
        min_x,
        min_z,
        max_x: min_x + width,
        max_z: min_z + depth,
        base,
        roof: base + storeys * STOREY,
        wall,
        plot_hash: h,
    })
}

pub fn building_at(seed: u64, x: i32, z: i32) -> Option<Building> {
    plot_building(seed, x >> PLOT_SHIFT, z >> PLOT_SHIFT).filter(|b| b.contains_column(x, z))
}

/// Terrain without buildings, given the column's surface height and the voxel's 3D noise fields
/// (evaluated only where needed, so the chunk path and the voxel path agree).
fn terrain(
    v: VoxelPos,
    surface: i32,
    overhang: impl FnOnce() -> u32,
    caves: impl FnOnce() -> (u32, u32, u32),
) -> BlockId {
    if v.y > surface + OVERHANG {
        return AIR;
    }
    if v.y >= surface - OVERHANG && 4 * (surface - v.y) + overhang() as i32 - 128 <= 0 {
        return AIR;
    }
    if v.y < surface - CAVE_SKIN {
        let (a, b, cavern) = caves();
        if ((a as i32 - 128).abs() < 10 && (b as i32 - 128).abs() < 10) || cavern > 200 {
            return AIR;
        }
    }
    let depth = surface - v.y;
    if depth < 1 {
        GRASS
    } else if depth < 4 {
        DIRT
    } else {
        STONE
    }
}

/// The generated block at `v`: the definition every other path must agree with.
pub fn block_at(seed: u64, v: VoxelPos) -> BlockId {
    if let Some(block) = building_at(seed, v.x, v.z).and_then(|b| b.block(seed, v)) {
        return block;
    }
    terrain(
        v,
        surface_height(seed, v.x, v.z),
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

/// The highest y anything can generate at in column (`x`, `z`).
fn column_bound(surface: i32, building: Option<Building>) -> i32 {
    building.map_or(surface + OVERHANG, |b| b.roof.max(surface + OVERHANG))
}

/// Reusable state for generating chunks: the noise lattices and the per-column fields. A worker
/// owns one, made before the core freezes, so generating allocates nothing.
pub struct Generator {
    overhang: LatticeCache,
    tunnel_a: LatticeCache,
    tunnel_b: LatticeCache,
    cavern: LatticeCache,
    surface: [i32; AREA],
    bound: [i32; AREA],
    building: [Option<Building>; AREA],
}

impl Default for Generator {
    fn default() -> Self {
        Self::new()
    }
}

impl Generator {
    pub fn new() -> Self {
        Self {
            overhang: LatticeCache::new(SALT_OVERHANG, OVERHANG_SHIFT),
            tunnel_a: LatticeCache::new(SALT_TUNNEL_A, TUNNEL_SHIFT),
            tunnel_b: LatticeCache::new(SALT_TUNNEL_B, TUNNEL_SHIFT),
            cavern: LatticeCache::new(SALT_CAVERN, CAVERN_SHIFT),
            surface: [0; AREA],
            bound: [0; AREA],
            building: [None; AREA],
        }
    }

    /// The bytes a generator holds on the heap, its lattices, besides the `size_of` of the struct.
    pub const fn heap_bytes() -> usize {
        LatticeCache::bytes(OVERHANG_SHIFT) + 2 * LatticeCache::bytes(TUNNEL_SHIFT) + LatticeCache::bytes(CAVERN_SHIFT)
    }

    /// Fills the per-column fields for the chunk column (`cx`, `cz`); plots are looked up once each.
    fn columns(&mut self, seed: u64, cx: i32, cz: i32) {
        let (x0, z0) = (cx << SHIFT, cz << SHIFT);
        let mut plots: [(i32, i32, Option<Building>); 4] = [(i32::MIN, i32::MIN, None); 4];
        for z in 0..EDGE {
            for x in 0..EDGE {
                let (wx, wz) = (x0 + x as i32, z0 + z as i32);
                let plot = (wx >> PLOT_SHIFT, wz >> PLOT_SHIFT);
                // A chunk is narrower than a plot, so it touches at most four plots.
                let slot = (((plot.0 - (x0 >> PLOT_SHIFT)) & 1) | ((plot.1 - (z0 >> PLOT_SHIFT)) & 1) << 1) as usize;
                if (plots[slot].0, plots[slot].1) != plot {
                    plots[slot] = (plot.0, plot.1, plot_building(seed, plot.0, plot.1));
                }
                let building = plots[slot].2.filter(|b| b.contains_column(wx, wz));
                let surface = surface_height(seed, wx, wz);
                let c = column_index(x, z);
                self.surface[c] = surface;
                self.building[c] = building;
                self.bound[c] = column_bound(surface, building);
            }
        }
    }

    /// Writes the terrain seed's chunk `pos` into `out`.
    pub fn generate_chunk(&mut self, seed: u64, pos: ChunkPos, out: &mut Blocks) {
        self.columns(seed, pos.x, pos.z);
        let y0 = pos.voxel(0).y;
        if self.bound.iter().all(|&b| b < y0) {
            out.fill(AIR);
            return;
        }
        self.overhang.fill(seed, pos);
        let max_surface = self.surface.iter().copied().max().unwrap_or(0);
        let caves = y0 < max_surface - CAVE_SKIN;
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
                    let block = self.building[c].and_then(|b| b.block(seed, v)).unwrap_or_else(|| {
                        terrain(
                            v,
                            self.surface[c],
                            || self.overhang.sample(v),
                            || (self.tunnel_a.sample(v), self.tunnel_b.sample(v), self.cavern.sample(v)),
                        )
                    });
                    out[local_index(x, y, z)] = block;
                }
            }
        }
    }

    /// The topmost generated opaque voxel of every voxel column of chunk column (`cx`, `cz`),
    /// where the seed's sky light starts (D-DN5S2O3ILYK6OQWP): its chunks are generated from the
    /// highest bound down until every column has met one. `scratch` is overwritten.
    pub fn column_tops(
        &mut self,
        seed: u64,
        cx: i32,
        cz: i32,
        table: &MorkBlockTable,
        scratch: &mut Blocks,
    ) -> ColumnTops {
        self.columns(seed, cx, cz);
        let highest = self.bound.iter().copied().max().unwrap_or(MIN_Y).min(MAX_Y - 1);
        let mut tops = [NO_TOP; AREA];
        let mut open = AREA;
        let mut pos = ChunkPos::new(cx, highest >> SHIFT, cz);
        while open > 0 && pos.in_world() {
            self.generate_chunk(seed, pos, scratch);
            for (c, top) in tops.iter_mut().enumerate().filter(|(_, top)| **top == NO_TOP) {
                if let Some(y) = (0..EDGE).rev().find(|&y| table.opaque(scratch[c | y << (2 * SHIFT)])) {
                    *top = pos.voxel(0).y + y as i32;
                    open -= 1;
                }
            }
            pos.y -= 1;
        }
        tops
    }
}

/// The generated top of one voxel column, voxel by voxel: the definition `column_tops` must agree with.
pub fn column_top(seed: u64, x: i32, z: i32, table: &MorkBlockTable) -> i32 {
    let highest = column_bound(surface_height(seed, x, z), building_at(seed, x, z)).min(MAX_Y - 1);
    (MIN_Y..=highest).rev().find(|&y| table.opaque(block_at(seed, VoxelPos::new(x, y, z)))).unwrap_or(NO_TOP)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::block::NAMES;
    use crate::world::chunk::air;
    use crate::world::hash::{OFFSET_BASIS, fnv1a_step};

    fn chunk(seed: u64, pos: ChunkPos) -> Box<Blocks> {
        let mut out = air();
        Generator::new().generate_chunk(seed, pos, &mut out);
        out
    }

    #[test]
    fn chunk_path_matches_voxel_path() {
        let seed = 11;
        for pos in [ChunkPos::new(0, 0, 0), ChunkPos::new(-1, -1, 2), ChunkPos::new(3, -2, -5)] {
            let blocks = chunk(seed, pos);
            for (i, &block) in blocks.iter().enumerate() {
                assert_eq!(block, block_at(seed, pos.voxel(i)), "at {:?}", pos.voxel(i));
            }
        }
    }

    #[test]
    fn column_tops_match_the_voxel_scan() {
        let table = crate::content::tests_support::shipped_blocks();
        let seed = 5;
        let mut scratch = air();
        // A plain column, and one under the first plot's building.
        let building = plot_building(seed, 0, 0).expect("plot 0 0 has a building with seed 5");
        for (cx, cz) in [(1, -2), (building.min_x >> SHIFT, building.min_z >> SHIFT)] {
            let tops = Generator::new().column_tops(seed, cx, cz, &table, &mut scratch);
            for z in (0..EDGE).step_by(3) {
                for x in (0..EDGE).step_by(3) {
                    let (wx, wz) = ((cx << SHIFT) + x as i32, (cz << SHIFT) + z as i32);
                    assert_eq!(tops[column_index(x, z)], column_top(seed, wx, wz, &table), "at {wx} {wz}");
                }
            }
        }
    }

    /// A box of 64 voxels a side, spanning terrain, caves and the first plot's building, hashes to
    /// one pinned value on every platform and build: the contract of D-276Z5EFVMZJ73CIW. It hashes
    /// each block's name, never its number (D-KXNRJ3JUHPPXMNEZ), so that a block added to content,
    /// which renumbers those after it, leaves the pin where it is while worldgen places the same
    /// blocks.
    #[test]
    fn worldgen_is_pinned_across_builds() {
        const SIDE: i32 = 64;
        let seed = 0x5eed;
        let mut generator = Generator::new();
        let mut out = air();
        let mut world = vec![AIR; (SIDE * SIDE * SIDE) as usize];
        let base = VoxelPos::new(0, -32, 0);
        let n = SIDE / EDGE as i32;
        for cz in 0..n {
            for cy in 0..n {
                for cx in 0..n {
                    let pos =
                        VoxelPos::new(base.x + cx * EDGE as i32, base.y + cy * EDGE as i32, base.z + cz * EDGE as i32)
                            .chunk();
                    generator.generate_chunk(seed, pos, &mut out);
                    for (i, &block) in out.iter().enumerate() {
                        let v = pos.voxel(i);
                        let (x, y, z) = (v.x - base.x, v.y - base.y, v.z - base.z);
                        world[(x + SIDE * (z + SIDE * y)) as usize] = block;
                    }
                }
            }
        }
        // Each name and a NUL after it, so that no two lists of names run together alike.
        let named = world.iter().flat_map(|&block| NAMES[usize::from(block)].bytes().chain([0]));
        assert_eq!((WORLDGEN_VERSION, named.fold(OFFSET_BASIS, fnv1a_step)), (1, 16_109_051_194_194_092_965));
    }
}
