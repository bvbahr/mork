//! A chunk's mesh, made from its lit neighbourhood into neutral quads: no GPU types, the client
//! picks its own formats (D-WAITJHUJJGGWCIPM). A face is kept between a block and a neighbour that
//! is neither opaque nor the same block, with per-corner sky light, block light and ambient
//! occlusion. A ladder draws no face of its own cube but a panel on its wall and, atop its run, a top
//! (`Mesher::ladders`). Every face is a quad of its own, never merged with a neighbour's: a long merged edge
//! would pass the corners of the smaller quads beside it, and where the rasteriser snaps the two
//! apart a sliver of the clear colour shows between them.
//!
//! A corner's light is the brightest of the open voxels in front of the face around that corner,
//! never their average. Every corner of a face is so at least as bright as the voxel in front of
//! it, which is where the sim is to read the face's light, and so is any blend of the corners: a face
//! is never drawn darker than the sim (D-DN5S2O3ILYK6OQWP).

use std::ops::Range;

use super::block::{AIR, Facing, MORK_BLOCK_KINDS, MorkBlockId};
use super::coords::{EDGE, VOLUME, local_xyz};
use super::light::{CENTRE, LightVolume, SIDE, volume_index};
use super::slope::{Diagonal, POINT_ONE, RISE_ONE, Slope};

/// The most quads a chunk's mesh can have: every block showing all six faces, as in a 3D
/// checkerboard of two different see-through blocks, since `shows` keeps a face between them. A
/// coarse mesh has fewer cells than the chunk has voxels, so no more quads.
///
/// The bound is what `shows` allows rather than a cap the mesher enforces: a worker's scratch is
/// sized from it once (D-PSG42SGCEEZ762OS), at 12 bytes a quad about 288 KiB a worker, while a cap
/// would leave a chunk content can build without its mesh.
pub const MAX_QUADS: usize = VOLUME * 6;

/// One quad, packed into three words the client's shader unpacks:
/// - `0`: the voxel it is a face of, a coarse cell's low one, x, y and z 4 bits each; the block,
///   11 bits; each corner's ambient occlusion, 2 bits each (0 darkest, 3 open); then `ANTI`.
/// - `1`: the field, 28 bits; the face, 3 bits (in `-x, +x, -y, +y, -z, +z` order); then `SLOPED`.
/// - `2`: each corner's light, a byte each (`light::Light`).
///
/// The field is a slope's rises where `SLOPED` is set. Elsewhere it is the steps coarser than every
/// voxel its mesh was made at, 2 bits (0 for every voxel), by which the shader lights a coarse face
/// from the cells a carried light is pooled at; then `LADDER_BIT`, `RUNGS_ALONG_Z_BIT`,
/// `JOINED_LOW_BIT` and `JOINED_HIGH_BIT`. A slope's rises set those bits too, so the field is read
/// only through `Quad::field`.
///
/// A quad is one cell wide, so its size is its level's, and it lies on the side of its voxel that
/// its face points to, a ladder's panel on the opposite one. Corners go round the face
/// counter-clockwise in its (u, v) plane, u × v along the axis: (0, 0), (w, 0), (w, h), (0, h). The
/// axes are (y, z) for an x face, (z, x) for y and (x, y) for z.
///
/// Two quads are sloped, and both are of the open voxel over the ground, in which the slope lies
/// whole, with the ground's block. Each corner stands its rise above that voxel's floor, in
/// `RISE_ONE`ths, 7 bits a corner in the quad's own corner order. A top (`+y`) is the ground's top
/// face lifted, split along its corners 0 and 2, or with `ANTI` along 1 and 3. A riser is the side
/// face toward the voxel across, its two lower corners at 0 and its two upper ones at a lifted
/// edge's rises.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Quad(pub [u32; 3]);

const BLOCK_SHIFT: u32 = 12;
const BLOCK_MASK: u32 = (1 << 11) - 1;
const AO_SHIFT: u32 = 23;
const FACE_SHIFT: u32 = 28;
const SLOPED: u32 = 1 << 31;
const LEVEL_MASK: u32 = 3;
/// Says a sloped top is split along its corners 1 and 3, the model's `Anti`.
const ANTI: u32 = 1 << 31;
const RISE_BITS: u32 = 7;
/// The model's corner (`Slope::rises`) at each of a top's corners.
const TOP_CORNERS: [usize; 4] = [0, 1, 3, 2];

const _: () = assert!(RISE_ONE < 1 << RISE_BITS, "a corner's bits hold a whole voxel's rise");

const _: () = assert!(MORK_BLOCK_KINDS <= BLOCK_MASK as usize + 1, "a quad holds any block's id");

/// Marks a ladder's face, its panel or its run's top, which is paged apart (`session::paged`) for
/// the client's ladders' pipeline: it cuts the rungs, and draws a panel, which lies on its wall's
/// plane, a gap off the wall.
pub(crate) const LADDER_BIT: u32 = 1 << 2;

/// Says a ladder face's rungs lie along z, else along x: across the ladder, which a top's own axes
/// do not tell.
const RUNGS_ALONG_Z_BIT: u32 = 1 << 3;

/// Say a ladder of this face's facing adjoins its voxel across the ladder, toward the lower and the
/// higher coordinate: no rail is drawn on that side, so that ladders side by side read as one wide
/// ladder.
const JOINED_LOW_BIT: u32 = 1 << 4;
const JOINED_HIGH_BIT: u32 = 1 << 5;

/// What a quad's field says it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Face {
        level: usize,
    },
    Ladder {
        rungs_along: usize,
    },
    /// Each corner's rise, in the quad's corner order.
    Slope {
        rises: [u8; 4],
    },
}

