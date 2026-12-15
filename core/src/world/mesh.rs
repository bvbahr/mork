//! A chunk's mesh, made from its lit neighbourhood into neutral quads: no GPU types, the client
//! picks its own formats (D-WAITJHUJJGGWCIPM). A face is kept between a block and a neighbour that
//! is neither opaque nor the same block, with per-corner sky light, block light and ambient
//! occlusion; faces whose four corners agree merge greedily, so a merged quad shades exactly like
//! the faces it replaces.
//!
//! A corner's light is the brightest of the open voxels in front of the face around that corner,
//! never their average. Every corner of a face is so at least as bright as the voxel in front of
//! it, which is where the sim is to read the face's light, and so is any blend of the corners: a face
//! is never drawn darker than the sim (D-DN5S2O3ILYK6OQWP).

use std::ops::Range;

use super::block::{AIR, MorkBlockId};
use super::coords::{EDGE, VOLUME, local_xyz};
use super::light::{CENTRE, LightVolume, SIDE, volume_index};

/// The most quads a chunk's mesh can have: every block showing all six faces, as in a 3D
/// checkerboard of two different see-through blocks, since `shows` keeps a face between them. A
/// coarse mesh has fewer cells than the chunk has voxels, so no more quads.
///
/// The bound is what `shows` allows rather than a cap the mesher enforces: a worker's scratch is
/// sized from it once (D-PSG42SGCEEZ762OS), at 12 bytes a quad about 288 KiB a worker, while a cap
/// would leave a chunk content can build without its mesh.
pub const MAX_QUADS: usize = VOLUME * 6;

/// One quad, packed into three words the client's shader unpacks:
/// - `0`: corner 0's chunk-local position, x, y and z 5 bits each, the face 3 bits (in
///   `-x, +x, -y, +y, -z, +z` order), and its width and height less one, 4 bits each.
/// - `1`: the block, 16 bits, then each corner's ambient occlusion, 2 bits each (0 darkest, 3 open),
///   then the steps coarser than every voxel its mesh was made at, 8 bits (0 for every voxel), by
///   which the shader lights a coarse face from the cells a carried light is pooled at.
/// - `2`: each corner's light, a byte each (`light::Light`).
///
/// Corners go round the face counter-clockwise in its (u, v) plane, u × v along the axis: (0, 0),
/// (w, 0), (w, h), (0, h). The axes are (y, z) for an x face, (z, x) for y and (x, y) for z.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Quad(pub [u32; 3]);