/// Each face's normal axis and the two axes it spans, u × v along the normal.
pub const AXES: [(usize, usize, usize); 3] = [(0, 1, 2), (1, 2, 0), (2, 0, 1)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corner {
    pub light: u8,
    pub ao: u8,
}

impl Quad {
    fn new(grid: Grid, voxel: [usize; 3], face: usize, block: MorkBlockId, corners: [Corner; 4]) -> Self {
        let position = (voxel[0] | voxel[1] << 4 | voxel[2] << 8) as u32;
        let ao = corners.iter().enumerate().fold(0, |ao, (k, c)| ao | u32::from(c.ao) << (2 * k));
        let light = corners.iter().enumerate().fold(0, |light, (k, c)| light | u32::from(c.light) << (8 * k));
        let shape = position | u32::from(block) << BLOCK_SHIFT | ao << AO_SHIFT;
        Self([shape, grid.edge.trailing_zeros() | (face as u32) << FACE_SHIFT, light])
    }

    /// A sloped top in the open voxel `voxel`, over ground of `block`; its corners' light and
    /// occlusion are `slope_corners`'.
    pub fn top(voxel: [usize; 3], block: MorkBlockId, slope: Slope, corners: [Corner; 4]) -> Self {
        let anti = if slope.diagonal == Diagonal::Anti { ANTI } else { 0 };
        let flat = Self::new(Grid::FINE, voxel, 3, block, corners);
        Self([flat.0[0] | anti, flat.0[1], flat.0[2]]).sloped(TOP_CORNERS.map(|corner| slope.rises[corner]))
    }

    /// The riser of the open voxel `voxel` toward `face`, a side, under a lifted edge whose two
    /// corners stand `rises`, the one lower along the edge first.
    pub fn riser(voxel: [usize; 3], face: usize, block: MorkBlockId, rises: [u8; 2], corners: [Corner; 4]) -> Self {
        // An x face's axes are (y, z), a z face's (x, y).
        let rises = match face / 2 {
            0 => [0, rises[0], rises[1], 0],
            _ => [0, 0, rises[1], rises[0]],
        };
        Self::new(Grid::FINE, voxel, face, block, corners).sloped(rises)
    }

    fn sloped(self, rises: [u8; 4]) -> Self {
        let field = (0..4).fold(0, |field, k| field | u32::from(rises[k]) << (RISE_BITS * k as u32));
        Self([self.0[0], self.0[1] | SLOPED | field, self.0[2]])
    }

    /// The faces the quad is seen from, a bit each: its own, and for a sloped top each side either
    /// of its triangles tilts toward.
    pub fn facings(self) -> u32 {
        let own = 1 << self.face();
        let Field::Slope { rises } = self.field() else {
            return own;
        };
        if self.face() != 3 {
            return own;
        }
        let mut model = [0; 4];
        for (corner, rise) in TOP_CORNERS.into_iter().zip(rises) {
            model[corner] = rise;
        }
        let anti = self.0[0] & ANTI != 0;
        let diagonal = if anti { Diagonal::Anti } else { Diagonal::Main };
        let slope = Slope { rises: model, diagonal };
        // A point inside each triangle.
        let points = if anti { [(0, 0), (POINT_ONE, POINT_ONE)] } else { [(0, POINT_ONE), (POINT_ONE, 0)] };
        points.into_iter().fold(own, |mask, (u, v)| {
            let [x, _, z] = slope.plane_at(u, v).normal;
            let toward = |tilt: i32, low: u32| match tilt.signum() {
                -1 => 1 << low,
                1 => 1 << (low + 1),
                _ => 0,
            };
            mask | toward(x, 0) | toward(z, 4)
        })
    }

    /// The quad as a face of a ladder facing `facing`, joined to a ladder across it on the sides
    /// `joined` says, the lower coordinate's first.
    fn of_ladder(self, facing: Facing, joined: [bool; 2]) -> Self {
        let along_z = if rungs_axis(facing) == 2 { RUNGS_ALONG_Z_BIT } else { 0 };
        let low = if joined[0] { JOINED_LOW_BIT } else { 0 };
        let high = if joined[1] { JOINED_HIGH_BIT } else { 0 };
        Self([self.0[0], self.0[1] | LADDER_BIT | along_z | low | high, self.0[2]])
    }

    fn field(self) -> Field {
        let bits = self.0[1];
        if bits & SLOPED != 0 {
            let rise = |k| (bits >> (RISE_BITS * k as u32) & ((1 << RISE_BITS) - 1)) as u8;
            Field::Slope { rises: std::array::from_fn(rise) }
        } else if bits & LADDER_BIT != 0 {
            Field::Ladder { rungs_along: if bits & RUNGS_ALONG_Z_BIT != 0 { 2 } else { 0 } }
        } else {
            Field::Face { level: (bits & LEVEL_MASK) as usize }
        }
    }

    /// Whether the quad is a ladder's face, which the client draws apart (`session::page_header`).
    pub fn is_ladder(self) -> bool {
        matches!(self.field(), Field::Ladder { .. })
    }

    /// The axis the rungs lie along, if the quad is a ladder's face.
    pub fn rungs_along(self) -> Option<usize> {
        match self.field() {
            Field::Ladder { rungs_along } => Some(rungs_along),
            Field::Face { .. } | Field::Slope { .. } => None,
        }
    }

    /// Corner 0's chunk-local position on the voxel lattice, a sloped top's at its voxel's floor,
    /// which its rise is counted from.
    pub fn origin(self) -> [usize; 3] {
        let bits = self.0[0] as usize;
        let mut origin = [bits & 15, bits >> 4 & 15, bits >> 8 & 15];
        let (axis, positive) = (self.face() / 2, self.face() % 2 == 1);
        let panel = self.is_ladder() && axis != 1;
        let lifted = axis == 1 && matches!(self.field(), Field::Slope { .. });
        if positive != panel && !lifted {
            origin[axis] += self.size().0;
        }
        origin
    }

    pub fn face(self) -> usize {
        (self.0[1] >> FACE_SHIFT & 7) as usize
    }

    pub fn size(self) -> (usize, usize) {
        let edge = 1 << self.level();
        (edge, edge)
    }

    pub fn block(self) -> MorkBlockId {
        (self.0[0] >> BLOCK_SHIFT & BLOCK_MASK) as MorkBlockId
    }

    /// The steps coarser than every voxel its mesh was made at (`Mesher::mesh_coarse`), 0 for every voxel.
    pub fn level(self) -> usize {
        match self.field() {
            Field::Face { level } => level,
            Field::Ladder { .. } | Field::Slope { .. } => 0,
        }
    }

    pub fn corner(self, k: usize) -> Corner {
        Corner { light: (self.0[2] >> (8 * k)) as u8, ao: (self.0[0] >> (AO_SHIFT + 2 * k as u32) & 3) as u8 }
    }
}

/// What meshing keeps between chunks, made once so that meshing allocates nothing.
pub struct Mesher {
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

/// Whether the face of `voxel`'s cube towards `front` is seen: a ladder has none.
fn shows(volume: &LightVolume, voxel: usize, front: usize) -> bool {
    let block = volume.id(voxel);
    block != AIR && volume.ladder(voxel).is_none() && !volume.opaque(front) && volume.id(front) != block
}

/// The axis a ladder's rungs lie along: across it, level.
fn rungs_axis(facing: Facing) -> usize {
    match facing.direction() {
        (2, _) => 0,
        _ => 2,
    }
}

/// The corners of a face seen from the open voxel `front`, the face's square spanning the volume
/// steps `du` and `dv`.
fn corners(volume: &LightVolume, front: usize, (du, dv): (isize, isize)) -> [Corner; 4] {
    let at = |v: usize, step: isize| v.wrapping_add_signed(step);
    let corner = |(cu, cv): (isize, isize)| {
        let (side_u, side_v) = (at(front, cu * du), at(front, cv * dv));
        let diagonal = at(side_u, cv * dv);
        let (ou, ov, od) = (volume.opaque(side_u), volume.opaque(side_v), volume.opaque(diagonal));
        let ao = if ou && ov { 0 } else { 3 - u8::from(ou) - u8::from(ov) - u8::from(od) };
        // The diagonal is seen round an open side only.
        let seen = [(side_u, !ou), (side_v, !ov), (diagonal, !(od || ou && ov))];
        let light = seen
            .into_iter()
            .filter(|(_, open)| *open)
            .fold(volume.light(front), |light, (q, _)| brighter(light, volume.light(q)));
        Corner { light, ao }
    };
    [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(corner)
}

/// The corners of a sloped top in the open voxel `voxel`, its corners standing `rises` in the
/// model's order (`Slope::rises`): each as a top face's over the ground, in the slope's own layer.
/// A corner lifted the whole way, under an open voxel, is also as bright as the layer above has it,
/// never less than in its own, and is occluded as that layer is, which is what stands over it.
pub fn slope_corners(volume: &LightVolume, voxel: usize, rises: [u8; 4]) -> [Corner; 4] {
    let (_, ua, va) = AXES[1];
    let mut lit = corners(volume, voxel, (STEP[ua], STEP[va]));
    let above = voxel.wrapping_add_signed(STEP[1]);
    if !volume.opaque(above) {
        let upper = corners(volume, above, (STEP[ua], STEP[va]));
        for (k, corner) in TOP_CORNERS.into_iter().enumerate() {
            if i32::from(rises[corner]) == RISE_ONE {
                lit[k] = Corner { light: brighter(lit[k].light, upper[k].light), ao: upper[k].ao };
            }
        }
    }
    lit
}

impl Mesher {
    pub fn new() -> Self {
        Self { cells: Vec::with_capacity(MAX_CELLS) }
    }

    /// Whether the centre chunk of `volume`, laid, has any face to draw: most chunks of a view
    /// distance are all air or buried, and need no light.
    pub fn has_faces(volume: &LightVolume) -> bool {
        (0..VOLUME).any(|i| {
            let (x, y, z) = local_xyz(i);
            let voxel = volume_index(CENTRE + x, CENTRE + y, CENTRE + z);
            // A ladder always draws its panel.
            volume.ladder(voxel).is_some()
                || STEP.iter().any(|&step| {
                    shows(volume, voxel, voxel.wrapping_add_signed(step))
                        || shows(volume, voxel, voxel.wrapping_sub_signed(step))
                })
        })
    }

    /// Meshes the centre chunk of `volume`, lit, into `out`, which it clears first. Its ladders'
    /// faces come last, after every other quad, so that they page apart (`session::paged`).
    pub fn mesh(&mut self, volume: &LightVolume, out: &mut Vec<Quad>) {
        out.clear();
        for (axis, ua, va) in AXES {
            for positive in [false, true] {
                for layer in 0..EDGE {
                    Self::slice(volume, (axis, ua, va), positive, layer, out);
                }
            }
        }
        Self::ladders(volume, out);
    }

    /// The centre chunk's ladders. Each draws a panel where the face of the wall it faces would be,
    /// seen from the ladder's own voxel, so that it is lit and shaded as that face is. A run's top,
    /// the voxel with no ladder of its facing above it, also draws its top face, which shows where it
    /// bears a walker. Each face asks its own voxel's row for ladders to join, so columns of unlike
    /// heights join where both stand.
    fn ladders(volume: &LightVolume, out: &mut Vec<Quad>) {
        for i in 0..VOLUME {
            let (x, y, z) = local_xyz(i);
            let voxel = volume_index(CENTRE + x, CENTRE + y, CENTRE + z);
            let Some(facing) = volume.ladder(voxel) else {
                continue;
            };
            let block = volume.id(voxel);
            let (axis, toward_wall) = facing.direction();
            let (_, ua, va) = AXES[axis];
            let face = 2 * axis + usize::from(!toward_wall);
            let lit = corners(volume, voxel, (STEP[ua], STEP[va]));
            let across = STEP[rungs_axis(facing)];
            let joined = [-across, across].map(|step| volume.ladder(voxel.wrapping_add_signed(step)) == Some(facing));
            out.push(Quad::new(Grid::FINE, [x, y, z], face, block, lit).of_ladder(facing, joined));
            let above = voxel.wrapping_add_signed(STEP[1]);
            if volume.ladder(above) != Some(facing) && !volume.opaque(above) {
                let (axis, ua, va) = AXES[1];
                let lit = corners(volume, above, (STEP[ua], STEP[va]));
                out.push(Quad::new(Grid::FINE, [x, y, z], 2 * axis + 1, block, lit).of_ladder(facing, joined));
            }
        }
    }

    fn slice(
        volume: &LightVolume,
        (axis, ua, va): (usize, usize, usize),
        positive: bool,
        layer: usize,
        out: &mut Vec<Quad>,
    ) {
        let face = 2 * axis + usize::from(positive);
        let normal = if positive { STEP[axis] } else { -STEP[axis] };
        for v in 0..EDGE {
            for u in 0..EDGE {
                let mut c = [CENTRE; 3];
                c[axis] += layer;
                c[ua] += u;
                c[va] += v;
                let voxel = volume_index(c[0], c[1], c[2]);
                let front = voxel.wrapping_add_signed(normal);
                if !shows(volume, voxel, front) {
                    continue;
                }
                let lit = corners(volume, front, (STEP[ua], STEP[va]));
                let at = Grid::FINE.cell_low(axis, layer, (ua, u), (va, v));
                out.push(Quad::new(Grid::FINE, at, face, volume.id(voxel), lit));
            }
        }
    }

    /// Meshes the centre chunk of `volume`, lit, into `out`, which it clears first, `level` steps
    /// coarser than every voxel: for terrain too far off for its voxels to be told apart, at a
    /// fraction of the quads.
    ///
    /// A cell that holds any block but a ladder is drawn whole, so what is drawn holds every voxel
    /// that is there save ladders, which are too thin to tell apart this far off. A face towards another chunk is left out only where that chunk's voxels against it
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
                let at = grid.cell_low(axis, layer, (ua, u), (va, v));
                out.push(Quad::new(grid, at, face, own.block, corners));
            }
        }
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

    /// The low voxel of the cell at `layer` along `axis` and at `u` and `v` along the two axes a
    /// face across it spans.
    fn cell_low(self, axis: usize, layer: usize, (ua, u): (usize, usize), (va, v): (usize, usize)) -> [usize; 3] {
        let mut low = [0; 3];
        low[axis] = layer * self.edge;
        low[ua] = u * self.edge;
        low[va] = v * self.edge;
        low
    }
}

/// A cell of a coarse mesh: a cube of voxels drawn as one block.
#[derive(Clone, Copy)]
struct Cell {
    /// The block the cell is drawn as: its topmost opaque one, which is what is seen of far ground
    /// from above, else its topmost one; `AIR` when it holds none. A ladder counts as air: a panel
    /// too far off to tell is no wall to draw, and as it is never opaque no cover is lost.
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
            let block = if volume.ladder(voxel).is_some() { AIR } else { volume.id(voxel) };
            let opaque = volume.opaque(voxel);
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
    use crate::content::tests_support::{test_block, test_ladder, test_shared};
    use crate::session::tests_support::store_alone;
    use crate::session::{MAX_PAGES_PER_MESH, PAGE_LADDERS, PAGE_QUADS, page_header, paged};
    use crate::world::ChunkPos;
    use crate::world::block::MORK_SHAPE_LADDER_FIRST;
    use crate::world::chunk::{SLOT_BYTES, air, blocks, store};
    use crate::world::coords::VoxelPos;
    use crate::world::coords::{AREA, SHIFT, local_xyz};
    use crate::world::day::LEVEL_THOUSANDTHS;
    use crate::world::light::{
        CARRIED_GRID_SIDE, CARRIED_GRID_VOXELS, CARRIED_LIGHT_BYTES, MAX_LIGHT, NEIGHBOUR_COLUMNS, NEIGHBOURS, NO_TOP,
        POOLED_EDGES, POOLED_OFFSETS, SkyLevels, block, grid_index, neighbour, neighbour_offset, perceived, pool,
        pooled_side, sky,
    };
    use crate::world::voxel::{RampMode, Voxel};
    use crate::world::worldgen::Generator;

    /// Lights and meshes the seed's chunk `centre`, its neighbours all generated.
    fn generated(seed: u64, centre: ChunkPos) -> (LightVolume, Vec<Quad>) {
        generated_marked(seed, centre, |_| RampMode::Default)
    }

    /// `generated` with each voxel of every chunk, by its index, in the mode `mode` gives it.
    fn generated_marked(seed: u64, centre: ChunkPos, mode: impl Fn(usize) -> RampMode) -> (LightVolume, Vec<Quad>) {
        let (table, worldgen) = (test_shared().table(), test_shared().worldgen());
        let mut generator = Generator::new();
        let mut scratch = air();
        let tops: [_; NEIGHBOUR_COLUMNS] = std::array::from_fn(|c| {
            let (dx, dz) = ((c % 3) as i32 - 1, (c / 3) as i32 - 1);
            generator.column_tops(&worldgen, seed, centre.x + dx, centre.z + dz, &table, &mut scratch)
        });
        let mut volume = LightVolume::new();
        volume.begin(centre, std::array::from_fn(|c| &tops[c]));
        let mut slot = vec![0; SLOT_BYTES];
        for n in 0..NEIGHBOURS {
            let [dx, dy, dz] = neighbour_offset(n);
            generator.generate_chunk(
                &worldgen,
                seed,
                ChunkPos::new(centre.x + dx, centre.y + dy, centre.z + dz),
                &mut scratch,
            );
            for (i, voxel) in scratch.iter_mut().enumerate() {
                *voxel = Voxel::new(voxel.block(), mode(i)).expect("it fits");
            }
            // Read back as a mesh job reads them, so the words reach the mesher by its conversion.
            store(&scratch, &mut slot);
            volume.lay(n, blocks(&slot), &table);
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
                    // A ladder's faces are no cube's (`a_ladder_draws_its_panel_and_its_run_s_top`).
                    if quad.rungs_along().is_some() {
                        continue;
                    }
                    assert_eq!(volume.id(block_voxel), quad.block(), "{centre:?} {quad:?} face {k}");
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
                    let shows = volume.id(voxel) != AIR
                        && volume.ladder(voxel).is_none()
                        && !volume.opaque(front)
                        && volume.id(front) != volume.id(voxel);
                    assert_eq!(drawn[i * 6 + face], u8::from(shows), "{centre:?} voxel {x} {y} {z} face {face}");
                }
            }
        }
    }

    #[test]
    fn a_checkerboard_of_two_see_through_blocks_meshes_and_pages_to_the_bound_within_its_capacity() {
        let table = test_shared().table();
        let (glass, lamp) = (test_block("glass"), test_block("lamp"));
        assert!(!table.opaque(glass) && !table.opaque(lamp));
        let mut volume = LightVolume::new();
        volume.begin(ChunkPos::new(0, 0, 0), [&[NO_TOP; AREA]; NEIGHBOUR_COLUMNS]);
        let checkerboard = |ladder_at: Option<usize>| {
            (0..VOLUME).map(move |i| {
                let (x, y, z) = local_xyz(i);
                if Some(i) == ladder_at {
                    test_ladder(0)
                } else if (x + y + z) % 2 == 0 {
                    glass
                } else {
                    lamp
                }
            })
        };
        volume.lay(neighbour(0, 0, 0), checkerboard(None), &table);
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
        // A ladder in place of one block leaves the others' quads a page's worth short of filling
        // their last page, and starts a page of its own: the most pages a mesh takes.
        volume.begin(ChunkPos::new(0, 0, 0), [&[NO_TOP; AREA]; NEIGHBOUR_COLUMNS]);
        volume.lay(neighbour(0, 0, 0), checkerboard(Some(VOLUME / 2)), &table);
        volume.flood(&table);
        mesher.mesh(&volume, &mut quads);
        let ladders = quads.iter().filter(|quad| quad.is_ladder()).count();
        assert!(ladders > 0 && !(quads.len() - ladders).is_multiple_of(PAGE_QUADS), "{ladders} ladders' faces");
        assert_eq!(paged(&quads).count(), MAX_PAGES_PER_MESH, "the bound is reached");
        assert_eq!((quads.as_ptr(), quads.capacity()), (at, capacity), "the quads' scratch did not grow");
        let mut pages = Vec::with_capacity(MAX_PAGES_PER_MESH);
        let (at, capacity) = (pages.as_ptr(), pages.capacity());
        assert!(store_alone(&quads, &mut pages), "the mesh's pages fit a session of the bound");
        assert_eq!((pages.as_ptr(), pages.capacity()), (at, capacity), "the pages' scratch did not grow");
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
        cell_voxels(at, level).any(|voxel| volume.id(voxel) != AIR && volume.ladder(voxel).is_none())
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
    fn a_chunk_meshes_the_same_whatever_its_marks() {
        let modes = [RampMode::Default, RampMode::Off, RampMode::On(1), RampMode::On(15)];
        for (seed, centre) in scenes() {
            let (_, plain) = generated(seed, centre);
            let (_, marked) = generated_marked(seed, centre, |i| modes[i % modes.len()]);
            assert!(!plain.is_empty(), "faces to compare");
            assert_eq!(marked, plain, "seed {seed} chunk {centre:?}");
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
        use crate::actors::position::MorkPosition;
        use crate::world::cone::tests::{WIDEST, built, built_of, shader_beam_light, world_opaque};
        use crate::world::cone::{Beam, beam_box_origin};
        use crate::world::coords::VOXELS_PER_METRE;
        // The volume's chunk, as `CENTRE` here is a carried grid's.
        use crate::world::light::CENTRE as MESHED;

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

        /// The side of each copy of a light's bytes, the grid then the pooled ones, and where it starts.
        const POOLED_SIDES: [usize; 3] =
            [CARRIED_GRID_SIDE, pooled_side(POOLED_EDGES[0]), pooled_side(POOLED_EDGES[1])];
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
            "high[axis] = at[axis] + 1 > high[axis] ? at[axis] + 1 : high[axis];",
            "along += at[axis] > CENTRE ? at[axis] - CENTRE : CENTRE - at[axis];",
            "if ((lights->live >> slot & 1) == 0 || reach[6] < 0) {",
            "seen.reach[count][axis] = (float)(at[axis] + MORK_CARRIED_GRID_SIDE / 2) + 0.5f;",
            "seen.reach[count][3] = (float)reach[6];",
        ];

        /// A grid's reach, from its corner: the box of its lit voxels, low then past high, and the most
        /// voxels a lit one is from the grid's centre along the axes, -1 when none is lit. `carried.c`'s
        /// `carried_reach`, and the light left unlisted when it lights nothing.
        struct Reach {
            low: [i32; 3],
            high: [i32; 3],
            radius: i32,
        }

        const CENTRE: i32 = CARRIED_GRID_SIDE as i32 / 2;

        fn reach_of(bytes: &[u8]) -> Reach {
            let side = CARRIED_GRID_SIDE as i32;
            let mut reach = Reach { low: [side; 3], high: [0; 3], radius: -1 };
            for y in 0..side {
                for z in 0..side {
                    for x in 0..side {
                        if bytes[(x + side * (z + side * y)) as usize] == 0 {
                            continue;
                        }
                        let at = [x, y, z];
                        reach.low = std::array::from_fn(|k| reach.low[k].min(at[k]));
                        reach.high = std::array::from_fn(|k| reach.high[k].max(at[k] + 1));
                        reach.radius = reach.radius.max(at.iter().map(|c| (c - CENTRE).abs()).sum());
                    }
                }
            }
            reach
        }

        /// Whether a light of `reach` whose grid's lowest corner is `corner` is passed over at the point
        /// `p`, by reads whose voxels lie within `margin` of it along the axes together.
        fn passed_over(reach: &Reach, corner: [i32; 3], p: [f32; 3], margin: f32) -> bool {
            let centre: [f32; 3] = std::array::from_fn(|k| (corner[k] + CENTRE) as f32 + 0.5);
            reach.radius < 0 || (0..3).map(|k| (p[k] - centre[k]).abs()).sum::<f32>() > reach.radius as f32 + margin
        }

        const CARRIED_LIGHT_GLSL: [&str; 26] = [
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
            "float margin = float(3 * edge) + 2.5;",
            "vec3 off = abs(p - carried_reach[i].xyz);",
            "if (off.x + off.y + off.z > carried_reach[i].w + margin) {",
            "ivec3 b = square - corner - du - dv;",
            "for (int k = 0; k < 9; k++) {",
            "m[k] = carried_cell(i, 0, b + (k % 3) * du + (k / 3) * dv);",
            "float c00 = max(max(m[0], m[1]), max(m[3], m[4])), c10 = max(max(m[1], m[2]), max(m[4], m[5]));",
            "float c01 = max(max(m[3], m[4]), max(m[6], m[7])), c11 = max(max(m[4], m[5]), max(m[7], m[8]));",
            "level = mix(mix(c00, c10, gu), mix(c01, c11, gu), gv);",
            "ivec3 cell = (front >> coarse) - first;",
            "ivec3 across = (beyond >> coarse) - first;",
            "ivec3 behind = ((front - normal) >> coarse) - first - cell;",
            "level = max(carried_cell(i, coarse, cell), carried_cell(i, coarse, cell + behind));",
            "level = max(level, max(carried_cell(i, coarse, cell_u), carried_cell(i, coarse, cell_u + behind)));",
            "level = max(level, max(carried_cell(i, coarse, cell_v), carried_cell(i, coarse, cell_v + behind)));",
            "level = max(level, max(carried_cell(i, coarse, across), carried_cell(i, coarse, across + behind)));",
        ];

        /// `terrain.c`'s bit of `v_block` for a triangle inside its voxel, how far inside carried
        /// light holds an interior's point, and the fragment stage's lines of the interior, each with the
        /// condition it stands under, as `shader_text` spells them.
        const INTERIOR: u32 = 1 << 28;
        const HOLD: f32 = 1.0 / 4096.0;
        const INTERIOR_BLOCKS_GLSL: [&str; 5] = [
            "  float face = faces[(v_face & FACE_BITS) >> 2][v_face & 3u];\n  if ((v_block & INTERIOR) != 0u) {\n    \
             face = uintBitsToFloat(v_face & ~FACE_BITS);\n  }\n",
            "const uint INTERIOR = 1u << 28u;\nconst float HOLD = 1.0 / 4096.0;\n\
             vec3 held_inside(vec3 p, uint block) {\n  \
             vec3 parity = vec3(uvec3(block >> 29, block >> 30, block >> 31) & 1u);\n  \
             vec3 low = parity + 2.0 * floor((p - parity + 0.5) * 0.5);\n  \
             return clamp(p, low + HOLD, low + 1.0 - HOLD);\n}\n",
            "  vec3 r = p + out_of;\n  if ((v_block & INTERIOR) != 0u) {\n    r = held_inside(p, v_block);\n  }\n  \
             ivec3 square = ivec3(floor(r));\n",
            "  if (beam_count.x > 0) {\n    vec3 p = v_seen / VOXEL_METRES + carried_eye.xyz;\n    \
             vec3 normal = normal_of(v_face & FACE_BITS);\n    if ((v_block & INTERIOR) != 0u) {\n      \
             normal = vec3(0.0);\n    }\n    \
             carried = max(carried, beam_light(p, normal, coarse > 0, curve, tint, most));\n  }\n",
            "lit_checked(lit, v_seen, (v_block & INTERIOR) != 0u ? CHECK_SLOPE : \
             coarse > 0 ? CHECK_COARSE : CHECK_FINE)",
        ];

        /// `terrain.c`'s `held_inside`.
        fn held_inside(p: [f32; 3], block: u32) -> [f32; 3] {
            std::array::from_fn(|k| {
                let parity = (block >> (29 + k) & 1) as f32;
                let low = parity + 2.0 * ((p[k] - parity + 0.5) * 0.5).floor();
                p[k].clamp(low + HOLD, low + 1.0 - HOLD)
            })
        }

        /// How lit a carried light of `reach` whose grid's lowest corner is `corner` draws the point `p`,
        /// in world voxels, of a face `face` of a quad meshed `coarse` steps coarser than every voxel,
        /// its `v_block` being `block`: `terrain.c`'s `carried_light` for one light.
        fn pictured_carried(
            words: &[u32],
            reach: &Reach,
            corner: [i32; 3],
            face: usize,
            coarse: usize,
            block: u32,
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
            if passed_over(reach, corner, p, (3 << coarse) as f32 + 2.5) {
                return 0.0;
            }
            if coarse == 0 {
                let mut r: [f32; 3] = std::array::from_fn(|k| p[k] + out_of[k]);
                if block & INTERIOR != 0 {
                    r = held_inside(p, block);
                }
                let square = r.map(|c| c.floor() as i32);
                let (gu, gv) = (r[ua] - square[ua] as f32, r[va] - square[va] as f32);
                let m: [f32; 9] = std::array::from_fn(|k| {
                    let mut c = square;
                    c[ua] += k as i32 % 3 - 1;
                    c[va] += k as i32 / 3 - 1;
                    carried_cell(words, 0, less(c, corner))
                });
                let most = |a: usize, b: usize, c: usize, d: usize| m[a].max(m[b]).max(m[c].max(m[d]));
                let (c00, c10) = (most(0, 1, 3, 4), most(1, 2, 4, 5));
                let (c01, c11) = (most(3, 4, 6, 7), most(4, 5, 7, 8));
                return mix_of(mix_of(c00, c10, gu), mix_of(c01, c11, gu), gv);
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

        /// A carried light's bytes, pooled: its grid's levels any from 0 to `MAX_LIGHT` by `salt` within
        /// `radius` voxels of its centre along the axes and, short of the whole grid, above a floor
        /// below the centre, as a light by a wall lights; 0 elsewhere.
        fn rough_grid(corner: VoxelPos, salt: u32, radius: i32) -> Vec<u8> {
            let side = CARRIED_GRID_SIDE as i32;
            let floor = if radius >= 3 * CENTRE { 0 } else { CENTRE - radius / 2 };
            let mut bytes = vec![0; CARRIED_LIGHT_BYTES];
            for (i, level) in bytes[..CARRIED_GRID_VOXELS].iter_mut().enumerate() {
                let at = [i as i32 % side, i as i32 / (side * side), i as i32 / side % side];
                if at[1] < floor || at.iter().map(|c| (c - CENTRE).abs()).sum::<i32>() > radius {
                    continue;
                }
                let h = (i as u32 ^ salt).wrapping_mul(0x9e37_79b1);
                *level = ((h ^ h >> 16) % (u32::from(MAX_LIGHT) + 1)) as u8;
            }
            pool(corner, &mut bytes);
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
                    let bytes = rough_grid(corner, k as u32, radius);
                    let reach = reach_of(&bytes);
                    let words = words(&bytes);
                    let grid = |v: [i32; 3]| carried_cell(&words, 0, less(v, at));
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
                                    let drawn = pictured_carried(&words, &reach, at, quad.face(), level, 0, p);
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
            let rough = rough_grid(VoxelPos::new(0, 0, 0), 21, WHOLE);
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
                            pictured_carried(&rough, &reach, [0; 3], face, 0, 0, before),
                            pictured_carried(&rough, &reach, [0; 3], face, 0, 0, after),
                        );
                        assert!((a - b).abs() <= 0.16, "face {face} at {after:?}: {a} then {b}");
                    }
                }
            }
            // A light of one lit voxel fades to nothing across the voxels around it.
            let mut one = vec![0; CARRIED_LIGHT_BYTES];
            let lit = grid_index(CENTRE as usize, CENTRE as usize, CENTRE as usize);
            one[lit] = 8;
            pool(VoxelPos::new(0, 0, 0), &mut one);
            let (reach, one) = (reach_of(&one), words(&one));
            let centre = CENTRE as f32;
            let at = |u: f32| pictured_carried(&one, &reach, [0; 3], 3, 0, 0, [u, centre, centre + 0.5]);
            assert_eq!(at(centre + 0.5), 8.0, "the lit voxel's middle");
            assert!(at(centre - 0.5) > 0.0 && at(centre - 0.5) < 8.0, "fading over the voxel before it");
            assert_eq!(at(centre - 1.0), 0.0, "and nothing a voxel past it");
        }

        /// `terrain.c`'s ladder: its vertex stage's pull of a panel off its wall, and its fragment stage's
        /// cut of all of a ladder's face but its rails and rungs, at the point it lights.
        const LADDER_VERTEX_GLSL: [&str; 4] = [
            "const float PANEL_GAP = 1.0 / 16.0;",
            "uint axis = face >> 1;",
            "if (axis != 1u) {",
            "v_seen[axis] += ((face & 1u) == 1u ? PANEL_GAP : -PANEL_GAP) * VOXEL_METRES;",
        ];
        const LADDER_GLSL: [&str; 10] = [
            "uint across = (block & RUNGS_ALONG_Z) != 0u ? 2u : 0u;",
            "uint climb = 3u - (face >> 1) - across;",
            "float parity = (block & ODD_ACROSS) != 0u ? 1.0 : 0.0;",
            "float off_middle = mod(p[across] - parity + 0.5, 2.0) - 1.0;",
            "bool joined = (block & (off_middle < 0.0 ? JOINED_LOW : JOINED_HIGH)) != 0u;",
            "float from_middle = abs(off_middle);",
            "bool rail = !joined && from_middle > 0.32 && from_middle < 0.44;",
            "bool rung = (joined || from_middle < 0.44) && abs(fract(p[climb] * 2.0) - 0.5) < 0.1;",
            "return !rail && !rung;",
            "if (cut(v_seen / VOXEL_METRES + carried_eye.xyz, v_block, v_face)) {",
        ];
        const PANEL_GAP: f32 = 1.0 / 16.0;

        /// `terrain.c`'s fragment stage's reading of the flat bits its vertex stage writes.
        const FLAT_BITS_GLSL: [&str; 6] = [
            "const uint FACE_BITS = 7u;",
            "const uint RUNGS_ALONG_Z = 1u << 24u;",
            "const uint JOINED_LOW = 1u << 25u;",
            "const uint JOINED_HIGH = 1u << 26u;",
            "const uint ODD_ACROSS = 1u << 27u;",
            "return int(block >> 16 & 3u);",
        ];

        /// `terrain.c`'s vertex stage.
        pub(super) const VERTEX_GLSL: [&str; 20] = [
            "const uint CORNERS[4] = uint[4](1u, 2u, 0u, 3u);",
            "const uint SLOPED = 1u << 31u;",
            "const uint RISE_BITS = 127u;",
            "const uint WHOLE_RISES = 64u | 64u << 7u | 64u << 14u | 64u << 21u;",
            "const uint INTERIOR = 1u << 28u;",
            "const uint RUNGS_ALONG_Z_BIT = 1u << 3u;",
            "const uint JOINED_BITS = 3u << 4u;",
            "uint shape = quads[at];",
            "uint look = quads[at + 1u];",
            "uint light = quads[at + 2u];",
            "uint face = look >> 28 & 7u;",
            "uint axis = face >> 1;",
            "uint level = look & 3u;",
            "uint k = CORNERS[gl_VertexID];",
            "uvec3 corner = uvec3(shape & 15u, shape >> 4 & 15u, shape >> 8 & 15u);",
            "uvec3 along = uvec3(side * size, (k == 1u || k == 2u) ? size : 0u, k >= 2u ? size : 0u);",
            "corner += axis == 0u ? along : axis == 1u ? along.zxy : along.yzx;",
            "uint lit = light >> (8u * k);",
            "v_light = vec3(float(lit >> 4 & 15u), float(lit & 15u), float(shape >> (23u + 2u * k) & 3u));",
            "const uint FACE_BITS = 7u;",
        ];

        /// The vertex stage's lines that stand under a condition, each with it, as `shader_text`
        /// spells them: a line found on its own says nothing of when it runs.
        const VERTEX_BLOCKS_GLSL: [&str; 7] = [
            "  if ((face & 1u) == 0u && (k & 1u) == 1u) {\n    k = 4u - k;\n  }\n",
            "  uint interior = 0u;\n  float height = -1.0;\n  v_face = face;\n#ifndef LADDERS\n  \
             if ((look & SLOPED) != 0u) {\n    \
             level = 0u;\n    \
             if (axis == 1u) {\n      \
             uint turn = shape >> 31;\n      \
             uint own = ((gl_VertexID == 3 ? 3u : 1u) + turn) & 3u;\n      \
             uint triangle = RISE_BITS << 7u * turn | RISE_BITS << 7u * (turn + 2u) | RISE_BITS << 7u * own;\n      \
             uint rises = look & triangle;\n      \
             k = (k + turn) & 3u;\n      \
             if (rises == 0u) {\n        \
             if ((gl_VertexID == 0 || gl_VertexID == 3) && (shape >> 4 & 15u) == 0u) {\n          \
             k = turn;\n        }\n      \
             } else if (rises != (triangle & WHOLE_RISES)) {\n        \
             interior = INTERIOR | ((shape & 1u) | (shape >> 3 & 2u) | (shape >> 6 & 4u)) << 29;\n        \
             vec4 rise = vec4(uvec4(look, look >> 7, look >> 14, look >> 21) & RISE_BITS);\n        \
             bool near_z = own == 0u || own == 3u;\n        \
             vec3 n = vec3(near_z ? rise.x - rise.w : rise.y - rise.z, RISE_ONE, \
             own < 2u ? rise.x - rise.y : rise.w - rise.z);\n        \
             float share = dot(n * n, vec3(n.x > 0.0 ? faces[0].y : faces[0].x, faces[0].w, \
             n.z > 0.0 ? faces[1].y : faces[1].x)) / dot(n, n);\n        \
             v_face = floatBitsToUint(share) & ~FACE_BITS | face;\n      }\n    }\n    \
             height = float(shape >> 4 & 15u) + float(look >> 7u * k & RISE_BITS) / RISE_ONE;\n  }\n\
             #endif\n  uint size = 1u << level;\n",
            "  vec3 place = vec3(corner);\n  place.y = height < 0.0 ? place.y : height;\n  \
             v_seen = vec3(header.xyz - eye_chunk.xyz) * CHUNK_METRES + place * VOXEL_METRES - eye_offset.xyz;\n",
            "#endif\n  v_block |= interior;\n",
            "  uint side = face & 1u;\n#ifdef LADDERS\n  if (axis != 1u) {\n    side ^= 1u;\n  }\n#endif\n",
            "#ifdef LADDERS\n  if (axis != 1u) {\n    \
             v_seen[axis] += ((face & 1u) == 1u ? PANEL_GAP : -PANEL_GAP) * VOXEL_METRES;\n  }\n#endif\n",
            "  v_block = shape >> 12 & 2047u | level << 16;\n#ifdef LADDERS\n  \
             v_block |= (look & (RUNGS_ALONG_Z_BIT | JOINED_BITS)) << 21;\n  \
             v_block |= (shape >> ((look & RUNGS_ALONG_Z_BIT) != 0u ? 8u : 0u) & 1u) << 27u;\n#endif\n",
        ];

        /// The text a C source's string literals spell, its comments and the C between them left
        /// out, so that the shaders' lines are found in the order they are compiled in.
        fn shader_text(source: &str) -> String {
            let mut text = String::new();
            let mut rest = source;
            while let Some(at) = rest.find(['"', '/']) {
                rest = &rest[at..];
                if let Some(comment) = rest.strip_prefix("/*") {
                    rest = comment.split_once("*/").map_or("", |(_, after)| after);
                } else if let Some(comment) = rest.strip_prefix("//") {
                    rest = comment.split_once('\n').map_or("", |(_, after)| after);
                } else if let Some(literal) = rest.strip_prefix('"') {
                    let (body, after) = literal.split_once('"').unwrap_or((literal, ""));
                    text.push_str(&body.replace("\\n", "\n"));
                    rest = after;
                } else {
                    rest = &rest[1..];
                }
            }
            text
        }

        /// What the vertex stage hands on for one vertex of a quad's strip.
        pub(super) struct Vertex {
            /// Chunk-local, in sixteenths of a voxel, which a panel's gap off its wall is one of.
            pub at: [u32; 3],
            /// How far a slope's corner stands above `at`, in `RISE_ONE`ths of a voxel.
            pub rise: u32,
            /// Sky light, block light and ambient occlusion.
            pub light: [u32; 3],
            pub block: u32,
            pub face: u32,
        }

        /// The vertex `id` of `quad`'s strip, drawn by the ladders' pipeline or the other.
        pub(super) fn vertex(quad: Quad, id: usize, ladders: bool) -> Vertex {
            let [shape, look, light] = quad.0;
            let face = look >> 28 & 7;
            let axis = (face >> 1) as usize;
            let sloped = !ladders && look & 1 << 31 != 0;
            let level = if sloped { 0 } else { look & 3 };
            let size = 1 << level;
            let mut k = [1, 2, 0, 3][id];
            if face & 1 == 0 && k & 1 == 1 {
                k = 4 - k;
            }
            let mut interior = 0;
            let mut said = face;
            if sloped && axis == 1 {
                let turn = shape >> 31;
                let own = (if id == 3 { 3 } else { 1 } + turn) & 3;
                let triangle = 127 << (7 * turn) | 127 << (7 * (turn + 2)) | 127 << (7 * own);
                let rises = look & triangle;
                k = (k + turn) & 3;
                if rises == 0 {
                    if (id == 0 || id == 3) && (shape >> 4) % 16 == 0 {
                        k = turn;
                    }
                } else if rises != triangle & (64 | 64 << 7 | 64 << 14 | 64 << 21) {
                    interior = INTERIOR | (shape & 1 | shape >> 3 & 2 | shape >> 6 & 4) << 29;
                    let rise: [f32; 4] = std::array::from_fn(|k| (look >> (7 * k) & 127) as f32);
                    let along_x = if own == 0 || own == 3 { rise[0] - rise[3] } else { rise[1] - rise[2] };
                    let along_z = if own < 2 { rise[0] - rise[1] } else { rise[3] - rise[2] };
                    said = share_of([along_x, RISE_ONE as f32, along_z]).to_bits() & !FACE_BITS | face;
                }
            }
            let mut corner = [shape & 15, shape >> 4 & 15, shape >> 8 & 15];
            let mut far = face & 1;
            if ladders && axis != 1 {
                far ^= 1;
            }
            corner[axis] += far * size;
            corner[(axis + 1) % 3] += if k == 1 || k == 2 { size } else { 0 };
            corner[(axis + 2) % 3] += if k >= 2 { size } else { 0 };
            let mut rise = 0;
            if sloped {
                corner[1] = shape >> 4 & 15;
                rise = look >> (7 * k) & 127;
            }
            let mut at = corner.map(|c| c * 16);
            if ladders && axis != 1 {
                at[axis] = if face & 1 == 1 { at[axis] + 1 } else { at[axis] - 1 };
            }
            let lit = light >> (8 * k);
            let mut block = shape >> 12 & 2047 | level << 16;
            if ladders {
                let along_z = 1 << 3;
                block |= (look & (along_z | 3 << 4)) << 21;
                block |= (shape >> if look & along_z != 0 { 8 } else { 0 } & 1) << 27;
            }
            block |= interior;
            Vertex { at, rise, light: [lit >> 4 & 15, lit & 15, shape >> (23 + 2 * k) & 3], block, face: said }
        }

        /// `terrain.c`'s bits of `v_face` that hold the facing.
        const FACE_BITS: u32 = 7;

        /// Content's shade by facing, as `terrain.c`'s `faces` holds it (`-x, +x, -y, +y`, then `-z,
        /// +z`), every side unlike the others.
        const FACES: [[f32; 4]; 2] = [[0.55, 0.65, 0.4, 1.0], [0.75, 0.85, 0.0, 0.0]];

        /// The shade of a surface whose normal, pointing up, is `n`: each axis's side by the square
        /// of the normal's share along it.
        fn share_of(n: [f32; 3]) -> f32 {
            let side = [
                if n[0] > 0.0 { FACES[0][1] } else { FACES[0][0] },
                FACES[0][3],
                if n[2] > 0.0 { FACES[1][1] } else { FACES[1][0] },
            ];
            let squares = n.map(|c| c * c);
            squares.iter().zip(side).map(|(square, side)| square * side).sum::<f32>() / squares.iter().sum::<f32>()
        }

        /// The fragment stage's `coarse_of`.
        pub(super) fn coarse_of(block: u32) -> u32 {
            block >> 16 & 3
        }

        /// Ground of stone and glass in steps under open air, with blocks and lamps scattered over it,
        /// so that its faces are seen every way, lit and shaded unequally.
        fn rough_ground() -> LightVolume {
            let (stone, glass, lamp) = (test_block("stone"), test_block("glass"), test_block("lamp"));
            laid(|at| {
                let [x, y, z] = at.map(|c| c as u32);
                let h = (x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca6b) ^ z.wrapping_mul(0xc2b2_ae35))
                    .wrapping_mul(0x2545_f491)
                    >> 24;
                let ground = EDGE as u32 + 3 + (x / 3 + z / 5) % 9;
                match (y < ground, h) {
                    (true, 0..=15) | (false, 0..=5) => glass,
                    (true, 16..=19) | (false, 6) => lamp,
                    (true, 40..) | (false, 7..=20) => stone,
                    _ => AIR,
                }
            })
        }

        /// Ladders of one facing side by side and alone, on either parity, their panels on the chunk's
        /// side.
        fn ladders_in_a_row((facing, axis, toward_wall): (usize, usize, bool)) -> LightVolume {
            let layer = if toward_wall { EDGE - 1 } else { 0 };
            laid(|at| {
                let local = at.map(|c| c.wrapping_sub(crate::world::light::CENTRE));
                if local[axis] == layer && local[1] == 4 && [2, 3, 4, 7, 10].contains(&local[across(axis)]) {
                    test_ladder(facing)
                } else {
                    AIR
                }
            })
        }

        /// The layout of a quad's words may move, what the shader makes of an ordinary quad may not: the
        /// digest of every vertex of a fine, a coarse and the ladders' meshes.
        #[test]
        fn an_ordinary_quad_decodes_to_what_it_did() {
            // Blocks by their place here, so that the test pack's ids are no part of the digest.
            let known: Vec<u32> = ["stone", "glass", "lamp"]
                .map(test_block)
                .into_iter()
                .chain((0..4).map(test_ladder))
                .map(u32::from)
                .collect();
            let ground = rough_ground();
            let meshes = (0..=COARSE_LEVELS).map(|level| meshed(&ground, level)).chain(
                FACINGS
                    .into_iter()
                    .flat_map(|facing| [meshed(&run_against_a_wall(facing), 0), meshed(&ladders_in_a_row(facing), 0)]),
            );
            // FNV-1a over every value.
            let mut digest = 0xcbf2_9ce4_8422_2325u64;
            for quads in meshes {
                for quad in quads {
                    let ladders = quad.is_ladder();
                    for id in 0..4 {
                        let v = vertex(quad, id, ladders);
                        let block = known.iter().position(|&b| b == v.block & 0xffff).expect("a block laid");
                        let bits = if ladders { v.block >> 24 & 15 } else { 0 };
                        let values = [v.face, block as u32, coarse_of(v.block), bits];
                        for value in v.at.into_iter().chain(v.light).chain(values) {
                            digest = (digest ^ u64::from(value)).wrapping_mul(0x0100_0000_01b3);
                        }
                    }
                }
            }
            assert_eq!(digest, 0x23ee_d27d_c20f_ae44, "a quad is drawn otherwise than it was");
        }

        /// A slope's rises set the bits that say a level or a ladder elsewhere, and are neither.
        #[test]
        fn every_rise_stays_a_slope() {
            // The voxel (3, 2, 1), its face +y.
            let (voxel, facing) = (0x123, 3 << FACE_SHIFT);
            let face = Quad([voxel, facing, 0]);
            let ladder = Quad([voxel, facing | LADDER_BIT, 0]);
            let bits = (0..28).map(|bit| 1u32 << bit).chain([(1 << 28) - 1]);
            let bits = bits.map(|rises| Quad([voxel, SLOPED | facing | rises, 0]));
            // And every mix of a few real rises, along either diagonal.
            let real = (0..5usize.pow(4)).flat_map(|n| {
                let rises = std::array::from_fn(|k| [0, 4, 40, 63, 64][n / 5usize.pow(k as u32) % 5]);
                [Diagonal::Main, Diagonal::Anti]
                    .map(|diagonal| Quad::top([3, 2, 1], 0, Slope { rises, diagonal }, [face.corner(0); 4]))
            });
            for slope in bits.chain(real) {
                let rises: [u32; 4] = std::array::from_fn(|k| slope.0[1] >> (7 * k) & 127);
                let field = Field::Slope { rises: rises.map(|rise| rise as u8) };
                let said = (slope.field(), slope.is_ladder(), slope.rungs_along(), slope.level());
                assert_eq!(said, (field, false, None, 0), "{slope:?}");
                assert_eq!((slope.origin(), slope.face(), slope.size()), ([3, 2, 1], 3, (1, 1)), "{slope:?}");
                let quads = [face, slope, ladder];
                assert!(paged(&quads).eq([&quads[..2], &quads[2..]]), "{slope:?}");
                let header = page_header(ChunkPos::new(0, 0, 0), &[slope])[3].cast_unsigned();
                assert_eq!(header & PAGE_LADDERS, 0, "{slope:?}");
                let turn = (slope.0[0] >> 31) as usize;
                // Only the other pipeline draws it: a slope is in no ladders' page.
                for id in 0..4 {
                    let (drawn, flat) = (vertex(slope, id, false), vertex(face, (id + turn) % 4, false));
                    let corner = [1, 2, 0, 3][id];
                    if turn == 0 {
                        assert_eq!([drawn.at[0], drawn.at[2]], [flat.at[0], flat.at[2]], "{slope:?}");
                    }
                    assert_eq!((drawn.at[1], drawn.face & FACE_BITS), (2 * 16, 3), "{slope:?}");
                    assert_eq!(drawn.rise, rises[(corner + turn) % 4], "{slope:?} vertex {id}");
                    // No level, and none of a ladder's rungs or joins.
                    assert_eq!((coarse_of(drawn.block), drawn.block >> 24 & 7), (0, 0), "{slope:?}");
                }
                // An interior says the parity of its voxel, (3, 2, 1).
                for triangle in [[0, 1, 2], [1, 2, 3]].map(|ids| ids.map(|id| vertex(slope, id, false))) {
                    let flat_at = |rise| triangle.iter().all(|vertex| vertex.rise == rise);
                    let inside = if flat_at(0) || flat_at(64) { 0 } else { INTERIOR | 0b101 << 29 };
                    assert_eq!(triangle[2].block & (0xf << 28), inside, "{slope:?}");
                }
            }
        }

        /// Where the point `p`, in voxels, of `quad` is drawn: a panel off its wall.
        fn drawn_at(quad: Quad, mut p: [f32; 3]) -> [f32; 3] {
            let axis = quad.face() / 2;
            if quad.rungs_along().is_some() && axis != 1 {
                p[axis] += if quad.face() % 2 == 1 { PANEL_GAP } else { -PANEL_GAP };
            }
            p
        }

        /// Whether the point `p`, in voxels, drawn of `quad` is cut away.
        fn cut(quad: Quad, p: [f32; 3]) -> bool {
            if !quad.is_ladder() {
                return false;
            }
            // `v_block`'s bits of a ladder, from 24: rungs along z, joined low, joined high, odd across.
            let block = vertex(quad, 0, true).block;
            let across = if block & 1 << 24 != 0 { 2 } else { 0 };
            let climb = 3 - quad.face() / 2 - across;
            let parity = (block >> 27 & 1) as f32;
            let off_middle = (p[across] - parity + 0.5).rem_euclid(2.0) - 1.0;
            let joined = block & if off_middle < 0.0 { 1 << 25 } else { 1 << 26 } != 0;
            let from_middle = off_middle.abs();
            let rail = !joined && from_middle > 0.32 && from_middle < 0.44;
            let rung = (joined || from_middle < 0.44) && ((p[climb] * 2.0).rem_euclid(1.0) - 0.5).abs() < 0.1;
            !rail && !rung
        }

        /// The ladders' faces of `run_against_a_wall` for each facing, with the facing.
        fn ladder_faces() -> impl Iterator<Item = ((usize, usize, bool), Quad)> {
            FACINGS.into_iter().flat_map(|facing| {
                let quads = meshed(&run_against_a_wall(facing), 0);
                quads.into_iter().filter(|quad| quad.rungs_along().is_some()).map(move |quad| (facing, quad))
            })
        }

        /// A vertex's place, in voxels of its chunk.
        fn place(vertex: &Vertex) -> [f32; 3] {
            let mut at = vertex.at.map(|c| c as f32 / 16.0);
            at[1] += vertex.rise as f32 / RISE_ONE as f32;
            at
        }

        /// The two triangles of `quad`'s strip, each ending on the vertex that gives it its flat
        /// values.
        fn triangles(quad: Quad) -> [[Vertex; 3]; 2] {
            [[0, 1, 2], [1, 2, 3]].map(|ids| ids.map(|id| vertex(quad, id, false)))
        }

        /// Twice the area of a triangle seen from above, its sign the way its corners go round.
        fn area(triangle: &[Vertex; 3]) -> f32 {
            let [a, b, c] = [0, 1, 2].map(|i| place(&triangle[i]));
            (b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])
        }

        /// How a triangle's three corners stand: all at 0 or all at a whole voxel, where it lies on the
        /// voxel lattice, else neither.
        fn lattice(triangle: &[Vertex; 3]) -> Option<u32> {
            [0, RISE_ONE as u32].into_iter().find(|&rise| triangle.iter().all(|vertex| vertex.rise == rise))
        }

        #[test]
        fn a_sloped_top_is_drawn_at_the_model_s_corners() {
            let corners = [Corner { light: 0, ao: 3 }; 4];
            let singles = [[64, 0, 0, 0], [0, 64, 0, 0], [0, 0, 64, 0], [0, 0, 0, 64]];
            let others = [[5, 21, 40, 64], [1, 2, 3, 4], [64, 64, 64, 0]];
            for rises in singles.into_iter().chain(others) {
                for diagonal in [Diagonal::Main, Diagonal::Anti] {
                    let slope = Slope { rises, diagonal };
                    let seen = format!("{slope:?}");
                    // Above the floor, then on it.
                    let [quad, floor] = [7, 0].map(|y| Quad::top([3, y, 9], 5, slope, corners));
                    let of = |vertex: &Vertex| {
                        let [x, y, z] = place(vertex);
                        assert_eq!(y - vertex.rise as f32 / RISE_ONE as f32, 7.0, "{seen}: over its voxel's floor");
                        [x as usize - 3, z as usize - 9]
                    };
                    let mut met = Vec::new();
                    for id in 0..4 {
                        let drawn = vertex(quad, id, false);
                        let [u, v] = of(&drawn);
                        assert_eq!(drawn.rise, u32::from(rises[2 * u + v]), "{seen}: corner ({u}, {v})");
                        met.push([u, v]);
                    }
                    met.sort_unstable();
                    assert_eq!(met, [[0, 0], [0, 1], [1, 0], [1, 1]], "{seen}");
                    // The edge the strip's triangles share is the model's diagonal.
                    let mut shared = [1, 2].map(|id| of(&vertex(quad, id, false)));
                    shared.sort_unstable();
                    let joined = match diagonal {
                        Diagonal::Main => [[0, 0], [1, 1]],
                        Diagonal::Anti => [[0, 1], [1, 0]],
                    };
                    assert_eq!(shared, joined, "{seen}");
                    let flat = triangles(Quad::new(Grid::FINE, [3, 7, 9], 3, 5, corners));
                    for ((drawn, flat), on_floor) in triangles(quad).iter().zip(&flat).zip(&triangles(floor)) {
                        assert_eq!(area(drawn), area(flat), "{seen}: seen from above as the flat top is");
                        // Only a chunk's floor has a flat top left under it to show in its place.
                        if lattice(drawn) == Some(0) {
                            assert_eq!(area(on_floor), 0.0, "{seen}: collapsed on the floor");
                        } else {
                            assert_eq!(area(on_floor), area(flat), "{seen}: drawn on the floor");
                        }
                    }
                }
            }
        }

        /// Points of a triangle, by the weights of its corners: inside, and near each corner and edge,
        /// by .998 and, within the light check's margin, by .9995.
        fn weights() -> Vec<[f32; 3]> {
            let mut weights = vec![[1.0 / 3.0; 3], [0.6, 0.3, 0.1]];
            for turn in 0..3 {
                for near in [
                    [0.998, 0.001, 0.001],
                    [0.999, 0.0005, 0.0005],
                    [0.499, 0.499, 0.002],
                    [0.499_75, 0.499_75, 0.0005],
                ] {
                    weights.push(std::array::from_fn(|k| near[(k + turn) % 3]));
                }
            }
            weights
        }

        fn within(triangle: &[Vertex; 3], weights: [f32; 3]) -> [f32; 3] {
            std::array::from_fn(|k| (0..3).map(|i| weights[i] * place(&triangle[i])[k]).sum())
        }

        /// Rises and a diagonal for the `n`th of a run of slopes: both halves flat at 0 and at a whole
        /// voxel among them, and everything between.
        fn some_slope(n: usize) -> Slope {
            const RISES: [u8; 5] = [0, 0, 40, 64, 64];
            let h = (n as u32).wrapping_mul(0x9e37_79b1) >> 8;
            let mut rises: [u8; 4] = std::array::from_fn(|k| RISES[(h / 5u32.pow(k as u32) % 5) as usize]);
            if rises == [0; 4] {
                rises[n % 4] = 64;
            }
            let diagonal = if h >> 12 & 1 == 0 { Diagonal::Main } else { Diagonal::Anti };
            Slope { rises, diagonal }
        }

        /// The voxel whose light the pixels of a sloped top's triangle are drawn no darker than: the one
        /// its points lie in, which for a triangle a whole voxel up is the one above the slope's. The
        /// flat bit that says which way it is lit is asked for on the way.
        fn shown(triangle: &[Vertex; 3], voxel: [usize; 3]) -> [usize; 3] {
            let interior = triangle[2].block & INTERIOR != 0;
            assert_eq!(interior, lattice(triangle).is_none(), "{:?}", triangle.each_ref().map(place));
            let up = usize::from(lattice(triangle) == Some(RISE_ONE as u32));
            [voxel[0], voxel[1] + up, voxel[2]]
        }

        #[test]
        fn an_interior_is_shaded_by_its_triangle_s_own_normal() {
            let corners = [Corner { light: 0, ao: 3 }; 4];
            let others = [[5, 21, 40, 64], [64, 40, 21, 5], [1, 2, 3, 4], [64, 0, 63, 0]];
            let diagonals = |rises| [Diagonal::Main, Diagonal::Anti].map(|diagonal| Slope { rises, diagonal });
            let mut interiors = 0;
            for slope in (0..256).map(some_slope).chain(others.into_iter().flat_map(diagonals)) {
                for triangle in triangles(Quad::top([3, 7, 9], 5, slope, corners)) {
                    if lattice(&triangle).is_some() {
                        assert_eq!(triangle[2].face, 3, "{slope:?}: a face keeps its own shade");
                        continue;
                    }
                    interiors += 1;
                    let [a, b, c] = triangle.each_ref().map(place);
                    let [u, v] = [b, c].map(|to| std::array::from_fn::<f32, 3, _>(|k| to[k] - a[k]));
                    let cross: [f32; 3] =
                        std::array::from_fn(|k| u[(k + 1) % 3] * v[(k + 2) % 3] - u[(k + 2) % 3] * v[(k + 1) % 3]);
                    let up = cross.map(|c| c * cross[1].signum());
                    let share = f32::from_bits(triangle[2].face & !FACE_BITS);
                    assert_eq!(triangle[2].face & FACE_BITS, 3, "{slope:?}");
                    assert!((share - share_of(up)).abs() < 1e-5, "{slope:?}: {share} for {}", share_of(up));
                }
            }
            assert!(interiors > 100, "{interiors}");
        }

        #[test]
        fn a_slope_is_no_darker_than_the_sim_where_it_lies() {
            // Baked light: every corner is at least as bright as the voxel, so every blend is.
            let volume = rough_ground();
            let index = |[x, y, z]: [usize; 3]| volume_index(MESHED + x, MESHED + y, MESHED + z);
            let [mut interiors, mut raised, mut flat, mut under_shut, mut under_darker] = [0; 5];
            for n in 0..VOLUME {
                let (x, y, z) = local_xyz(n);
                let own = index([x, y, z]);
                if volume.opaque(own) || !volume.opaque(own.wrapping_add_signed(-STEP[1])) {
                    continue;
                }
                let slope = some_slope(n);
                let quad = Quad::top([x, y, z], 1, slope, slope_corners(&volume, own, slope.rises));
                let above = own.wrapping_add_signed(STEP[1]);
                for triangle in triangles(quad) {
                    let target = index(shown(&triangle, [x, y, z]));
                    if volume.opaque(target) {
                        continue;
                    }
                    match lattice(&triangle) {
                        None => interiors += 1,
                        Some(0) => flat += 1,
                        Some(_) => raised += 1,
                    }
                    under_shut += u32::from(volume.opaque(above));
                    under_darker += u32::from(
                        SKIES.iter().any(|&sky| simmed(volume.light(above), sky) < simmed(volume.light(own), sky)),
                    );
                    for vertex in triangle {
                        let light = (vertex.light[0] << 4 | vertex.light[1]) as u8;
                        for sky in SKIES {
                            let (drawn, sim) = (pictured(light, sky), simmed(volume.light(target), sky));
                            assert!(drawn >= sim, "{slope:?} at {:?}: {drawn} under {sim}", [x, y, z]);
                        }
                    }
                }
            }
            let met = [interiors, raised, flat, under_shut, under_darker];
            assert!(met.iter().all(|&met| met > 20), "every kind of slope was met: {met:?}");

            // Carried light: a grid of unlike levels, shut voxels among them.
            let corner = VoxelPos::new(-6, -6, -6);
            let at = [corner.x, corner.y, corner.z];
            let [mut under_shut, mut under_darker] = [0; 2];
            for salt in [3, 31] {
                let bytes = rough_grid(corner, salt, WHOLE);
                let (reach, words) = (reach_of(&bytes), words(&bytes));
                let cell = |v: [usize; 3]| carried_cell(&words, 0, std::array::from_fn(|k| v[k] as i32 - at[k]));
                for n in (0..VOLUME).step_by(7) {
                    let (x, y, z) = local_xyz(n);
                    let slope = some_slope(n);
                    let quad = Quad::top([x, y, z], 1, slope, [Corner { light: 0, ao: 3 }; 4]);
                    under_shut += u32::from(cell([x, y + 1, z]) == 0.0);
                    under_darker += u32::from(cell([x, y + 1, z]) < cell([x, y, z]));
                    for triangle in triangles(quad) {
                        let sim = cell(shown(&triangle, [x, y, z]));
                        for weight in weights() {
                            let p = within(&triangle, weight);
                            let drawn = pictured_carried(&words, &reach, at, 3, 0, triangle[2].block, p);
                            // Past the rounding of a blend of equal levels.
                            assert!(drawn >= sim - 1e-4, "{slope:?} at {p:?}: {drawn} under {sim}");
                        }
                    }
                }
            }
            assert!(under_shut > 20 && under_darker > 100, "{under_shut} {under_darker}");

            beams_light_a_slope_no_darker_than_the_sim();
        }

        /// The beams' part of the test above: the sim asked at the very point an interior's pixel shows.
        fn beams_light_a_slope_no_darker_than_the_sim() {
            let centre = VoxelPos::new(8, 8, 8);
            let origin = beam_box_origin(centre);
            let orig = [origin.x, origin.y, origin.z];
            let eye = [8.5, 8.5, 8.5];
            let from = MorkPosition { chunk: [0; 3], offset: eye.map(|at| at / VOXELS_PER_METRE as f32) };
            let quarter = u16::try_from(crate::movement::YAW_STEPS / 4).expect("a yaw");
            let drawn_by = |words: &[u32], beam: &Beam, block: u32, p: [f32; 3]| {
                let normal = if block & INTERIOR != 0 { [0.0; 3] } else { [0.0, 1.0, 0.0] };
                shader_beam_light(words, orig, beam, false, p, normal)
            };

            let world = built(centre);
            let shut = |v: [usize; 3]| world_opaque(VoxelPos::new(v[0] as i32, v[1] as i32, v[2] as i32));
            let [mut lit, mut shadowed, mut under_shut] = [0; 3];
            for quarters in 0..4 {
                let beam = Beam::new(WIDEST, MAX_LIGHT, &from, quarters * quarter, 0);
                for n in (0..VOLUME).step_by(5) {
                    let (x, y, z) = local_xyz(n);
                    if shut([x, y, z]) {
                        continue;
                    }
                    let slope = some_slope(n);
                    let quad = Quad::top([x, y, z], 1, slope, [Corner { light: 0, ao: 3 }; 4]);
                    under_shut += u32::from(shut([x, y + 1, z]));
                    for triangle in triangles(quad) {
                        if shut(shown(&triangle, [x, y, z])) {
                            continue;
                        }
                        for weight in weights() {
                            let p = within(&triangle, weight);
                            // On the lattice it is a face, whose light the sim has out of it.
                            let out = if lattice(&triangle).is_some() { 1.0 / 256.0 } else { 0.0 };
                            let sim = f32::from(beam.light_at([p[0], p[1] + out, p[2]], world_opaque));
                            let drawn = drawn_by(&world, &beam, triangle[2].block, p);
                            assert!(drawn >= sim, "{slope:?} at {p:?}: {drawn} under {sim}");
                            lit += u32::from(sim > 0.0);
                            shadowed += u32::from(sim == 0.0 && beam.reach(p).is_some_and(|level| level >= 1.0));
                        }
                    }
                }
            }
            assert!(lit > 1000 && shadowed > 1000 && under_shut > 10, "{lit} {shadowed} {under_shut}");

            // A walk that passes a thousandth under an opaque corner: a 256th up, it is blocked.
            let wall = VoxelPos::new(9, 9, 8);
            let words = built_of(centre, |v| v == wall);
            let beam = Beam::new(WIDEST, MAX_LIGHT, &from, quarter, 0);
            let along = (8.999 - eye[1]) / (10.0 - eye[0]);
            let p = [12.5, eye[1] + 4.0 * along, 8.5];
            let block = triangles(Quad::top([12, 9, 8], 1, some_slope(1), [Corner { light: 0, ao: 3 }; 4]))
                .map(|triangle| triangle[2].block)
                .into_iter()
                .find(|block| block & INTERIOR != 0)
                .expect("a slope with a triangle inside its voxel");
            let sim = f32::from(beam.light_at(p, |v| v == wall));
            assert!(sim > 0.0, "the walk passes under the corner");
            assert!(drawn_by(&words, &beam, block, p) >= sim);

            // A walk that passes just over an opaque voxel to a point a ten-thousandth from its
            // voxel's side: ending further in, it is blocked.
            let wall = VoxelPos::new(10, 8, 8);
            let words = built_of(centre, |v| v == wall);
            let eye = [8.5, 8.625_032, 8.5];
            let from = MorkPosition { chunk: [0; 3], offset: eye.map(|at| at / VOXELS_PER_METRE as f32) };
            let beam = Beam::new(WIDEST, MAX_LIGHT, &from, quarter, 0);
            let p = [12.0001, 9.5, 8.5];
            let along_z = Slope { rises: [0, 64, 0, 64], diagonal: Diagonal::Main };
            let block = triangles(Quad::top([12, 9, 8], 1, along_z, [Corner { light: 0, ao: 3 }; 4]))[0][2].block;
            assert!(block & INTERIOR != 0);
            let sim = f32::from(beam.light_at(p, |v| v == wall));
            assert!(sim > 0.0, "the walk passes over the voxel");
            assert!(drawn_by(&words, &beam, block, p) >= sim);
        }

        #[test]
        fn a_corner_lifted_a_whole_voxel_is_shaded_by_the_layer_above() {
            // A floor, and on it a block, or a wall two high, toward +x of the slope's voxel; then the
            // block again with a ceiling over the slope's voxel.
            let (floor, x, z) = (MESHED + 5, MESHED + 8, MESHED + 8);
            let stone = test_block("stone");
            let occluded = |raised: usize, ceiling: bool| {
                let volume = laid(|at| {
                    let block = at[0] == x + 1 && at[2] == z && (floor..floor + raised).contains(&at[1]);
                    let shut = block || at[1] < floor || ceiling && at == [x, floor + 1, z];
                    if shut { stone } else { AIR }
                });
                // The two corners toward the block stand a whole voxel up.
                slope_corners(&volume, volume_index(x, floor, z), [0, 0, 64, 64]).map(|corner| corner.ao)
            };
            assert_eq!(occluded(1, false), [3; 4], "floor beside: nothing stands over the raised corners");
            // Quad corners 2 and 3 are the ones toward +x.
            assert_eq!(occluded(2, false), [3, 3, 2, 2], "a wall stands over them");
            assert_eq!(occluded(1, true), [3, 3, 2, 2], "shut above its own cell, as the flat corner is");
        }

        #[test]
        fn a_ladder_s_face_is_drawn_in_its_voxel_and_a_carried_light_lights_it_as_its_wall_s_face() {
            const ACROSS: [f32; 5] = [0.0, 0.05, 0.5, 0.95, 1.0];
            let corner = VoxelPos::new(-6, -6, -6);
            let at = [corner.x, corner.y, corner.z];
            let bytes = rough_grid(corner, 31, WHOLE);
            let (reach, words) = (reach_of(&bytes), words(&bytes));
            for ((facing, ..), quad) in ladder_faces() {
                let (axis, ua, va) = AXES[quad.face() / 2];
                let origin = quad.origin().map(|c| c as i32);
                // The ladder's voxel, under a top and on a panel's side of the wall; and the voxel in
                // front of the face, whose light a face is drawn no darker than.
                let mut own = origin;
                own[axis] -= i32::from(quad.face() % 2 == 0 || axis == 1);
                let mut front = origin;
                front[axis] -= i32::from(quad.face() % 2 == 0);
                for (fu, fv) in ACROSS.into_iter().flat_map(|fu| ACROSS.into_iter().map(move |fv| (fu, fv))) {
                    let mut p = origin.map(|c| c as f32);
                    p[ua] += fu;
                    p[va] += fv;
                    let drawn = drawn_at(quad, p);
                    let seen = format!("facing {facing} {quad:?} at {p:?}");
                    if axis == 1 {
                        assert_eq!(drawn, p, "{seen}: a top lies where it is meshed");
                    } else {
                        assert!(
                            (drawn[axis] - p[axis]).abs() > f32::EPSILON && drawn[axis].floor() as i32 == own[axis],
                            "{seen}: {drawn:?}"
                        );
                    }
                    let (lit, wall_s) = (
                        pictured_carried(&words, &reach, at, quad.face(), 0, 0, drawn),
                        pictured_carried(&words, &reach, at, quad.face(), 0, 0, p),
                    );
                    assert_eq!(lit, wall_s, "{seen}: lit as the face it stands for");
                    assert!(lit >= carried_cell(&words, 0, less(front, at)), "{seen}: no darker than in front");
                }
            }
        }

        #[test]
        fn a_ladder_s_rails_run_up_its_climb_and_its_rungs_cross_them() {
            const SAMPLES: usize = 100;
            let mut tops = 0;
            for ((facing, axis, _), quad) in ladder_faces() {
                let normal = quad.face() / 2;
                let across = across(axis);
                // A panel is climbed up, a top over toward the wall.
                let climb = if normal == 1 { axis } else { 1 };
                tops += usize::from(normal == 1);
                let (_, ua, va) = AXES[normal];
                assert_eq!([across, climb].map(|k| k == ua || k == va), [true; 2], "facing {facing} {quad:?}");
                let drawn = |a: f32, c: f32| {
                    let mut p = quad.origin().map(|c| c as f32);
                    p[across] += a;
                    p[climb] += c;
                    !cut(quad, drawn_at(quad, p))
                };
                let at = |i: usize| i as f32 / SAMPLES as f32;
                // How many bands are drawn along a line round the voxel.
                let bands = |on: &dyn Fn(f32) -> bool| {
                    (0..SAMPLES).filter(|&i| on(at(i)) && !on(at(i + SAMPLES - 1) - 1.0)).count()
                };
                let seen = format!("facing {facing} {quad:?}");
                assert!((0..SAMPLES).all(|i| drawn(0.12, at(i)) && drawn(0.88, at(i))), "{seen}: rails all the way up");
                assert!(
                    (0..SAMPLES).all(|i| !drawn(0.02, at(i)) && !drawn(0.98, at(i))),
                    "{seen}: a gap at a lone ladder's sides"
                );
                assert_eq!(bands(&|c| drawn(0.5, c)), 2, "{seen}: two rungs a voxel");
                assert_eq!(bands(&|a| drawn(a, 0.0)), 2, "{seen}: two rails between rungs");
            }
            assert_eq!(tops, FACINGS.len(), "each facing's run has its top");
        }

        /// A ladder voxel for `ladders_side_by_side_are_drawn_as_one`: its place across the ladder and its
        /// row, from the chunk's origin (`usize::MAX` is the chunk before), its facing, and whether a
        /// ladder is to be joined to it on its lower side and its higher.
        type Placed = (usize, usize, usize, [bool; 2]);

        #[test]
        fn ladders_side_by_side_are_drawn_as_one() {
            for (facing, axis, toward_wall) in FACINGS {
                let (opposite, turned) = ((facing + 2) % 4, (facing + 1) % 4);
                // Columns of unlike heights: three wide at row 4, two at row 5, one at row 6, with a ladder
                // of another facing at either end, which joins nothing. Then a pair across each of the
                // chunk's sides.
                let placed: [Placed; 12] = [
                    (3, 4, facing, [false, true]),
                    (4, 4, facing, [true, true]),
                    (5, 4, facing, [true, false]),
                    (6, 4, opposite, [false, false]),
                    (3, 5, facing, [false, true]),
                    (4, 5, facing, [true, false]),
                    (2, 5, turned, [false, false]),
                    (3, 6, facing, [false, false]),
                    (0, 8, facing, [true, false]),
                    (usize::MAX, 8, facing, [false, true]),
                    (EDGE - 1, 10, facing, [false, true]),
                    (EDGE, 10, facing, [true, false]),
                ];
                let across = across(axis);
                let layer = if toward_wall { WALL - 1 } else { WALL + 1 };
                let volume = laid(|at| {
                    let local = at.map(|c| c.wrapping_sub(crate::world::light::CENTRE));
                    let here = placed.iter().find(|p| local[axis] == layer && (local[across], local[1]) == (p.0, p.1));
                    here.map_or(AIR, |p| test_ladder(p.2))
                });
                let quads = meshed(&volume, 0);
                let mut seen_at = Vec::new();
                for quad in quads.iter().filter(|quad| quad.is_ladder()) {
                    if quad.block() != test_ladder(facing) {
                        assert_eq!(quad.0[1] & (JOINED_LOW_BIT | JOINED_HIGH_BIT), 0, "facing {facing}: {quad:?}");
                        continue;
                    }
                    let row = quad.origin()[1] - usize::from(quad.face() == 3);
                    let &(column, _, _, joined) = placed
                        .iter()
                        .find(|p| (p.0, p.1) == (quad.origin()[across], row))
                        .expect("a face of a ladder placed");
                    seen_at.push((column, row, quad.face() == 3));
                    let climb = if quad.face() == 3 { axis } else { 1 };
                    let drawn = |a: f32, c: f32| {
                        let mut p = quad.origin().map(|c| c as f32);
                        p[across] += a;
                        p[climb] += c;
                        !cut(*quad, drawn_at(*quad, p))
                    };
                    let seen = format!("facing {facing}, the ladder at {column} {row}: {quad:?}");
                    // Between rungs, and on a rung.
                    let (between, rung) = (0.0, 0.25);
                    for (side, rail_at, edge) in [(1, 0.88, 0.98), (0, 0.12, 0.02)] {
                        assert_eq!(drawn(rail_at, between), !joined[side], "{seen}: side {side}'s rail");
                        assert_eq!(drawn(edge, rung), joined[side], "{seen}: side {side}'s rung to the edge");
                        assert!(drawn(rail_at, rung), "{seen}: side {side}'s rung");
                        // At the edge itself and a hair past it, where rounding can put a fragment.
                        let (at_edge, outward) = if side == 0 { (0.0, -1e-4) } else { (1.0, 1e-4) };
                        for a in [at_edge, at_edge + outward] {
                            assert_eq!(drawn(a, rung), joined[side], "{seen}: side {side}'s rung at {a}");
                        }
                    }
                    assert!(drawn(0.5, rung) && !drawn(0.5, between), "{seen}: the rungs' middle");
                }
                // The chunk before and the one after hold their own ladders' faces.
                for &(column, row, ..) in placed.iter().filter(|p| p.0 < EDGE && p.2 == facing) {
                    assert!(seen_at.contains(&(column, row, false)), "facing {facing}: a panel at {column} {row}");
                }
                for (column, row) in [(3, 6), (4, 5), (5, 4), (0, 8), (EDGE - 1, 10)] {
                    assert!(seen_at.contains(&(column, row, true)), "facing {facing}: a top at {column} {row}");
                }
            }
        }

        const CARRIED_AT_POINT_GLSL: [&str; 8] = [
            "vec3 off = abs(p - carried_reach[i].xyz);",
            "if (off.x + off.y + off.z > carried_reach[i].w + 4.5) {",
            "vec3 q = p - 0.5;",
            "vec3 f = q - vec3(b);",
            "c[k] = carried_cell(i, 0, b + ivec3(k & 1, k >> 2, (k >> 1) & 1));",
            "float low = mix(mix(c[0], c[1], f.x), mix(c[2], c[3], f.x), f.z);",
            "float high = mix(mix(c[4], c[5], f.x), mix(c[6], c[7], f.x), f.z);",
            "return max(c[in_it.x + 4 * in_it.y + 2 * in_it.z], mix(low, high, f.y));",
        ];

        /// `actors_render.c`'s `carried_at_point` and the test it is asked after: a carried light's level
        /// at `p`, in voxels from its grid's lowest corner.
        fn carried_at_point(words: &[u32], reach: &Reach, p: [f32; 3]) -> f32 {
            if passed_over(reach, [0; 3], p, 4.5) {
                return 0.0;
            }
            let q = p.map(|c| c - 0.5);
            let b = q.map(|c| c.floor() as i32);
            let f: [f32; 3] = std::array::from_fn(|k| q[k] - b[k] as f32);
            let c: [f32; 8] = std::array::from_fn(|k| {
                carried_cell(words, 0, [b[0] + (k & 1) as i32, b[1] + (k >> 2) as i32, b[2] + ((k >> 1) & 1) as i32])
            });
            let low = mix_of(mix_of(c[0], c[1], f[0]), mix_of(c[2], c[3], f[0]), f[2]);
            let high = mix_of(mix_of(c[4], c[5], f[0]), mix_of(c[6], c[7], f[0]), f[2]);
            let in_it: [i32; 3] = std::array::from_fn(|k| p[k].floor() as i32 - b[k]);
            c[(in_it[0] + 4 * in_it[1] + 2 * in_it[2]) as usize].max(mix_of(low, high, f[1]))
        }

        #[test]
        fn an_actor_is_drawn_no_darker_than_a_carried_light_lights_the_voxel_it_shows() {
            for (salt, radius) in [(11, WHOLE), (12, 6)] {
                let bytes = rough_grid(VoxelPos::new(-7, 3, -30), salt, radius);
                let (reach, words) = (reach_of(&bytes), words(&bytes));
                let span = (CARRIED_GRID_SIDE as u32 + 2) * 100;
                for i in 0..20_000u32 {
                    let h = i.wrapping_mul(0x9e37_79b1);
                    // Points over the grid and a voxel past it, a few hundredths of a voxel apart, edges
                    // and centres among them.
                    let p = [h % 3109, (h >> 11) % 3109, (h >> 22) % 997].map(|c| (c % span) as f32 / 100.0 - 1.0);
                    let voxel = p.map(|c| c.floor() as i32);
                    assert!(carried_at_point(&words, &reach, p) >= carried_cell(&words, 0, voxel), "at {p:?}");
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
            // Each stage's lines are sought in its own source: both declare some, `INTERIOR` among
            // them, and the other stage's copy must not stand for a line changed in one.
            let (vertex, fragment) = TERRAIN_C
                .split_once("static const char *const TERRAIN_VS =")
                .and_then(|(_, rest)| rest.split_once("static const char *const TERRAIN_FS_HEAD ="))
                .and_then(|(vertex, rest)| Some((vertex, rest.split_once("typedef struct TerrainPlacement")?.0)))
                .expect("terrain.c declares its vertex stage, then its fragment stage, then what places them");
            let sources: [(&str, &str, &[&str]); 15] = [
                ("terrain.c", vertex, &VERTEX_GLSL),
                ("terrain.c", vertex, &LADDER_VERTEX_GLSL),
                ("terrain.c", fragment, &FLAT_BITS_GLSL),
                ("sky.h", SKY_H, &SKY_LIT_GLSL),
                ("sky.c", SKY_C, &SKY_FLOOR_C),
                ("carried.h", CARRIED_H, &CARRIED_CELL_GLSL),
                ("carried.c", CARRIED_C, &CARRIED_REACH_C),
                ("terrain.c", fragment, &CARRIED_LIGHT_GLSL),
                ("actors_render.c", ACTORS_RENDER_C, &CARRIED_AT_POINT_GLSL),
                ("sky.h", SKY_H, &BRIGHTNESS_GLSL),
                ("carried.h", CARRIED_H, &GATHERED_GLSL),
                ("terrain.c", fragment, &GATHERED_TERRAIN_GLSL),
                ("actors_render.c", ACTORS_RENDER_C, &GATHERED_ACTORS_GLSL),
                ("carried.c", CARRIED_C, &LISTED_BY_COLOUR_C),
                ("terrain.c", fragment, &LADDER_GLSL),
            ];
            for (name, source, lines) in sources {
                for line in lines {
                    assert!(source.contains(line), "client/src/{name} no longer says `{line}`: change its copy here");
                }
            }
            let (vertex, fragment) = (shader_text(vertex), shader_text(fragment));
            let rise = format!("const float RISE_ONE = {RISE_ONE}.0;\n");
            assert!(vertex.contains(&rise), "client/src/terrain.c counts a rise otherwise than `{rise}`");
            let blocks = VERTEX_BLOCKS_GLSL.iter().map(|block| (&vertex, block));
            for (stage, block) in blocks.chain(INTERIOR_BLOCKS_GLSL.iter().map(|block| (&fragment, block))) {
                assert!(stage.contains(block), "client/src/terrain.c no longer says `{block}`: change its copy here");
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

    /// A volume under open sky, each voxel as `fill` says by its place in the volume.
    fn laid(fill: impl Fn([usize; 3]) -> MorkBlockId) -> LightVolume {
        let table = test_shared().table();
        let mut volume = LightVolume::new();
        volume.begin(ChunkPos::new(0, 0, 0), [&[NO_TOP; AREA]; NEIGHBOUR_COLUMNS]);
        for n in 0..NEIGHBOURS {
            let corner = neighbour_offset(n).map(|d| (d + 1) as usize * EDGE);
            let blocks = (0..VOLUME).map(|i| {
                let (x, y, z) = local_xyz(i);
                fill([corner[0] + x, corner[1] + y, corner[2] + z])
            });
            volume.lay(n, blocks, &table);
        }
        volume.flood(&table);
        volume
    }

    /// The facings, each with the axis it lies along and whether it points that axis's positive way.
    const FACINGS: [(usize, usize, bool); 4] = [(0, 2, true), (1, 0, true), (2, 2, false), (3, 0, false)];

    /// Chunk-local, where `run_against_a_wall` lays its wall along the facing's axis, and its run of
    /// ladders across that axis and up.
    const WALL: usize = 8;
    const RUN_COLUMN: usize = 5;
    const RUN_FOOT: usize = 4;
    const RUN_TOP: usize = 6;

    /// The horizontal axis across a ladder facing along `axis`.
    fn across(axis: usize) -> usize {
        if axis == 2 { 0 } else { 2 }
    }

    /// A volume of a wall through it across the axis of a facing of `FACINGS`, a run of ladders of
    /// that facing against it, a lamp on their side, so the wall's two sides are lit unequally, and a
    /// stone beside the run's foot, which shades its panel on that side only.
    fn run_against_a_wall((facing, axis, toward_wall): (usize, usize, bool)) -> LightVolume {
        let (stone, lamp, ladder) = (test_block("stone"), test_block("lamp"), test_ladder(facing));
        let away = |by: usize| if toward_wall { WALL - by } else { WALL + by };
        let across = across(axis);
        laid(|at| {
            let local = at.map(|c| c.wrapping_sub(CENTRE));
            let in_run = local[axis] == away(1) && local[across] == RUN_COLUMN;
            if at[axis] == CENTRE + WALL {
                stone
            } else if in_run && (RUN_FOOT..=RUN_TOP).contains(&local[1]) {
                ladder
            } else if local[axis] == away(1) && local[across] == RUN_COLUMN + 1 && local[1] == RUN_FOOT {
                stone
            } else if local[axis] == away(4) && local[across] == RUN_COLUMN && local[1] == RUN_FOOT {
                lamp
            } else {
                AIR
            }
        })
    }

    #[test]
    fn a_ladder_s_panel_is_its_wall_s_face_lit_from_the_ladder_s_side() {
        let (wall, column, bottom, top) = (WALL, RUN_COLUMN, RUN_FOOT, RUN_TOP);
        for (facing, axis, toward_wall) in FACINGS {
            let ladder = test_ladder(facing);
            let across = across(axis);
            let volume = run_against_a_wall((facing, axis, toward_wall));
            let quads = meshed(&volume, 0);
            let ladders: Vec<_> = quads.iter().filter(|quad| quad.block() == ladder).collect();
            assert_eq!(ladders.len(), 4, "facing {facing}: three panels and the run's top, no cube face");
            let (near, far) = (2 * axis + usize::from(!toward_wall), 2 * axis + usize::from(toward_wall));
            let plane = |face: usize| wall + face % 2;
            for y in bottom..=top {
                let mut origin = [0; 3];
                origin[axis] = plane(near);
                origin[across] = column;
                origin[1] = y;
                let on = |face: usize, ladder_s: bool| {
                    let mut at = origin;
                    at[axis] = plane(face);
                    quads
                        .iter()
                        .find(|quad| {
                            quad.face() == face && quad.origin() == at && quad.rungs_along().is_some() == ladder_s
                        })
                        .copied()
                        .unwrap_or_else(|| panic!("facing {facing}: a face {face} at {at:?}"))
                };
                let (panel, wall_s, behind) = (on(near, true), on(near, false), on(far, false));
                assert_eq!(panel.block(), ladder, "facing {facing}");
                assert_eq!(panel.rungs_along(), Some(across), "facing {facing}: rungs lie across the ladder");
                let corners = |quad: Quad| (0..4).map(|k| quad.corner(k)).collect::<Vec<_>>();
                assert_eq!(corners(panel), corners(wall_s), "facing {facing} y {y}: lit and shaded as its wall's face");
                if y == bottom {
                    let shaded = corners(panel).iter().filter(|c| c.ao < 3).count();
                    assert_eq!(shaded, 2, "facing {facing}: the foot's panel is shaded on the stone's side only");
                }
                assert!(
                    corners(panel).iter().all(|c| block(c.light) > 0)
                        && corners(behind).iter().all(|c| block(c.light) == 0),
                    "facing {facing} y {y}: lit from the ladder's side, not the wall's other"
                );
            }
        }
    }

    #[test]
    fn a_run_s_top_draws_its_top_face_where_nothing_covers_it() {
        let (stone, lamp) = (test_block("stone"), test_block("lamp"));
        // Chunk-local columns against a wall at z 8: a run of facing 0 under one of facing 1, which
        // ends the first run there; and a run under stone, which covers its top. A lamp above them
        // lights each top's voxel above brighter than the top's own, so a top lit from the wrong one
        // shows. `stone_at` puts stone in place of a ladder, whose top face is the top's twin.
        let (under_another, covered) = (3, 6);
        let scene = |stone_at: Option<usize>| {
            laid(move |at| {
                let [x, y, z] = at.map(|c| c.wrapping_sub(CENTRE));
                match (x, y, z) {
                    (_, _, 8) => stone,
                    (x, y, 7) if x == under_another && Some(y) == stone_at => stone,
                    (x, 2..=4, 7) if x == under_another || x == covered => test_ladder(0),
                    (x, 5, 7) if x == under_another => test_ladder(1),
                    (x, 5, 7) if x == covered => stone,
                    (x, 7, 5) if x == under_another => lamp,
                    _ => AIR,
                }
            })
        };
        let volume = scene(None);
        let quads = meshed(&volume, 0);
        let tops: Vec<_> = quads.iter().filter(|quad| quad.rungs_along().is_some() && quad.face() == 3).collect();
        let at = |x: usize, y: usize| tops.iter().find(|quad| quad.origin() == [x, y, 7]).copied().copied();
        let corners = |quad: Quad| (0..4).map(|k| quad.corner(k)).collect::<Vec<_>>();
        for (y, facing, along) in [(5, 0, 0), (6, 1, 2)] {
            let top = at(under_another, y).unwrap_or_else(|| panic!("the run of facing {facing} ends with its top"));
            assert_eq!((top.block(), top.rungs_along()), (test_ladder(facing), Some(along)));
            let [own, above] =
                [y - 1, y].map(|y| volume.light(volume_index(CENTRE + under_another, CENTRE + y, CENTRE + 7)));
            assert_ne!(own, above, "the top's voxel and the one above it are lit unequally");
            let twin = meshed(&scene(Some(y - 1)), 0);
            let stone_s = twin
                .iter()
                .find(|quad| quad.face() == 3 && quad.origin() == [under_another, y, 7] && quad.block() == stone)
                .copied()
                .unwrap_or_else(|| panic!("the stone in place of the top's voxel shows its top at y {y}"));
            assert_eq!(corners(top), corners(stone_s), "y {y}: lit and shaded as a cube's top from the voxel above");
        }
        assert!(at(covered, 5).is_none(), "a top under stone is hidden");
        assert_eq!(tops.len(), 2, "no top inside a run: {tops:?}");
    }

    #[test]
    fn a_ladder_across_a_chunk_s_side_is_drawn_as_one_within_a_chunk() {
        let (stone, lamp) = (test_block("stone"), test_block("lamp"));
        // In the chunk at the origin's coordinates: a run of facing 0 against a wall at z 8 from y 14
        // to the chunk above's y 1, one that ends at the chunk's top, its voxel above lit by a lamp
        // in the chunk above, and a ladder of facing 1 whose wall is the chunk at +x's.
        let (crossing, ending) = (5, 9);
        let world = |[x, y, z]: [usize; 3]| match (x, y, z) {
            (_, _, 8) | (16, _, 3) => stone,
            (x, 14..=17, 7) if x == crossing => test_ladder(0),
            (x, 12..=15, 7) if x == ending => test_ladder(0),
            (x, 18, 5) if x == ending => lamp,
            (15, 10, 3) => test_ladder(1),
            _ => AIR,
        };
        let chunk = |offset: [usize; 3]| {
            laid(move |at| world(std::array::from_fn(|k| (at[k] + offset[k]).wrapping_sub(CENTRE))))
        };
        let volume = chunk([0; 3]);
        let quads = meshed(&volume, 0);
        let ladder_s = |quads: &[Quad], face: usize, origin: [usize; 3]| {
            quads
                .iter()
                .find(|quad| quad.rungs_along().is_some() && quad.face() == face && quad.origin() == origin)
                .copied()
        };
        assert!(ladder_s(&quads, 4, [crossing, 15, 8]).is_some(), "the crossing run's panel up to the chunk's top");
        assert!(ladder_s(&quads, 3, [crossing, 16, 7]).is_none(), "and no top where it goes on above");
        let top = ladder_s(&quads, 3, [ending, EDGE, 7]).expect("the run ending at the chunk's top has its top");
        let [own, above] = [15, 16].map(|y| volume.light(volume_index(CENTRE + ending, CENTRE + y, CENTRE + 7)));
        assert!(block(above) > block(own), "the voxel above, in the chunk above, is the brighter");
        assert!((0..4).all(|k| block(top.corner(k).light) >= block(above)), "the top is lit from the voxel above");
        let above_s = meshed(&chunk([0, EDGE, 0]), 0);
        assert!(ladder_s(&above_s, 4, [crossing, 1, 8]).is_some(), "the chunk above draws the run on");
        assert!(ladder_s(&above_s, 3, [crossing, 2, 7]).is_some(), "up to its top");
        assert!(above_s.iter().all(|quad| quad.origin()[0] != ending || quad.rungs_along().is_none()), "{above_s:?}");
        // The panel on a wall in the chunk at +x stands on the chunk's side, as that wall's face.
        let panel = ladder_s(&quads, 0, [EDGE, 10, 3]).expect("a panel on the chunk's side");
        let beside = meshed(&chunk([EDGE, 0, 0]), 0);
        let wall_s = beside.iter().find(|quad| quad.face() == 0 && quad.origin() == [0, 10, 3]).copied();
        let corners = |quad: Quad| (0..4).map(|k| quad.corner(k)).collect::<Vec<_>>();
        assert_eq!(wall_s.map(corners), Some(corners(panel)), "lit and shaded as its wall's face");
    }

    #[test]
    fn a_lone_ladder_has_faces_and_a_coarse_mesh_takes_it_as_air() {
        let stone = test_block("stone");
        let ladder_at = [CENTRE + 5, CENTRE + 1, CENTRE + 5];
        let lone = laid(|at| if at == ladder_at { test_ladder(0) } else { AIR });
        assert!(Mesher::has_faces(&lone), "its panel and its top");
        assert_eq!(meshed(&lone, 0).len(), 2);
        for level in 1..=COARSE_LEVELS {
            assert!(meshed(&lone, level).is_empty(), "level {level}: no cell is drawn for a ladder");
        }
        // Stone below the ladder in its cell at every coarse level: the cell is drawn as the stone,
        // though the ladder is its topmost block.
        let on_stone = laid(|at| match at {
            _ if at == ladder_at => test_ladder(0),
            [x, y, z] if [x, y + 1, z] == ladder_at => stone,
            _ => AIR,
        });
        for level in 1..=COARSE_LEVELS {
            let quads = meshed(&on_stone, level);
            assert!(!quads.is_empty() && quads.iter().all(|quad| quad.block() == stone), "level {level}: {quads:?}");
        }
    }

    #[test]
    fn a_mesh_s_ladders_come_after_its_other_quads_and_page_apart() {
        for facing in FACINGS {
            let quads = meshed(&run_against_a_wall(facing), 0);
            let first = quads.iter().position(|quad| quad.is_ladder()).expect("the run's faces");
            assert!(
                first > 0 && quads[first..].iter().all(|quad| quad.is_ladder()),
                "facing {}: ladders last",
                facing.0
            );
            for page in paged(&quads) {
                let ladders = page_header(ChunkPos::new(0, 0, 0), page)[3].cast_unsigned() & PAGE_LADDERS != 0;
                assert!(page.iter().all(|quad| quad.is_ladder() == ladders), "facing {}: {page:?}", facing.0);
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
        // A round trip alone would let both Rust sides move while the shader still reads the old
        // layout: the words are pinned, and read back through the vertex stage's copy too.
        let read =
            |quad: Quad, ladders: bool| (0..4).map(|id| carried_picture::vertex(quad, id, ladders)).collect::<Vec<_>>();
        // A face of every voxel and coarse ones, of +z: its strip's vertices are corners 1, 2, 0, 3.
        for level in 0..=COARSE_LEVELS {
            let edge = 1 << level;
            let quad = Quad::new(Grid::coarse(level), [12, 4, 8], 5, 1500, corners);
            assert_eq!(quad.0, [0x31dd_c84c, 0x5000_0000 | level as u32, 0x007a_01f3]);
            let made = (quad.origin(), quad.face(), quad.size(), quad.block(), quad.level());
            assert_eq!(made, ([12, 4, 8 + edge], 5, (edge, edge), 1500, level));
            assert_eq!((0..4).map(|k| quad.corner(k)).collect::<Vec<_>>(), corners);
            assert_eq!(quad.rungs_along(), None);
            for (vertex, k) in read(quad, false).into_iter().zip([1, 2, 0, 3]) {
                let mut at = quad.origin();
                at[0] += if k == 1 || k == 2 { edge } else { 0 };
                at[1] += if k >= 2 { edge } else { 0 };
                let corner = corners[k];
                assert_eq!(vertex.at, at.map(|c| c as u32 * 16), "level {level} corner {k}");
                let light = [sky(corner.light), block(corner.light), corner.ao].map(u32::from);
                assert_eq!(vertex.light, light, "level {level} corner {k}");
                let said = (vertex.face, vertex.block & 0xffff, carried_picture::coarse_of(vertex.block));
                assert_eq!(said, (5, 1500, level as u32));
            }
        }
        // A sloped top and two risers over the voxel (12, 4, 8). Their vertices are the corners their
        // strip takes, turned by one for `Anti`, each on the lattice at its corner, its rise apart.
        let voxel = [12, 4, 8];
        let model = |diagonal| Slope { rises: [0, 16, 32, 64], diagonal };
        let sloped = [
            (Quad::top(voxel, 1500, model(Diagonal::Main), corners), [0x31dd_c84c, 0xb410_0800], 3, [1, 2, 0, 3]),
            (Quad::top(voxel, 1500, model(Diagonal::Anti), corners), [0xb1dd_c84c, 0xb410_0800], 3, [2, 3, 1, 0]),
            (Quad::riser(voxel, 1, 1500, [16, 64], corners), [0x31dd_c84c, 0x9010_0800], 1, [1, 2, 0, 3]),
            (Quad::riser(voxel, 4, 1500, [16, 64], corners), [0x31dd_c84c, 0xc210_0000], 4, [3, 2, 0, 1]),
        ];
        // Each corner's offset across and its rise, in the quad's corner order.
        let across = |face, k: usize| {
            let (u, v) = ([0, 1, 1, 0][k], [0, 0, 1, 1][k]);
            match face {
                3 => ([v, 0, u], [0, 16, 64, 32][k]),
                1 => ([1, 0, v], [0, 16, 64, 0][k]),
                _ => ([u, 0, 0], [0, 0, 64, 16][k]),
            }
        };
        for (quad, [shape, field], face, strip) in sloped {
            assert_eq!(quad.0, [shape, field, 0x007a_01f3], "{quad:?}");
            assert_eq!((quad.face(), quad.size(), quad.block(), quad.level()), (face, (1, 1), 1500, 0), "{quad:?}");
            assert_eq!((0..4).map(|k| quad.corner(k)).collect::<Vec<_>>(), corners);
            for (vertex, k) in read(quad, false).into_iter().zip(strip) {
                let (offset, rise) = across(face, k);
                let at: [u32; 3] = std::array::from_fn(|axis| (voxel[axis] + offset[axis]) as u32 * 16);
                let corner = corners[k];
                assert_eq!((vertex.at, vertex.rise), (at, rise), "face {face} corner {k}");
                let light = [sky(corner.light), block(corner.light), corner.ao].map(u32::from);
                // Above the facing an interior's face holds its shade.
                assert_eq!((vertex.light, vertex.face & 7), (light, face as u32), "face {face} corner {k}");
            }
        }
        // A riser is seen from the side it faces, a top from above and from where it tilts.
        assert_eq!(sloped[2].0.facings(), 1 << 1);
        assert_eq!(sloped[3].0.facings(), 1 << 4);
        // Falling toward -x and -z.
        assert_eq!(sloped[0].0.facings(), 1 << 3 | 1 << 0 | 1 << 4);
        // A ladder's face keeps the rest as it was, and says the axis its rungs lie along and the
        // sides it is joined on. A panel, of -z or +z, lies on the side of its voxel opposite its
        // face; a top, of +y, on its face's.
        let voxel = [13, 4, 9];
        for (face, origin) in [(4, [13, 4, 10]), (5, [13, 4, 9]), (3, [13, 5, 9])] {
            let plain = Quad::new(Grid::FINE, voxel, face, 300, corners);
            for (shape, along, bits) in [(MORK_SHAPE_LADDER_FIRST, 0, 0b0100), (MORK_SHAPE_LADDER_FIRST + 1, 2, 0b1100)]
            {
                let facing = Facing::of_shape(shape).expect("a ladder's shape");
                for (joined, joined_bits) in [([false, false], 0), ([true, false], 0x10), ([false, true], 0x20)] {
                    let ladder = plain.of_ladder(facing, joined);
                    assert_eq!(ladder.0, [plain.0[0], plain.0[1] | bits | joined_bits, plain.0[2]]);
                    assert_eq!(ladder.rungs_along(), Some(along));
                    let made = (ladder.origin(), ladder.face(), ladder.size(), ladder.block(), ladder.level());
                    assert_eq!(made, (origin, face, (1, 1), 300, 0));
                    for vertex in read(ladder, true) {
                        let axis = face / 2;
                        let gap = match (axis, face % 2) {
                            (1, _) => 0,
                            (_, 1) => 1,
                            _ => -1,
                        };
                        assert_eq!(vertex.at[axis], (origin[axis] as u32 * 16).wrapping_add_signed(gap), "{ladder:?}");
                        // Rungs along z, joined low, joined high, and the voxel's parity across.
                        let told = [along == 2, joined[0], joined[1], true].map(u32::from);
                        assert_eq!([24, 25, 26, 27].map(|bit| vertex.block >> bit & 1), told, "{ladder:?}");
                        assert_eq!(carried_picture::coarse_of(vertex.block), 0);
                    }
                }
            }
        }
    }
}