/// Each face's normal axis and the two axes it spans, u × v along the normal.
pub const AXES: [(usize, usize, usize); 3] = [(0, 1, 2), (1, 2, 0), (2, 0, 1)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corner {
    pub light: u8,
    pub ao: u8,
}

impl Quad {
    fn new(
        grid: Grid,
        origin: [usize; 3],
        face: usize,
        (w, h): (usize, usize),
        block: MorkBlockId,
        corners: [Corner; 4],
    ) -> Self {
        let position = origin[0] | origin[1] << 5 | origin[2] << 10;
        let shape = face << 15 | (w - 1) << 18 | (h - 1) << 22;
        let ao = corners.iter().enumerate().fold(0, |ao, (k, c)| ao | u32::from(c.ao) << (2 * k));
        let light = corners.iter().enumerate().fold(0, |light, (k, c)| light | u32::from(c.light) << (8 * k));
        Self([(position | shape) as u32, u32::from(block) | ao << 16 | grid.edge.trailing_zeros() << 24, light])
    }

    pub fn origin(self) -> [usize; 3] {
        let w = self.0[0] as usize;
        [w & 31, w >> 5 & 31, w >> 10 & 31]
    }

    pub fn face(self) -> usize {
        (self.0[0] >> 15 & 7) as usize
    }

    pub fn size(self) -> (usize, usize) {
        ((self.0[0] >> 18 & 15) as usize + 1, (self.0[0] >> 22 & 15) as usize + 1)
    }

    pub fn block(self) -> MorkBlockId {
        (self.0[1] & 0xffff) as MorkBlockId
    }

    /// The steps coarser than every voxel its mesh was made at (`Mesher::mesh_coarse`), 0 for every voxel.
    pub fn level(self) -> usize {
        (self.0[1] >> 24) as usize
    }

    pub fn corner(self, k: usize) -> Corner {
        Corner { light: (self.0[2] >> (8 * k)) as u8, ao: (self.0[1] >> (16 + 2 * k) & 3) as u8 }
    }
}

/// What meshing keeps between chunks, made once so that meshing allocates nothing.
pub struct Mesher {
    /// One slice's faces that may merge, by `u + EDGE * v`: the block, light and ambient occlusion
    /// their corners share, and a bit saying a face is there; 0 for none.
    mask: Vec<u64>,
    /// A coarse mesh's cells: the chunk's own and those around them.
    cells: Vec<Cell>,
}

/// How many steps coarser than every voxel a chunk can be meshed, each doubling a cell's edge.
pub const COARSE_LEVELS: usize = 2;

/// The most cells a coarse mesh is made of: the finest coarse level's, and the ones around them.
const MAX_CELLS: usize = (EDGE / 2 + 2).pow(3);

impl Default for Mesher {
    fn default() -> Self {
        Self::new()
    }
}

/// The volume index step along each axis.
const STEP: [isize; 3] = [1, (SIDE * SIDE) as isize, SIDE as isize];

/// Whether the face of `voxel` towards `front` is seen.
fn shows(volume: &LightVolume, voxel: usize, front: usize) -> bool {
    let block = volume.id(voxel);
    block != AIR && !volume.opaque(front) && volume.id(front) != block
}

impl Mesher {
    pub fn new() -> Self {
        Self { mask: vec![0; EDGE * EDGE], cells: Vec::with_capacity(MAX_CELLS) }
    }

    /// Whether the centre chunk of `volume`, laid, has any face to draw: most chunks of a view
    /// distance are all air or buried, and need no light.
    pub fn has_faces(volume: &LightVolume) -> bool {
        (0..VOLUME).any(|i| {
            let (x, y, z) = local_xyz(i);
            let voxel = volume_index(CENTRE + x, CENTRE + y, CENTRE + z);
            STEP.iter().any(|&step| {
                shows(volume, voxel, voxel.wrapping_add_signed(step))
                    || shows(volume, voxel, voxel.wrapping_sub_signed(step))
            })
        })
    }

    /// Meshes the centre chunk of `volume`, lit, into `out`, which it clears first.
    pub fn mesh(&mut self, volume: &LightVolume, out: &mut Vec<Quad>) {
        out.clear();
        for (axis, ua, va) in AXES {
            for positive in [false, true] {
                for layer in 0..EDGE {
                    self.slice(volume, (axis, ua, va), positive, layer, out);
                }
            }
        }
    }

    fn slice(
        &mut self,
        volume: &LightVolume,
        (axis, ua, va): (usize, usize, usize),
        positive: bool,
        layer: usize,
        out: &mut Vec<Quad>,
    ) {
        let face = 2 * axis + usize::from(positive);
        let normal = if positive { STEP[axis] } else { -STEP[axis] };
        let (du, dv) = (STEP[ua], STEP[va]);
        let at = |v: usize, step: isize| v.wrapping_add_signed(step);
        self.mask.fill(0);
        for v in 0..EDGE {
            for u in 0..EDGE {
                let mut c = [CENTRE; 3];
                c[axis] += layer;
                c[ua] += u;
                c[va] += v;
                let voxel = volume_index(c[0], c[1], c[2]);
                let block = volume.id(voxel);
                let front = at(voxel, normal);
                if !shows(volume, voxel, front) {
                    continue;
                }
                let corner = |(cu, cv): (isize, isize)| {
                    let (side_u, side_v) = (at(front, cu * du), at(front, cv * dv));
                    let diagonal = at(side_u, cv * dv);
                    let (ou, ov, od) = (volume.opaque(side_u), volume.opaque(side_v), volume.opaque(diagonal));
                    let ao = if ou && ov { 0 } else { 3 - u8::from(ou) - u8::from(ov) - u8::from(od) };
                    // The diagonal is seen round an open side only.
                    let seen = [(side_u, !ou), (side_v, !ov), (diagonal, !(od || ou && ov))];
                    let light =
                        seen.into_iter().filter(|(_, open)| *open).fold(volume.light(front), |light, (q, _)| {
                            let other = volume.light(q);
                            (light & 0x0f).max(other & 0x0f) | (light & 0xf0).max(other & 0xf0)
                        });
                    Corner { light, ao }
                };
                let corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(corner);
                let origin = |(u, v): (usize, usize)| {
                    let mut o = [0; 3];
                    o[axis] = layer + usize::from(positive);
                    o[ua] = u;
                    o[va] = v;
                    o
                };
                if corners.iter().all(|c| *c == corners[0]) {
                    let Corner { light, ao } = corners[0];
                    self.mask[u + EDGE * v] = u64::from(block) << 16 | u64::from(light) << 8 | u64::from(ao) | 1 << 40;
                } else {
                    out.push(Quad::new(Grid::FINE, origin((u, v)), face, (1, 1), block, corners));
                }
            }
        }
        self.merge(Grid::FINE, (axis, ua, va), positive, layer, out);
    }

    /// Merges greedily the faces of one slice of `grid` that the mask holds, whose corners agree.
    fn merge(
        &mut self,
        grid: Grid,
        (axis, ua, va): (usize, usize, usize),
        positive: bool,
        layer: usize,
        out: &mut Vec<Quad>,
    ) {
        let face = 2 * axis + usize::from(positive);
        for v in 0..grid.cells {
            let mut u = 0;
            while u < grid.cells {
                let key = self.mask[u + EDGE * v];
                if key == 0 {
                    u += 1;
                    continue;
                }
                let w = (u..grid.cells).take_while(|&x| self.mask[x + EDGE * v] == key).count();
                let h = (v..grid.cells)
                    .take_while(|&y| self.mask[u + EDGE * y..u + w + EDGE * y].iter().all(|&k| k == key))
                    .count();
                for y in v..v + h {
                    self.mask[u + EDGE * y..u + w + EDGE * y].fill(0);
                }
                let corner = Corner { light: (key >> 8) as u8, ao: key as u8 & 3 };
                let size = (w * grid.edge, h * grid.edge);
                out.push(Quad::new(
                    grid,
                    grid.origin(axis, layer + usize::from(positive), (ua, u), (va, v)),
                    face,
                    size,
                    (key >> 16) as MorkBlockId,
                    [corner; 4],
                ));
                u += w;
            }
        }
    }

    /// Meshes the centre chunk of `volume`, lit, into `out`, which it clears first, `level` steps
    /// coarser than every voxel: for terrain too far off for its voxels to be told apart, at a
    /// fraction of the quads.
    ///
    /// A cell that holds any block is drawn whole, so what is drawn holds every voxel that is
    /// there. A face towards another chunk is left out only where that chunk's voxels against it
    /// hide all of it, whatever that chunk is meshed as. Together they leave no gap between two
    /// chunks meshed at any two levels: where one shows a face, the other is drawn at least as far.
    ///
    /// A face is as bright as the brightest open voxel in front of it or reached from that face
    /// into its cell without crossing an opaque block, so a solid roof or wall inside a cell hides
    /// the light behind it while every exposed face the cell stands for stays at least as bright
    /// as the sim.
    pub fn mesh_coarse(&mut self, volume: &LightVolume, level: usize, out: &mut Vec<Quad>) {
        assert!((1..=COARSE_LEVELS).contains(&level), "level {level} is not a coarse one");
        out.clear();
        let grid = Grid::coarse(level);
        self.cells.clear();
        let around = grid.cells + 2;
        // Along an axis: the chunk's own cells, between the one layer of voxels that the chunks
        // before and after it lay against it, which is all of them that a face of this chunk meets.
        let span = |cell: usize| match cell {
            0 => CENTRE - 1..CENTRE,
            last if last == around - 1 => CENTRE + EDGE..CENTRE + EDGE + 1,
            own => CENTRE + (own - 1) * grid.edge..CENTRE + own * grid.edge,
        };
        for (y, z, x) in (0..around).flat_map(|y| (0..around).flat_map(move |z| (0..around).map(move |x| (y, z, x)))) {
            self.cells.push(Cell::of(volume, [span(x), span(y), span(z)]));
        }
        for (axis, ua, va) in AXES {
            for positive in [false, true] {
                for layer in 0..grid.cells {
                    self.coarse_slice(volume, grid, (axis, ua, va), positive, layer, out);
                }
            }
        }
    }

    fn coarse_slice(
        &mut self,
        volume: &LightVolume,
        grid: Grid,
        (axis, ua, va): (usize, usize, usize),
        positive: bool,
        layer: usize,
        out: &mut Vec<Quad>,
    ) {
        let face = 2 * axis + usize::from(positive);
        let around = grid.cells + 2;
        let step = [1, around * around, around].map(usize::cast_signed);
        let normal = if positive { step[axis] } else { -step[axis] };
        let (du, dv) = (step[ua], step[va]);
        // The cell in front of the chunk's first or last layer is another chunk's.
        let front_is_outside = layer == if positive { grid.cells - 1 } else { 0 };
        self.mask.fill(0);
        for v in 0..grid.cells {
            for u in 0..grid.cells {
                let mut c = [1; 3];
                c[axis] += layer;
                c[ua] += u;
                c[va] += v;
                let own_at = c[0] + around * (c[2] + around * c[1]);
                let front_at = own_at.wrapping_add_signed(normal);
                let (own, front) = (self.cells[own_at], self.cells[front_at]);
                let hidden = if front_is_outside { front.hides(own.block) } else { front.block != AIR };
                if own.block == AIR || hidden {
                    continue;
                }
                let mut lit = front.light;
                if !own.full && brighter(own.light, lit) != lit {
                    let cell = [c[0] - 1, c[1] - 1, c[2] - 1];
                    lit = brighter(lit, face_light(volume, grid, cell, (axis, ua, va), positive));
                }
                let corner = |(cu, cv): (isize, isize)| {
                    let side_u = self.cells[front_at.wrapping_add_signed(cu * du)];
                    let side_v = self.cells[front_at.wrapping_add_signed(cv * dv)];
                    let diagonal = self.cells[front_at.wrapping_add_signed(cu * du + cv * dv)];
                    let (ou, ov, od) = (side_u.block != AIR, side_v.block != AIR, diagonal.block != AIR);
                    let ao = if ou && ov { 0 } else { 3 - u8::from(ou) - u8::from(ov) - u8::from(od) };
                    let seen = [(side_u, !ou), (side_v, !ov), (diagonal, !(od || ou && ov))];
                    let light =
                        seen.into_iter().filter(|(_, open)| *open).fold(lit, |light, (q, _)| brighter(light, q.light));
                    Corner { light, ao }
                };
                let corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(corner);
                if corners.iter().all(|c| *c == corners[0]) {
                    let Corner { light, ao } = corners[0];
                    self.mask[u + EDGE * v] =
                        u64::from(own.block) << 16 | u64::from(light) << 8 | u64::from(ao) | 1 << 40;
                } else {
                    let origin = grid.origin(axis, layer + usize::from(positive), (ua, u), (va, v));
                    out.push(Quad::new(grid, origin, face, (grid.edge, grid.edge), own.block, corners));
                }
            }
        }
        self.merge(grid, (axis, ua, va), positive, layer, out);
    }
}

/// The brighter of two lights, sky and block light each on its own.
fn brighter(a: u8, b: u8) -> u8 {
    (a & 0x0f).max(b & 0x0f) | (a & 0xf0).max(b & 0xf0)
}

/// The brightest light among the open voxels of the centre chunk's coarse cell `cell` reached from
/// its face along `(axis, positive)` without crossing an opaque voxel: stops at the first opaque
/// block in each column so a solid roof or wall inside the cell hides the light behind it.
fn face_light(
    volume: &LightVolume,
    grid: Grid,
    cell: [usize; 3],
    (axis, ua, va): (usize, usize, usize),
    positive: bool,
) -> u8 {
    let base = cell.map(|i| CENTRE + i * grid.edge);
    let mut light = 0;
    for dv in 0..grid.edge {
        for du in 0..grid.edge {
            let mut at = base;
            at[ua] += du;
            at[va] += dv;
            for depth in 0..grid.edge {
                at[axis] = base[axis] + if positive { grid.edge - 1 - depth } else { depth };
                let voxel = volume_index(at[0], at[1], at[2]);
                if volume.opaque(voxel) {
                    break;
                }
                light = brighter(light, volume.light(voxel));
            }
        }
    }
    light
}

/// What a chunk is meshed on: its voxels, or cells of several.
#[derive(Clone, Copy)]
struct Grid {
    /// A cell's edge, in voxels.
    edge: usize,
    /// How many cells lie along the chunk's edge.
    cells: usize,
}

impl Grid {
    const FINE: Self = Self { edge: 1, cells: EDGE };

    const fn coarse(level: usize) -> Self {
        Self { edge: 1 << level, cells: EDGE >> level }
    }

    /// Where a quad starts, in voxels: at `layer` along `axis` and at cells `u` and `v` along the
    /// two axes its face spans.
    fn origin(self, axis: usize, layer: usize, (ua, u): (usize, usize), (va, v): (usize, usize)) -> [usize; 3] {
        let mut origin = [0; 3];
        origin[axis] = layer * self.edge;
        origin[ua] = u * self.edge;
        origin[va] = v * self.edge;
        origin
    }
}

/// A cell of a coarse mesh: a cube of voxels drawn as one block.
#[derive(Clone, Copy)]
struct Cell {
    /// The block the cell is drawn as: its topmost opaque one, which is what is seen of far ground
    /// from above, else its topmost one; `AIR` when it holds none.
    block: MorkBlockId,
    /// Every voxel of the cell is that block.
    uniform: bool,
    /// Every voxel of the cell is opaque.
    full: bool,
    /// The brightest light among the voxels of the cell that light passes.
    light: u8,
}

impl Cell {
    /// The cell of the volume's voxels within `spans`, along x, y and z.
    fn of(volume: &LightVolume, [xs, ys, zs]: [Range<usize>; 3]) -> Self {
        let first = volume.id(volume_index(xs.start, ys.start, zs.start));
        let mut cell = Self { block: AIR, uniform: true, full: true, light: 0 };
        let mut topmost_opaque = None;
        let mut topmost = None;
        for (y, z, x) in ys.rev().flat_map(|y| {
            zs.clone().flat_map({
                let xs = &xs;
                move |z| xs.clone().map(move |x| (y, z, x))
            })
        }) {
            let voxel = volume_index(x, y, z);
            let (block, opaque) = (volume.id(voxel), volume.opaque(voxel));
            cell.uniform &= block == first;
            cell.full &= opaque;
            if !opaque {
                cell.light = brighter(cell.light, volume.light(voxel));
            }
            if block != AIR {
                topmost = topmost.or(Some(block));
                topmost_opaque = topmost_opaque.or(opaque.then_some(block));
            }
        }
        cell.block = topmost_opaque.or(topmost).unwrap_or(AIR);
        cell
    }

    /// Whether the cell, voxels of another chunk, hides all of a face of `block` laid against it:
    /// those voxels are what that chunk draws, or less than it draws.
    fn hides(self, block: MorkBlockId) -> bool {
        self.full || self.uniform && self.block == block
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::tests_support::{test_block, test_shared};
    use crate::world::ChunkPos;
    use crate::world::chunk::air;
    use crate::world::coords::VoxelPos;
    use crate::world::coords::{AREA, SHIFT, local_xyz};
    use crate::world::day::LEVEL_THOUSANDTHS;
    use crate::world::light::{
        CARRIED_GRID_SIDE, CARRIED_LATTICE_SIDE, CARRIED_LIGHT_BYTES, MAX_LIGHT, NEIGHBOUR_COLUMNS, NEIGHBOURS, NO_TOP,
        POOLED_EDGES, POOLED_OFFSETS, SkyLevels, block, lattice_index, neighbour, neighbour_offset, perceived, pool,
        pooled_side, raise_to_lattice, sky,
    };
    use crate::world::worldgen::Generator;

    /// Lights and meshes the seed's chunk `centre`, its neighbours all generated.
    fn generated(seed: u64, centre: ChunkPos) -> (LightVolume, Vec<Quad>) {
        let (table, worldgen) = (test_shared().table(), test_shared().worldgen());
        let mut generator = Generator::new();
        let mut scratch = air();
        let tops: [_; NEIGHBOUR_COLUMNS] = std::array::from_fn(|c| {
            let (dx, dz) = ((c % 3) as i32 - 1, (c / 3) as i32 - 1);
            generator.column_tops(&worldgen, seed, centre.x + dx, centre.z + dz, &table, &mut scratch)
        });
        let mut volume = LightVolume::new();
        volume.begin(centre, std::array::from_fn(|c| &tops[c]));
        for n in 0..NEIGHBOURS {
            let [dx, dy, dz] = neighbour_offset(n);
            generator.generate_chunk(
                &worldgen,
                seed,
                ChunkPos::new(centre.x + dx, centre.y + dy, centre.z + dz),
                &mut scratch,
            );
            volume.lay(n, scratch.iter().copied(), &table);
        }
        volume.flood(&table);
        let mut quads = Vec::with_capacity(MAX_QUADS);
        Mesher::new().mesh(&volume, &mut quads);
        (volume, quads)
    }

    /// The unit faces a quad covers: each one's block voxel and the voxel in front, in the volume.
    fn faces(quad: Quad) -> impl Iterator<Item = (usize, usize)> {
        let (axis, ua, va) = AXES[quad.face() / 2];
        let positive = quad.face() % 2 == 1;
        let (w, h) = quad.size();
        (0..h).flat_map(move |v| {
            (0..w).map(move |u| {
                let mut c = quad.origin().map(|o| o + CENTRE);
                c[ua] += u;
                c[va] += v;
                let (block_at, front_at) = if positive { (c[axis] - 1, c[axis]) } else { (c[axis], c[axis] - 1) };
                let mut b = c;
                b[axis] = block_at;
                let mut f = c;
                f[axis] = front_at;
                (volume_index(b[0], b[1], b[2]), volume_index(f[0], f[1], f[2]))
            })
        })
    }

    /// Chunks with terrain, caves, a building with lamps, and the open sky above a slope.
    fn scenes() -> Vec<(u64, ChunkPos)> {
        let seed = 5;
        let building =
            crate::world::worldgen::plot_building(&test_shared().worldgen(), seed, 0, 0).expect("a building");
        let inside = ChunkPos::new(building.min_x >> SHIFT, (building.base + 3) >> SHIFT, building.min_z >> SHIFT);
        let surface = crate::world::worldgen::surface_height(seed, 40, 40);
        vec![
            (seed, inside),
            (seed, ChunkPos::new(2, surface >> SHIFT, 2)),
            (seed, ChunkPos::new(2, (surface >> SHIFT) - 3, 2)),
        ]
    }

    /// The skies a face is judged under, their level and floor in thousandths of a level: the day's,
    /// a night's moon with and without a floor, and levels and floors between whole ones, as dusk and
    /// dawn pass them.
    const SKIES: [(u32, u32); 7] =
        [(15_000, 1_000), (4_000, 0), (4_000, 1_000), (4_999, 1_500), (10_600, 2_999), (0, 0), (1_000, 1_000)];

    /// `client/src/sky.h`'s `sky_lit`, which `pictured` stands for at a corner's whole levels, and
    /// `sky.c`'s floor it takes, in levels (`carried_picture::the_copies_stand_for_the_shaders_as_they_are_written`).
    const SKY_LIT_GLSL: [&str; 1] = ["return max(sky_light_level * sky.w, min(sky_light_level, 1.0) * sky_light.w);"];
    const SKY_FLOOR_C: [&str; 2] = [
        "float sky_floor = (float)sky->floor_thousandths / LEVEL_THOUSANDTHS;",
        ".sky_light = { light[0], light[1], light[2], sky_floor },",
    ];

    /// How lit a corner of light `light` is drawn under a sky of `level` and `floor` thousandths, as
    /// the terrain's fragment stage draws it (client/src/terrain.c, `SKY_GLSL`'s `sky_lit`): the
    /// brighter of its sky light scaled by the sky's level, unrounded, no lower than the floor where
    /// any reaches, and its block light; in thousandths of a level times `MAX_LIGHT`.
    fn pictured(light: u8, (level, floor): (u32, u32)) -> u32 {
        let full = u32::from(MAX_LIGHT);
        let skylit = (u32::from(sky(light)) * level).max(u32::from(sky(light)).min(1) * floor * full);
        skylit.max(u32::from(block(light)) * LEVEL_THOUSANDTHS * full)
    }

    /// How lit the sim perceives light `light` under the same sky (`perceived`), in the same unit.
    fn simmed(light: u8, (level, floor): (u32, u32)) -> u32 {
        let whole = |thousandths: u32| u8::try_from(thousandths / LEVEL_THOUSANDTHS).expect("a sky level");
        let levels = SkyLevels { level: whole(level), floor: whole(floor) };
        u32::from(perceived(light, levels)) * LEVEL_THOUSANDTHS * u32::from(MAX_LIGHT)
    }

    #[test]
    fn every_face_is_drawn_once_and_no_darker_than_the_sim_in_front_of_it() {
        for (seed, centre) in scenes() {
            let (volume, quads) = generated(seed, centre);
            assert!(!quads.is_empty(), "{centre:?} has faces to draw");
            let mut drawn = vec![0u8; VOLUME * 6];
            for quad in &quads {
                for (k, (block_voxel, front)) in faces(*quad).enumerate() {
                    assert_eq!(volume.id(block_voxel), quad.block(), "{centre:?} {quad:?} face {k}");
                    assert!(!volume.opaque(front));
                    for corner in (0..4).map(|k| quad.corner(k)) {
                        let sim = volume.light(front);
                        assert!(
                            sky(corner.light) >= sky(sim) && block(corner.light) >= block(sim),
                            "{centre:?} {quad:?}"
                        );
                        for sky_of in SKIES {
                            assert!(
                                pictured(corner.light, sky_of) >= simmed(sim, sky_of),
                                "{centre:?} {quad:?} under a sky of {sky_of:?} thousandths"
                            );
                        }
                    }
                    let (x, y, z) = (
                        block_voxel % SIDE - CENTRE,
                        block_voxel / (SIDE * SIDE) - CENTRE,
                        block_voxel / SIDE % SIDE - CENTRE,
                    );
                    drawn[(x | z << SHIFT | y << (2 * SHIFT)) * 6 + quad.face()] += 1;
                }
            }
            // Every face that should show is drawn exactly once.
            for i in 0..VOLUME {
                let (x, y, z) = local_xyz(i);
                let voxel = volume_index(CENTRE + x, CENTRE + y, CENTRE + z);
                for face in 0..6 {
                    let (axis, _, _) = AXES[face / 2];
                    let step = if face % 2 == 1 { STEP[axis] } else { -STEP[axis] };
                    let front = voxel.wrapping_add_signed(step);
                    let shows =
                        volume.id(voxel) != AIR && !volume.opaque(front) && volume.id(front) != volume.id(voxel);
                    assert_eq!(drawn[i * 6 + face], u8::from(shows), "{centre:?} voxel {x} {y} {z} face {face}");
                }
            }
        }
    }

    #[test]
    fn a_checkerboard_of_two_see_through_blocks_meshes_to_the_bound_within_its_capacity() {
        let table = test_shared().table();
        let (glass, lamp) = (test_block("glass"), test_block("lamp"));
        assert!(!table.opaque(glass) && !table.opaque(lamp));
        let mut volume = LightVolume::new();
        volume.begin(ChunkPos::new(0, 0, 0), [&[NO_TOP; AREA]; NEIGHBOUR_COLUMNS]);
        let blocks = (0..VOLUME).map(|i| {
            let (x, y, z) = local_xyz(i);
            if (x + y + z) % 2 == 0 { glass } else { lamp }
        });
        volume.lay(neighbour(0, 0, 0), blocks, &table);
        volume.flood(&table);
        // Sized as a worker's scratch is, so a mesh that grew it would move or widen it.
        let mut quads = Vec::with_capacity(MAX_QUADS);
        let (at, capacity) = (quads.as_ptr(), quads.capacity());
        let mut mesher = Mesher::new();
        mesher.mesh(&volume, &mut quads);
        assert_eq!(quads.len(), MAX_QUADS, "every face of every block shows");
        for level in 1..=COARSE_LEVELS {
            mesher.mesh_coarse(&volume, level, &mut quads);
            assert!(quads.len() <= MAX_QUADS, "level {level}: {}", quads.len());
        }
        assert_eq!((quads.as_ptr(), quads.capacity()), (at, capacity), "the scratch did not grow");
    }

    /// The mesh of the volume's centre chunk at `level`, 0 being every voxel.
    fn meshed(volume: &LightVolume, level: usize) -> Vec<Quad> {
        let mut quads = Vec::with_capacity(MAX_QUADS);
        match level {
            0 => Mesher::new().mesh(volume, &mut quads),
            coarse => Mesher::new().mesh_coarse(volume, coarse, &mut quads),
        }
        assert!(quads.iter().all(|quad| quad.level() == level), "each quad says the level it was meshed at");
        quads
    }

    /// The voxels of the cell that holds the voxel at `at`, in the volume's coordinates, when its
    /// chunk is meshed at `level`: cells start at their chunk's corner.
    fn cell_voxels(at: [usize; 3], level: usize) -> impl Iterator<Item = usize> {
        let edge = 1 << level;
        let corner = at.map(|c| c / edge * edge);
        (0..edge).flat_map(move |y| {
            (0..edge)
                .flat_map(move |z| (0..edge).map(move |x| volume_index(corner[0] + x, corner[1] + y, corner[2] + z)))
        })
    }

    /// Whether the voxel at `at` is drawn as solid when its chunk is meshed at `level`.
    fn drawn_solid(volume: &LightVolume, at: [usize; 3], level: usize) -> bool {
        cell_voxels(at, level).any(|voxel| volume.id(voxel) != AIR)
    }

    /// The unit squares, by `u + EDGE * v`, that the quads of `face` lying `along` the face's axis cover.
    fn covered(quads: &[Quad], face: usize, along: usize) -> Vec<bool> {
        let (axis, ua, va) = AXES[face / 2];
        let mut covered = vec![false; EDGE * EDGE];
        for quad in quads.iter().filter(|quad| quad.face() == face && quad.origin()[axis] == along) {
            let (w, h) = quad.size();
            for (u, v) in (0..h).flat_map(|v| (0..w).map(move |u| (quad.origin()[ua] + u, quad.origin()[va] + v))) {
                covered[u + EDGE * v] = true;
            }
        }
        covered
    }

    #[test]
    fn chunks_meshed_at_any_two_levels_leave_no_gap_between_them() {
        for (seed, centre) in scenes() {
            for (axis, ua, va) in AXES {
                let mut next = [centre.x, centre.y, centre.z];
                next[axis] += 1;
                let (near, _) = generated(seed, centre);
                let (far, _) = generated(seed, ChunkPos::new(next[0], next[1], next[2]));
                for (near_level, far_level) in
                    (0..=COARSE_LEVELS).flat_map(|a| (0..=COARSE_LEVELS).map(move |b| (a, b)))
                {
                    // The faces each chunk shows the other, on the plane between them.
                    let near_faces = covered(&meshed(&near, near_level), 2 * axis + 1, EDGE);
                    let far_faces = covered(&meshed(&far, far_level), 2 * axis, 0);
                    for (u, v) in (0..EDGE).flat_map(|v| (0..EDGE).map(move |u| (u, v))) {
                        // Both sides of the plane as the near chunk's volume holds them.
                        let mut at = [CENTRE; 3];
                        at[ua] += u;
                        at[va] += v;
                        let (mut last, mut first) = (at, at);
                        last[axis] += EDGE - 1;
                        first[axis] += EDGE;
                        let near_solid = drawn_solid(&near, last, near_level);
                        let far_solid = drawn_solid(&near, first, far_level);
                        let what = format!("{centre:?} axis {axis} levels {near_level} {far_level} at {u} {v}");
                        assert!(!near_solid || far_solid || near_faces[u + EDGE * v], "the near side is open: {what}");
                        assert!(!far_solid || near_solid || far_faces[u + EDGE * v], "the far side is open: {what}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_coarse_mesh_draws_every_cell_that_holds_a_block_and_closes_it() {
        for (seed, centre) in scenes() {
            let (volume, fine) = generated(seed, centre);
            for level in 1..=COARSE_LEVELS {
                let quads = meshed(&volume, level);
                assert!(!quads.is_empty() && quads.len() < fine.len(), "{centre:?} level {level}: {}", quads.len());
                for face in 0..6 {
                    let (axis, ua, va) = AXES[face / 2];
                    // Inside the chunk: a face wherever a drawn cell meets one that is not drawn.
                    for layer in 1..EDGE {
                        let faces = covered(&quads, face, layer);
                        for (u, v) in (0..EDGE).flat_map(|v| (0..EDGE).map(move |u| (u, v))) {
                            let mut front = [CENTRE; 3];
                            front[axis] += layer;
                            front[ua] += u;
                            front[va] += v;
                            let mut behind = front;
                            behind[axis] -= 1;
                            let (own, other) = if face % 2 == 1 { (behind, front) } else { (front, behind) };
                            let shows = drawn_solid(&volume, own, level) && !drawn_solid(&volume, other, level);
                            assert_eq!(
                                faces[u + EDGE * v],
                                shows,
                                "{centre:?} level {level} face {face} at {layer} {u} {v}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_coarse_face_is_no_darker_than_the_voxels_it_stands_for_are_lit_from() {
        for (seed, centre) in scenes() {
            let (volume, _) = generated(seed, centre);
            for level in 1..=COARSE_LEVELS {
                let edge = 1 << level;
                for quad in meshed(&volume, level) {
                    let (axis, ua, va) = AXES[quad.face() / 2];
                    let positive = quad.face() % 2 == 1;
                    let (w, h) = quad.size();
                    for (u, v) in (0..h).step_by(edge).flat_map(|v| (0..w).step_by(edge).map(move |u| (u, v))) {
                        let mut front = quad.origin().map(|o| o + CENTRE);
                        front[ua] += u;
                        front[va] += v;
                        let mut own = front;
                        if positive {
                            own[axis] -= edge;
                        } else {
                            front[axis] -= edge;
                        }
                        // Of another chunk's cell, the voxels laid against this chunk.
                        let against = CENTRE - 1..=CENTRE + EDGE;
                        let in_front = cell_voxels(front, level).filter(|&voxel| {
                            against.contains(&[voxel % SIDE, voxel / (SIDE * SIDE), voxel / SIDE % SIDE][axis])
                        });
                        // Inside the cell itself, only open voxels not behind an opaque block from
                        // the face's side: a solid roof or wall inside the cell hides what lies behind it.
                        let exposed_own = cell_voxels(own, level).filter(|&voxel| {
                            let at = [voxel % SIDE, voxel / (SIDE * SIDE), voxel / SIDE % SIDE];
                            let between = if positive { at[axis] + 1..own[axis] + edge } else { own[axis]..at[axis] };
                            !between.into_iter().any(|along| {
                                let mut p = at;
                                p[axis] = along;
                                volume.opaque(volume_index(p[0], p[1], p[2]))
                            })
                        });
                        for voxel in exposed_own.chain(in_front).filter(|&voxel| !volume.opaque(voxel)) {
                            let sim = volume.light(voxel);
                            for corner in (0..4).map(|k| quad.corner(k)) {
                                assert!(
                                    sky(corner.light) >= sky(sim) && block(corner.light) >= block(sim),
                                    "{centre:?} level {level} {quad:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_coarse_face_does_not_leak_light_across_an_opaque_barrier() {
        let (table, worldgen) = (test_shared().table(), test_shared().worldgen());
        let (slab, lamp) = (worldgen.slab, worldgen.lamp);
        let emission = table.emission(lamp);
        assert!(table.opaque(slab) && !table.opaque(lamp) && emission > 0);

        let lit_volume = |top: i32, fill: &dyn Fn(usize, usize, usize, usize) -> MorkBlockId| {
            let mut volume = LightVolume::new();
            let tops = [top; AREA];
            volume.begin(ChunkPos::new(0, 0, 0), [&tops; NEIGHBOUR_COLUMNS]);
            for n in 0..NEIGHBOURS {
                volume.lay(
                    n,
                    (0..VOLUME).map(|i| {
                        let (x, y, z) = local_xyz(i);
                        fill(n, x, y, z)
                    }),
                    &table,
                );
            }
            volume.flood(&table);
            volume
        };
        let centre = neighbour(0, 0, 0);

        // A flat one-voxel-thick opaque roof at y = 5 (shared with y = 4 in both coarse levels)
        // with a lamp directly underneath at (8, 4, 8): the top of the roof keeps block light 0.
        let roof = lit_volume(5, &|n, x, y, z| {
            if neighbour_offset(n)[1] == 0 && y == 5 {
                slab
            } else if n == centre && (x, y, z) == (8, 4, 8) {
                lamp
            } else {
                AIR
            }
        });
        assert_eq!(block(roof.light(volume_index(CENTRE + 8, CENTRE + 4, CENTRE + 8))), emission);
        for level in 1..=COARSE_LEVELS {
            let top_quads: Vec<_> = meshed(&roof, level).into_iter().filter(|q| q.face() == 3).collect();
            assert!(!top_quads.is_empty(), "level {level} has roof quads");
            for quad in top_quads {
                for corner in (0..4).map(|k| quad.corner(k)) {
                    assert_eq!(block(corner.light), 0, "level {level} roof leaked lamp light: {quad:?}");
                    assert_eq!(sky(corner.light), MAX_LIGHT, "level {level} roof lost sky light: {quad:?}");
                }
            }
        }

        // The same roof at y = 6 (inside level 2's y = 4..8 cell with open sky at y = 7 above it)
        // with a dark unlit room below: the underside must not leak sky light from above the roof.
        let ceiling = lit_volume(6, &|n, _, y, _| if neighbour_offset(n)[1] == 0 && y == 6 { slab } else { AIR });
        assert_eq!(sky(ceiling.light(volume_index(CENTRE + 8, CENTRE + 5, CENTRE + 8))), 0);
        for level in 1..=COARSE_LEVELS {
            let bottom_quads: Vec<_> = meshed(&ceiling, level).into_iter().filter(|q| q.face() == 2).collect();
            assert!(!bottom_quads.is_empty(), "level {level} has ceiling quads");
            for quad in bottom_quads {
                for corner in (0..4).map(|k| quad.corner(k)) {
                    assert_eq!(sky(corner.light), 0, "level {level} ceiling leaked sky light: {quad:?}");
                }
            }
        }

        // A lamp on top of the roof (y = 6 above a y = 5 roof, same level-2 cell) still lights the
        // roof's +y coarse face because no opaque block stands between the lamp and that face.
        let on_roof = lit_volume(5, &|n, x, y, z| {
            if n == centre && y == 5 {
                slab
            } else if n == centre && (x, y, z) == (8, 6, 8) {
                lamp
            } else {
                AIR
            }
        });
        let brightest = meshed(&on_roof, 2)
            .into_iter()
            .filter(|q| q.face() == 3)
            .flat_map(|q| (0..4).map(move |k| block(q.corner(k).light)))
            .max()
            .unwrap_or(0);
        assert_eq!(brightest, emission, "a lamp on top of the roof still lights its level-2 face");

        // A vertical opaque wall at x = 5 with a lamp behind it at (4, 8, 8): the +x exterior face
        // shares the cell with x = 4 at both coarse levels and must not leak block light.
        let wall = lit_volume(NO_TOP, &|n, x, y, z| {
            if neighbour_offset(n)[0] != 0 {
                AIR
            } else if x == 5 {
                slab
            } else if n == centre && (x, y, z) == (4, 8, 8) {
                lamp
            } else {
                AIR
            }
        });
        for level in 1..=COARSE_LEVELS {
            let outside_quads: Vec<_> = meshed(&wall, level).into_iter().filter(|q| q.face() == 1).collect();
            assert!(!outside_quads.is_empty(), "level {level} has +x wall quads");
            for quad in outside_quads {
                for corner in (0..4).map(|k| quad.corner(k)) {
                    assert_eq!(block(corner.light), 0, "level {level} +x wall leaked lamp light: {quad:?}");
                }
            }
        }
    }

    /// The client's light rules, copied from its shaders (`client/src/terrain.c`, `actors_render.c`,
    /// `carried.h`, `sky.h`), which draw in floating point: they compute nothing the sim does, so the
    /// world's integer rule does not bind them.
    #[allow(clippy::float_arithmetic, clippy::cast_precision_loss)]
    mod carried_picture {
        use super::*;

        /// `sky_lit` (`SKY_LIT_GLSL`) at any level of sky light, whole or blended: under a sky whose
        /// level is `share` of the brightest and a floor of `floor` levels.
        fn sky_lit(sky_light_level: f32, share: f32, floor: f32) -> f32 {
            (sky_light_level * share).max(sky_light_level.min(1.0) * floor)
        }

        #[test]
        fn the_sky_s_floor_ramps_in_below_sky_light_1_and_is_nothing_where_none_reaches() {
            let moon = 4.0 / f32::from(MAX_LIGHT);
            for floor in [1.0, 2.0, 3.0] {
                assert_eq!(sky_lit(0.0, moon, floor), 0.0, "floor {floor}");
                assert_eq!(sky_lit(0.5, moon, floor), floor / 2.0, "floor {floor}");
                assert_eq!(sky_lit(1.0, moon, floor), floor, "floor {floor}");
            }
            // Where the sky's own light is above the floor, the floor changes nothing.
            assert_eq!(sky_lit(15.0, moon, 1.0), 4.0);
        }

        /// The sources the copies below are of. Each copy names the GLSL lines it stands for, and
        /// `the_copies_stand_for_the_shaders_as_they_are_written` finds each line in its source: a
        /// shader changed is a copy to change.
        const TERRAIN_C: &str = include_str!("../../../client/src/terrain.c");
        const ACTORS_RENDER_C: &str = include_str!("../../../client/src/actors_render.c");
        const CARRIED_H: &str = include_str!("../../../client/src/carried.h");
        const CARRIED_C: &str = include_str!("../../../client/src/carried.c");
        const SKY_H: &str = include_str!("../../../client/src/sky.h");
        const SKY_C: &str = include_str!("../../../client/src/sky.c");

        /// The side of each copy of a light's bytes, the lattice then the pooled ones, and where it starts.
        const POOLED_SIDES: [usize; 3] =
            [CARRIED_LATTICE_SIDE, pooled_side(POOLED_EDGES[0]), pooled_side(POOLED_EDGES[1])];
        const POOLED_AT: [usize; 3] = [0, POOLED_OFFSETS[0], POOLED_OFFSETS[1]];

        /// A light's bytes as the shaders read them: words of four, the first byte lowest.
        fn words(bytes: &[u8]) -> Vec<u32> {
            bytes.as_chunks::<4>().0.iter().map(|word| u32::from_le_bytes(*word)).collect()
        }

        const CARRIED_CELL_GLSL: [&str; 4] = [
            "if (any(lessThan(cell, ivec3(0))) || any(greaterThanEqual(cell, ivec3(side)))) {",
            "uint at = POOLED_AT[pooled] + uint(cell.x + side * (cell.z + side * cell.y));",
            "uint word = carried[uint(carried_at[light].w) * CARRIED_WORDS + (at >> 2)];",
            "return float(word >> (8u * (at & 3u)) & 255u);",
        ];

        /// A carried light's level at `cell` of its copy pooled `pooled` steps coarser than every voxel
        /// (0 the grid itself), counted from the copy's first cell, and 0 past the copy: `carried.h`'s
        /// `carried_cell`.
        fn carried_cell(words: &[u32], pooled: usize, cell: [i32; 3]) -> f32 {
            let side = POOLED_SIDES[pooled];
            if cell.iter().any(|&c| !(0..side as i32).contains(&c)) {
                return 0.0;
            }
            let [x, y, z] = cell.map(|c| c as usize);
            let at = POOLED_AT[pooled] + x + side * (z + side * y);
            (words[at >> 2] >> (8 * (at & 3)) & 255) as f32
        }

        /// GLSL's `mix`.
        fn mix_of(a: f32, b: f32, t: f32) -> f32 {
            a * (1.0 - t) + b * t
        }

        fn less(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
            std::array::from_fn(|k| a[k] - b[k])
        }

        const CARRIED_REACH_C: [&str; 6] = [
            "if (bytes[x + SIDE * (z + SIDE * y)] == 0) {",
            "high[axis] = at[axis] > high[axis] ? at[axis] : high[axis];",
            "along += at[axis] > CENTRE ? at[axis] - CENTRE - 1 : CENTRE - at[axis];",
            "if ((lights->live >> slot & 1) == 0 || reach[6] < 0) {",
            "seen.reach[count][axis] = (float)(at[axis] + MORK_CARRIED_GRID_SIDE / 2) + 0.5f;",
            "seen.reach[count][3] = (float)reach[6];",
        ];

        /// A grid's reach, from its corner: the box of its lit voxels, low then past high, and the most
        /// voxels a lit one is from the grid's centre along the axes, -1 when none is lit. `carried.c`'s
        /// `carried_reach`, which finds them from the lattice's lit points, and the light left unlisted
        /// when it lights nothing.
        struct Reach {
            low: [i32; 3],
            high: [i32; 3],
            radius: i32,
        }

        const CENTRE: i32 = CARRIED_GRID_SIDE as i32 / 2;

        fn reach_of(bytes: &[u8]) -> Reach {
            let side = CARRIED_LATTICE_SIDE as i32;
            let mut reach = Reach { low: [side; 3], high: [0; 3], radius: -1 };
            for y in 0..side {
                for z in 0..side {
                    for x in 0..side {
                        if bytes[(x + side * (z + side * y)) as usize] == 0 {
                            continue;
                        }
                        let at = [x, y, z];
                        reach.low = std::array::from_fn(|k| reach.low[k].min(at[k]));
                        reach.high = std::array::from_fn(|k| reach.high[k].max(at[k]));
                        // A point is as far as the nearer voxel it touches along each axis.
                        let along = |c: i32| if c > CENTRE { c - CENTRE - 1 } else { CENTRE - c };
                        reach.radius = reach.radius.max(at.map(along).iter().sum());
                    }
                }
            }
            reach
        }

        /// The voxel levels of a grid laid out as `carried_voxels` leaves them, at the voxel `v` from its
        /// lowest corner, 0 past the grid.
        fn voxel_level(voxels: &[u8], v: [i32; 3]) -> f32 {
            let side = CARRIED_GRID_SIDE as i32;
            if v.iter().any(|c| !(0..side).contains(c)) {
                return 0.0;
            }
            let [x, y, z] = v.map(|c| c as usize);
            f32::from(voxels[lattice_index(x, y, z)])
        }

        /// Whether a light of `reach` whose grid's lowest corner is `corner` is passed over at the point
        /// `p`, by reads whose voxels lie within `margin` of it along the axes together.
        fn passed_over(reach: &Reach, corner: [i32; 3], p: [f32; 3], margin: f32) -> bool {
            let centre: [f32; 3] = std::array::from_fn(|k| (corner[k] + CENTRE) as f32 + 0.5);
            reach.radius < 0 || (0..3).map(|k| (p[k] - centre[k]).abs()).sum::<f32>() > reach.radius as f32 + margin
        }

        const CARRIED_LIGHT_GLSL: [&str; 25] = [
            "out_of[axis] = (v_face & 1u) == 1u ? 0.5 : -0.5;",
            "ivec3 normal = ivec3(sign(out_of));",
            "vec3 nudge = vec3(1.0 / 256.0);",
            "nudge[axis] = 0.0;",
            "ivec3 front = ivec3(floor(p + out_of - nudge));",
            "ivec3 beyond = ivec3(floor(p + out_of + nudge));",
            "int edge = 1 << coarse;",
            "vec3 r = p + out_of;",
            "ivec3 square = ivec3(floor(r));",
            "float gu = r[ua] - float(square[ua]), gv = r[va] - float(square[va]);",
            "float margin = coarse == 0 ? 4.0 : float(3 * edge) + 2.5;",
            "vec3 off = abs(p - carried_reach[i].xyz);",
            "if (off.x + off.y + off.z > carried_reach[i].w + margin) {",
            "ivec3 at = square - corner;",
            "at[axis] += (v_face & 1u) == 1u ? 0 : 1;",
            "float c00 = carried_cell(i, 0, at), c10 = carried_cell(i, 0, at + du);",
            "float c01 = carried_cell(i, 0, at + dv), c11 = carried_cell(i, 0, at + du + dv);",
            "level = mix(mix(c00, c10, gu), mix(c01, c11, gu), gv);",
            "ivec3 cell = (front >> coarse) - first;",
            "ivec3 across = (beyond >> coarse) - first;",
            "ivec3 behind = ((front - normal) >> coarse) - first - cell;",
            "level = max(carried_cell(i, coarse, cell), carried_cell(i, coarse, cell + behind));",
            "level = max(level, max(carried_cell(i, coarse, cell_u), carried_cell(i, coarse, cell_u + behind)));",
            "level = max(level, max(carried_cell(i, coarse, cell_v), carried_cell(i, coarse, cell_v + behind)));",
            "level = max(level, max(carried_cell(i, coarse, across), carried_cell(i, coarse, across + behind)));",
        ];

        /// How lit a carried light of `reach` whose grid's lowest corner is `corner` draws the point `p`,
        /// in world voxels, of a face `face` of a quad meshed `coarse` steps coarser than every voxel:
        /// `terrain.c`'s `carried_light` for one light.
        fn pictured_carried(
            words: &[u32],
            reach: &Reach,
            corner: [i32; 3],
            face: usize,
            coarse: usize,
            p: [f32; 3],
        ) -> f32 {
            let (axis, ua, va) = AXES[face / 2];
            let mut out_of = [0.0; 3];
            out_of[axis] = if face % 2 == 1 { 0.5 } else { -0.5 };
            let normal = out_of.map(|c: f32| if c == 0.0 { 0 } else { c.signum() as i32 });
            let mut nudge = [1.0 / 256.0; 3];
            nudge[axis] = 0.0;
            let front: [i32; 3] = std::array::from_fn(|k| (p[k] + out_of[k] - nudge[k]).floor() as i32);
            let beyond: [i32; 3] = std::array::from_fn(|k| (p[k] + out_of[k] + nudge[k]).floor() as i32);
            let margin = if coarse == 0 { 4.0 } else { (3 << coarse) as f32 + 2.5 };
            if passed_over(reach, corner, p, margin) {
                return 0.0;
            }
            if coarse == 0 {
                let r: [f32; 3] = std::array::from_fn(|k| p[k] + out_of[k]);
                let square = r.map(|c| c.floor() as i32);
                let (gu, gv) = (r[ua] - square[ua] as f32, r[va] - square[va] as f32);
                // The lattice points at the square's corners, on the face's plane.
                let mut at = less(square, corner);
                at[axis] += i32::from(face.is_multiple_of(2));
                let point = |du: i32, dv: i32| {
                    let mut c = at;
                    c[ua] += du;
                    c[va] += dv;
                    carried_cell(words, 0, c)
                };
                return mix_of(mix_of(point(0, 0), point(1, 0), gu), mix_of(point(0, 1), point(1, 1), gu), gv);
            }
            let first = corner.map(|c| c >> coarse);
            let cell = less(front.map(|c| c >> coarse), first);
            let across = less(beyond.map(|c| c >> coarse), first);
            let behind = less(less(less(front, normal).map(|c| c >> coarse), first), cell);
            let read = |c: [i32; 3]| {
                carried_cell(words, coarse, c).max(carried_cell(
                    words,
                    coarse,
                    std::array::from_fn(|k| c[k] + behind[k]),
                ))
            };
            let mut level = read(cell);
            if cell != across {
                let (mut cell_u, mut cell_v) = (cell, cell);
                cell_u[ua] = across[ua];
                cell_v[va] = across[va];
                level = level.max(read(cell_u)).max(read(cell_v)).max(read(across));
            }
            level
        }

        /// A carried light's voxels, as `carried_voxels` leaves them, and its bytes as published, pooled
        /// and as a lattice: the grid's levels any from 0 to `MAX_LIGHT` by `salt` within `radius` voxels
        /// of its centre along the axes and, short of the whole grid, above a floor below the centre, as
        /// a light by a wall lights; 0 elsewhere.
        fn rough_grid(corner: VoxelPos, salt: u32, radius: i32) -> (Vec<u8>, Vec<u8>) {
            let side = CARRIED_GRID_SIDE as i32;
            let floor = if radius >= 3 * CENTRE { 0 } else { CENTRE - radius / 2 };
            let mut voxels = vec![0; CARRIED_LIGHT_BYTES];
            for at in (0..side).flat_map(|y| (0..side).flat_map(move |z| (0..side).map(move |x| [x, y, z]))) {
                if at[1] < floor || at.iter().map(|c| (c - CENTRE).abs()).sum::<i32>() > radius {
                    continue;
                }
                let i = lattice_index(at[0] as usize, at[1] as usize, at[2] as usize);
                let h = (i as u32 ^ salt).wrapping_mul(0x9e37_79b1);
                voxels[i] = ((h ^ h >> 16) % (u32::from(MAX_LIGHT) + 1)) as u8;
            }
            (voxels.clone(), published(corner, voxels))
        }

        /// The bytes a light job publishes of voxels laid out as `carried_voxels` leaves them.
        fn published(corner: VoxelPos, mut bytes: Vec<u8>) -> Vec<u8> {
            pool(corner, &mut bytes);
            raise_to_lattice(&mut bytes);
            bytes
        }

        /// Every voxel of a grid, the whole of it lit.
        const WHOLE: i32 = 3 * CENTRE;

        #[test]
        fn a_face_a_carried_light_reaches_is_no_darker_than_its_grid_in_front_of_it() {
            // Points across each unit square of a face, or each cell's square of a coarse one, its
            // edges among them, where the square meets the next and the voxel in front may be another.
            const ACROSS: [f32; 5] = [0.0, 0.05, 0.5, 0.95, 1.0];
            // Grids meeting the chunk at a corner, across it and along an edge, by levels that jump,
            // whole or lit only near their centre: the rule holds of any grid, not only of those a
            // flood makes, and a light passed over is one that lights nothing there.
            const GRIDS: [([i32; 3], i32); 5] = [
                ([-20, -3, 9], WHOLE),
                ([-6, -6, -6], WHOLE),
                ([7, -25, 2], WHOLE),
                ([-10, -10, -4], 5),
                ([-3, -14, -8], 8),
            ];
            // How many squares a grid lights, in every scene.
            let mut reached = [0usize; GRIDS.len()];
            for (seed, centre) in scenes() {
                let (volume, _) = generated(seed, centre);
                let first = [centre.x << SHIFT, centre.y << SHIFT, centre.z << SHIFT];
                for (k, (offset, radius)) in GRIDS.into_iter().enumerate() {
                    let corner = VoxelPos::new(first[0] + offset[0], first[1] + offset[1], first[2] + offset[2]);
                    let at = [corner.x, corner.y, corner.z];
                    let (voxels, bytes) = rough_grid(corner, k as u32, radius);
                    let reach = reach_of(&bytes);
                    let words = words(&bytes);
                    let grid = |v: [i32; 3]| voxel_level(&voxels, less(v, at));
                    let reached = &mut reached[k];
                    for level in 0..=COARSE_LEVELS {
                        let edge = 1 << level;
                        for quad in meshed(&volume, level) {
                            let (axis, ua, va) = AXES[quad.face() / 2];
                            let (w, h) = quad.size();
                            let squares = (0..h).step_by(edge).flat_map(|v| (0..w).step_by(edge).map(move |u| (u, v)));
                            for (u, v) in squares {
                                // The voxels whose light the square stands for: the one in front of it,
                                // or every voxel of the cells it and the cell in front hold.
                                let mut square: [i32; 3] = std::array::from_fn(|k| first[k] + quad.origin()[k] as i32);
                                square[ua] += u as i32;
                                square[va] += v as i32;
                                let (mut front, mut own) = (square, square);
                                if quad.face() % 2 == 1 {
                                    own[axis] -= 1;
                                } else {
                                    front[axis] -= 1;
                                }
                                let lit = if level == 0 {
                                    grid(front)
                                } else {
                                    let cells =
                                        [own, front].map(|v| v.map(|c| c.div_euclid(edge as i32) * edge as i32));
                                    cells
                                        .iter()
                                        .flat_map(|cell| {
                                            (0..edge as i32).flat_map(move |y| {
                                                (0..edge as i32).flat_map(move |z| {
                                                    (0..edge as i32)
                                                        .map(move |x| [cell[0] + x, cell[1] + y, cell[2] + z])
                                                })
                                            })
                                        })
                                        .map(grid)
                                        .fold(0.0, f32::max)
                                };
                                *reached += usize::from(lit > 0.0);
                                for (fu, fv) in
                                    ACROSS.into_iter().flat_map(|fu| ACROSS.into_iter().map(move |fv| (fu, fv)))
                                {
                                    let mut p = square.map(|c| c as f32);
                                    p[ua] += fu * edge as f32;
                                    p[va] += fv * edge as f32;
                                    let drawn = pictured_carried(&words, &reach, at, quad.face(), level, p);
                                    assert!(
                                        drawn >= lit,
                                        "{centre:?} grid {k} level {level} {quad:?} at {p:?}: {drawn} < {lit}"
                                    );
                                }
                            }
                        }
                    }
                }
            }
            // Each grid lights faces somewhere, so no grid passes for lighting none.
            assert!(reached.iter().all(|&squares| squares > 0), "every grid reaches faces: {reached:?}");
        }

        /// The steps a carried light drew across a face of every voxel, which made night read janky
        /// (task/night-tune DESIGN): the light is continuous where two squares meet, so it changes
        /// only by blending, and fades to nothing across the voxel past the last one lit.
        #[test]
        fn a_face_of_every_voxel_is_lit_without_a_step_where_its_squares_meet() {
            let (_, rough) = rough_grid(VoxelPos::new(0, 0, 0), 21, WHOLE);
            let (reach, rough) = (reach_of(&rough), words(&rough));
            let side = CARRIED_GRID_SIDE as i32;
            // A floor (+y) and a wall (-x) through the grid, at each voxel's edge, approached from
            // either side.
            for (face, plane) in [(3, CENTRE), (0, CENTRE + 2)] {
                let (axis, ua, va) = AXES[face / 2];
                for edge in -1..=side {
                    for step in 0..side * 8 {
                        let mut p = [0.0; 3];
                        p[axis] = plane as f32;
                        p[va] = step as f32 / 8.0;
                        let (mut before, mut after) = (p, p);
                        // Past the reach of the edge's own nudge, and near enough that a blend between
                        // levels at most MAX_LIGHT apart moves less than the bound.
                        before[ua] = edge as f32 - 0.01;
                        after[ua] = edge as f32;
                        let (a, b) = (
                            pictured_carried(&rough, &reach, [0; 3], face, 0, before),
                            pictured_carried(&rough, &reach, [0; 3], face, 0, after),
                        );
                        assert!((a - b).abs() <= 0.16, "face {face} at {after:?}: {a} then {b}");
                    }
                }
            }
            // A light of one lit voxel fades to nothing across the voxels around it.
            let (reach, one) = lit_voxel(CENTRE);
            let centre = CENTRE as f32;
            let at = |u: f32| pictured_carried(&one, &reach, [0; 3], 3, 0, [u, centre, centre + 0.5]);
            assert_eq!(at(centre + 0.5), 8.0, "the lit voxel's middle");
            assert!(at(centre - 0.5) > 0.0 && at(centre - 0.5) < 8.0, "fading over the voxel before it");
            assert_eq!(at(centre - 1.0), 0.0, "and nothing a voxel past it");
        }

        /// The reach and the words of a light of one voxel lit, at level 8, `y` up from its grid's
        /// lowest corner and in the middle of the grid on the other axes.
        fn lit_voxel(y: i32) -> (Reach, Vec<u32>) {
            let mut voxels = vec![0; CARRIED_LIGHT_BYTES];
            voxels[lattice_index(CENTRE as usize, y as usize, CENTRE as usize)] = 8;
            let bytes = published(VoxelPos::new(0, 0, 0), voxels);
            (reach_of(&bytes), words(&bytes))
        }

        /// A lattice point holds the brightest of the voxels around it, the mesh's corner, but for the
        /// voxels behind a face: where open air past a slab's edge is lit, a face of the slab is lit by it
        /// too, over the one square the voxel's corners reach and no farther.
        #[test]
        fn a_voxel_lit_behind_a_face_lights_it_across_one_square_and_no_farther() {
            let (reach, behind) = lit_voxel(CENTRE);
            let centre = CENTRE as f32;
            // The +y face just above the lit voxel, whose front voxel is the unlit one over it.
            let above = |u: f32| pictured_carried(&behind, &reach, [0; 3], 3, 0, [u, centre + 1.0, centre + 0.5]);
            assert_eq!(above(centre + 0.5), 8.0, "over the lit voxel, from behind the face");
            assert!(above(centre - 0.5) > 0.0, "fading across the square beside it");
            assert_eq!(above(centre - 1.0), 0.0, "and nothing a voxel past that");
            // The -y face just below it, the other way up.
            let below = |u: f32| pictured_carried(&behind, &reach, [0; 3], 2, 0, [u, centre, centre + 0.5]);
            assert_eq!(below(centre + 0.5), 8.0, "under the lit voxel, from behind the face");
            assert_eq!(below(centre - 1.0), 0.0, "and nothing a voxel past it");
        }

        const CARRIED_AT_POINT_GLSL: [&str; 7] = [
            "vec3 off = abs(p - carried_reach[i].xyz);",
            "if (off.x + off.y + off.z > carried_reach[i].w + 4.5) {",
            "vec3 f = p - vec3(b);",
            "c[k] = carried_cell(i, 0, b + ivec3(k & 1, k >> 2, (k >> 1) & 1));",
            "float low = mix(mix(c[0], c[1], f.x), mix(c[2], c[3], f.x), f.z);",
            "float high = mix(mix(c[4], c[5], f.x), mix(c[6], c[7], f.x), f.z);",
            "return mix(low, high, f.y);",
        ];

        /// `actors_render.c`'s `carried_at_point` and the test it is asked after: a carried light's level
        /// at `p`, in voxels from its grid's lowest corner.
        fn carried_at_point(words: &[u32], reach: &Reach, p: [f32; 3]) -> f32 {
            if passed_over(reach, [0; 3], p, 4.5) {
                return 0.0;
            }
            let b = p.map(|c| c.floor() as i32);
            let f: [f32; 3] = std::array::from_fn(|k| p[k] - b[k] as f32);
            let c: [f32; 8] = std::array::from_fn(|k| {
                carried_cell(words, 0, [b[0] + (k & 1) as i32, b[1] + (k >> 2) as i32, b[2] + ((k >> 1) & 1) as i32])
            });
            let low = mix_of(mix_of(c[0], c[1], f[0]), mix_of(c[2], c[3], f[0]), f[2]);
            let high = mix_of(mix_of(c[4], c[5], f[0]), mix_of(c[6], c[7], f[0]), f[2]);
            mix_of(low, high, f[1])
        }

        #[test]
        fn an_actor_is_drawn_no_darker_than_a_carried_light_lights_the_voxel_it_shows() {
            for (salt, radius) in [(11, WHOLE), (12, 6)] {
                let (voxels, bytes) = rough_grid(VoxelPos::new(-7, 3, -30), salt, radius);
                let (reach, words) = (reach_of(&bytes), words(&bytes));
                let span = (CARRIED_GRID_SIDE as u32 + 2) * 100;
                for i in 0..20_000u32 {
                    let h = i.wrapping_mul(0x9e37_79b1);
                    // Points over the grid and a voxel past it, a few hundredths of a voxel apart, edges
                    // and centres among them.
                    let p = [h % 3109, (h >> 11) % 3109, (h >> 22) % 997].map(|c| (c % span) as f32 / 100.0 - 1.0);
                    let voxel = p.map(|c| c.floor() as i32);
                    // Blending equal levels may round a hair below them.
                    assert!(carried_at_point(&words, &reach, p) >= voxel_level(&voxels, voxel) - 1e-4, "at {p:?}");
                }
            }
        }

        const BRIGHTNESS_GLSL: [&str; 2] =
            ["#define SKY_GAMMA 2.2f", "return level > 0.0 ? pow(min(level / curve.z, 1.0), curve.x) : 0.0;"];

        /// The light curve's `brightness` (client/src/sky.h) under a curve of `exponent`.
        fn brightness(exponent: f32, level: f32) -> f32 {
            if level > 0.0 { (level / f32::from(MAX_LIGHT)).min(1.0).powf(exponent) } else { 0.0 }
        }

        /// The picture's encoded light in each channel of the sources `(level, colour)`, as `terrain.c` and
        /// `actors_render.c` draw them: the brightest level's encoded brightness, in the hue `carried_tint`
        /// gathers.
        fn gathered(curve: f32, sources: &[(f32, [f32; 3])]) -> [f32; 3] {
            let encoded = |level| brightness(curve, level).powf(1.0 / 2.2);
            let (mut tint, mut most) = ([0.0f32; 3], 0.0f32);
            for &(level, colour) in sources.iter().filter(|(level, _)| *level > 0.0) {
                tint = std::array::from_fn(|c| tint[c].max(colour[c] * encoded(level)));
                most = most.max(encoded(level));
            }
            let level = sources.iter().map(|(level, _)| *level).fold(0.0, f32::max);
            tint.map(|t| if most > 0.0 { encoded(level) * t / most } else { 0.0 })
        }

        const GATHERED_GLSL: [&str; 4] = [
            "if (level > 0.0) {",
            "float encoded = pow(brightness(curve, level), 1.0 / GAMMA);",
            "tint = max(tint, colour * encoded);",
            "most = max(most, encoded);",
        ];
        const GATHERED_TERRAIN_GLSL: [&str; 6] = [
            "float level = max(max(sky_level, v_light.y), carried);",
            "lit = lit_hue(lit, tint / most);",
            "if (i > 0 && carried_colour[i] != carried_colour[i - 1]) {",
            "carried_tint(tint, most, curve, run, carried_colour[i - 1].rgb);",
            "run = max(run, level);",
            "carried_tint(tint, most, curve, run, carried_colour[carried_count.x - 1].rgb);",
        ];
        const GATHERED_ACTORS_GLSL: [&str; 6] = [
            "level = max(level, carried);",
            "vec3 hue = most > 0.0 ? tint / most : vec3(0.0);",
            "if (i > 0 && carried_colour[i] != carried_colour[i - 1]) {",
            "carried_tint(tint, most, curve, run, carried_colour[i - 1].rgb);",
            "run = max(run, carried);",
            "carried_tint(tint, most, curve, run, carried_colour[max(carried_count.x - 1, 0)].rgb);",
        ];
        /// `carried.c` lists the lights by colour, so that each colour's run is gathered once.
        const LISTED_BY_COLOUR_C: [&str; 2] = [
            "for (int32_t j = i; j > 0 && listed_after(&seen, j - 1, j); j--) {",
            "return seen->colour[a][channel] > seen->colour[b][channel];",
        ];

        #[test]
        fn the_copies_stand_for_the_shaders_as_they_are_written() {
            let sources: [(&str, &str, &[&str]); 11] = [
                ("sky.h", SKY_H, &SKY_LIT_GLSL),
                ("sky.c", SKY_C, &SKY_FLOOR_C),
                ("carried.h", CARRIED_H, &CARRIED_CELL_GLSL),
                ("carried.c", CARRIED_C, &CARRIED_REACH_C),
                ("terrain.c", TERRAIN_C, &CARRIED_LIGHT_GLSL),
                ("actors_render.c", ACTORS_RENDER_C, &CARRIED_AT_POINT_GLSL),
                ("sky.h", SKY_H, &BRIGHTNESS_GLSL),
                ("carried.h", CARRIED_H, &GATHERED_GLSL),
                ("terrain.c", TERRAIN_C, &GATHERED_TERRAIN_GLSL),
                ("actors_render.c", ACTORS_RENDER_C, &GATHERED_ACTORS_GLSL),
                ("carried.c", CARRIED_C, &LISTED_BY_COLOUR_C),
            ];
            for (name, source, lines) in sources {
                for line in lines {
                    assert!(source.contains(line), "client/src/{name} no longer says `{line}`: change its copy here");
                }
            }
        }

        #[test]
        fn the_sources_are_gathered_channel_by_channel_and_a_dimmer_one_adds_nothing() {
            let white = [1.0; 3];
            let glowstick = [98.0 / 255.0, 1.0, 129.0 / 255.0];
            let moon = [0.55, 0.65, 1.0];
            for curve in [2.2, 1.5, 1.0, 3.0] {
                let encoded = |level| brightness(curve, level).powf(1.0 / 2.2);
                for (sky, block, carried) in
                    [(15.0, 0.0, 8.0), (4.0, 0.0, 8.0), (4.9, 3.0, 2.5), (0.0, 0.0, 8.0), (10.6, 12.0, 14.0)]
                {
                    let sources = [(sky, moon), (block, white), (carried, glowstick)];
                    let drawn = gathered(curve, &sources);
                    // Each source is drawn no darker in any channel than it alone would be.
                    for (level, colour) in sources {
                        for c in 0..3 {
                            assert!(drawn[c] >= colour[c] * encoded(level) - 1e-6, "{curve:?} {sources:?} channel {c}");
                        }
                    }
                    // A carried light no brighter than white light that is there changes nothing.
                    let unlit = gathered(curve, &[(sky, white), (block, white)]);
                    let lit = gathered(curve, &[(sky, white), (block, white), (carried, glowstick)]);
                    if carried <= sky.max(block) {
                        assert_eq!(lit, unlit, "{curve:?} {sources:?}");
                    } else {
                        let brighter = encoded(carried) > encoded(sky.max(block));
                        assert_eq!(lit[1] > unlit[1], brighter, "a brighter one shows: {curve:?} {sources:?}");
                    }
                }
            }
            // No light at all draws black, whatever the hue.
            assert_eq!(gathered(2.2, &[(0.0, white), (0.0, glowstick)]), [0.0; 3]);
            // A run of lights of one colour, gathered once at its brightest level as the shaders
            // gather it, draws what gathering each light draws.
            for curve in [2.2, 1.5, 3.0] {
                for levels in [[3.0, 7.0, 5.0], [0.0, 2.0, 0.0], [8.0, 8.0, 1.0], [0.0, 0.0, 0.0]] {
                    let mut each = vec![(4.0, moon)];
                    each.extend(levels.map(|level| (level, glowstick)));
                    let brightest = levels.into_iter().fold(0.0, f32::max);
                    let once = gathered(curve, &[(4.0, moon), (brightest, glowstick)]);
                    assert_eq!(gathered(curve, &each), once, "{curve:?} {levels:?}");
                }
            }
        }
    }

    #[test]
    fn a_quad_keeps_what_it_was_made_of() {
        let corners = [
            Corner { light: 0xf3, ao: 3 },
            Corner { light: 0x01, ao: 0 },
            Corner { light: 0x7a, ao: 2 },
            Corner { light: 0, ao: 1 },
        ];
        // A round trip alone would let both Rust sides move while the shader still reads the
        // old layout. Pin its reads and the same three words with distinct corners and extents.
        let shader = include_str!("../../../client/src/terrain.c");
        for read in [
            "uint shape = quads[at];",
            "uint look = quads[at + 1u];",
            "uint light = quads[at + 2u];",
            "uint face = shape >> 15 & 7u;",
            "uvec3(shape & 31u, shape >> 5 & 31u, shape >> 10 & 31u)",
            "(shape >> 18 & 15u) + 1u",
            "(shape >> 22 & 15u) + 1u",
            "uint lit = light >> (8u * k);",
            "float(lit >> 4 & 15u), float(lit & 15u), float(look >> (16u + 2u * k) & 3u)",
            "v_block = look & 0xffffu | (look >> 24) << 16;",
        ] {
            assert!(shader.contains(read), "terrain.c no longer reads `{read}`");
        }
        for level in 0..=COARSE_LEVELS {
            let quad = Quad::new(Grid::coarse(level), [16, 0, 7], 5, (16, 3), 300, corners);
            assert_eq!(quad.0, [0x00be_9c10, 0x0063_012c | (level as u32) << 24, 0x007a_01f3]);
            let made = (quad.origin(), quad.face(), quad.size(), quad.block(), quad.level());
            assert_eq!(made, ([16, 0, 7], 5, (16, 3), 300, level));
            assert_eq!((0..4).map(|k| quad.corner(k)).collect::<Vec<_>>(), corners);
        }
    }
}
