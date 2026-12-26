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
use super::finish::{self, Finisher};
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
///   `-x, +x, -y, +y, -z, +z` order), and its width and height less one, 4 bits each; then
///   `LADDER_BIT`, `RUNGS_ALONG_Z_BIT`, and a 3-bit slant code in bits 28..30 (0 for a regular quad,
///   1..=4 for a diagonal slope by facing, 5 or 6 for a slant's triangular cut side).
/// - `1`: the block, 6 bits; its panel's tone, 3 bits (0 for none, 1 to 7 from darkest to palest) and
///   dirt, 2 bits (0 for clean); then each corner's ambient occlusion, 2 bits each from bit 16 (0
///   darkest, 3 open), then the steps coarser than every voxel its mesh was made at, 8 bits (0 for every
///   voxel), by which the shader lights a coarse face from the cells a carried light is pooled at.
/// - `2`: each corner's light, a byte each (`light::Light`).
///
/// A face with a slid corner sets `SLID_BIT`: it is one voxel square and of every voxel, so its size's
/// bits of word 0 with bits 27 to 30, and bits 11 to 15 and the level's of word 1, hold the four
/// corners' slides instead (`Quad::slide`).
///
/// Corners go round the face counter-clockwise in its (u, v) plane, u × v along the axis: (0, 0),
/// (w, 0), (w, h), (0, h). The axes are (y, z) for an x face, (z, x) for y and (x, y) for z.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Quad(pub [u32; 3]);

/// Marks a ladder's face, its panel or its run's top, which is paged apart (`session::paged`) for
/// the client's ladders' pipeline: it cuts the rungs, and draws a panel, which lies on its wall's
/// plane, a gap off the wall.
pub(crate) const LADDER_BIT: u32 = 1 << 26;

/// Says a ladder face's rungs lie along z, else along x: across the ladder, which a top's own axes
/// do not tell.
const RUNGS_ALONG_Z_BIT: u32 = 1 << 27;

/// Bit shift of the 3-bit slant code in word 0 (0 when `SLID_BIT` is set).
const SLANT_SHIFT: u32 = 28;

/// Says a face's corners slide, so that its size is one voxel and its level 0.
pub(crate) const SLID_BIT: u32 = 1 << 31;

/// A block's number in word 1, below its face's tone and dirt.
const BLOCK_MASK: u32 = 0x3f;
const _: () = assert!(MORK_BLOCK_KINDS <= BLOCK_MASK as usize + 1, "a block's number is read as six bits");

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

    /// The quad as a face of a ladder facing `facing`.
    fn of_ladder(self, facing: Facing) -> Self {
        let along_z = if rungs_axis(facing) == 2 { RUNGS_ALONG_Z_BIT } else { 0 };
        Self([self.0[0] | LADDER_BIT | along_z, self.0[1], self.0[2]])
    }

    /// The quad tagged with a slant code (1..=4 for a diagonal slope, 5 or 6 for a cut side).
    fn with_slant(self, code: u8) -> Self {
        debug_assert!(!self.is_slid() && code <= 6);
        Self([self.0[0] | u32::from(code) << SLANT_SHIFT, self.0[1], self.0[2]])
    }

    /// The quad's slant code (0 for regular faces and slid quads, 1..=4 for slopes, 5..=6 for cut sides).
    pub fn slant(self) -> u8 {
        if self.is_slid() {
            return 0;
        }
        (self.0[0] >> SLANT_SHIFT & 7) as u8
    }

    /// Whether the quad is a slanted block's diagonal slope.
    pub fn is_slope(self) -> bool {
        (1..=4).contains(&self.slant())
    }

    /// The 6-bit mask of axis facings that may see this quad (`session::page_header`): a diagonal
    /// slope faces both `+y` and its open horizontal front.
    pub fn facing_mask(self) -> u32 {
        let slant = self.slant();
        if (1..=4).contains(&slant) {
            let facing =
                Facing::of_slant_shape(super::block::MORK_SHAPE_SLANT_FIRST + slant - 1).expect("a valid slant code");
            let (axis, pos) = facing.direction();
            let front_face = 2 * axis + usize::from(!pos);
            (1 << 3) | (1 << front_face)
        } else {
            1 << self.face()
        }
    }

    /// Whether the quad is a ladder's face, which the client draws apart (`session::page_header`).
    pub fn is_ladder(self) -> bool {
        self.0[0] & LADDER_BIT != 0
    }

    /// The axis the rungs lie along, if the quad is a ladder's face.
    pub fn rungs_along(self) -> Option<usize> {
        self.is_ladder().then_some(if self.0[0] & RUNGS_ALONG_Z_BIT != 0 { 2 } else { 0 })
    }

    pub fn origin(self) -> [usize; 3] {
        let w = self.0[0] as usize;
        [w & 31, w >> 5 & 31, w >> 10 & 31]
    }

    pub fn face(self) -> usize {
        (self.0[0] >> 15 & 7) as usize
    }

    pub fn size(self) -> (usize, usize) {
        if self.is_slid() {
            return (1, 1);
        }
        ((self.0[0] >> 18 & 15) as usize + 1, (self.0[0] >> 22 & 15) as usize + 1)
    }

    pub fn block(self) -> MorkBlockId {
        (self.0[1] & BLOCK_MASK) as MorkBlockId
    }

    /// The steps coarser than every voxel its mesh was made at (`Mesher::mesh_coarse`), 0 for every voxel.
    pub fn level(self) -> usize {
        if self.is_slid() {
            return 0;
        }
        (self.0[1] >> 24) as usize
    }

    /// The face's tone and dirt (`finish`), both 0 where its block states no finish.
    pub fn tone(self) -> (u8, u8) {
        ((self.0[1] >> 6 & 7) as u8, (self.0[1] >> 9 & 3) as u8)
    }

    pub(crate) fn set_tone(&mut self, tone: u8, dirt: u8) {
        self.0[1] |= u32::from(tone) << 6 | u32::from(dirt) << 9;
    }

    pub fn is_slid(self) -> bool {
        self.0[0] & SLID_BIT != 0
    }

    /// How far corner `k` slides along the face's u and v axes, in steps of a third of `MAX_SLIDE_MM`.
    pub fn slide(self, k: usize) -> [i8; 2] {
        if !self.is_slid() {
            return [0; 2];
        }
        let pair = if k < 2 {
            self.0[0] >> 18 & 0xff | (self.0[0] >> 27 & 0xf) << 8
        } else {
            self.0[1] >> 11 & 0x1f | (self.0[1] >> 24 & 0x7f) << 5
        };
        let code = pair >> (6 * (k % 2));
        // Three bits each, two's complement.
        [code & 7, code >> 3 & 7].map(|bits| ((bits << 5) as u8).cast_signed() >> 5)
    }

    /// Slides the corners of a face of one voxel, in its corners' order.
    pub(crate) fn set_slides(&mut self, slides: [[i8; 2]; 4]) {
        if slides == [[0; 2]; 4] {
            return;
        }
        debug_assert!(self.size() == (1, 1) && self.level() == 0 && !self.is_ladder());
        let pair = |a: [i8; 2], b: [i8; 2]| {
            let code = |[u, v]: [i8; 2]| u32::from(u.cast_unsigned() & 7) | u32::from(v.cast_unsigned() & 7) << 3;
            code(a) | code(b) << 6
        };
        let (first, second) = (pair(slides[0], slides[1]), pair(slides[2], slides[3]));
        self.0[0] |= SLID_BIT | (first & 0xff) << 18 | (first >> 8) << 27;
        self.0[1] |= (second & 0x1f) << 11 | (second >> 5) << 24;
    }

    pub fn corner(self, k: usize) -> Corner {
        Corner { light: (self.0[2] >> (8 * k)) as u8, ao: (self.0[1] >> (16 + 2 * k) & 3) as u8 }
    }
}

/// What meshing keeps between chunks, made once so that meshing allocates nothing.
pub struct Mesher {
    /// A coarse mesh's cells: the chunk's own and those around them.
    cells: Vec<Cell>,
    finisher: Finisher,
    /// Leaves the finish off, for the plain side of the look study's comparisons.
    plain: bool,
}

/// `MORK_LOOK_PLAIN` in the client's environment: the look study's switch between plain blocks and their finish.
#[allow(clippy::disallowed_methods, reason = "the look study's switch, on a branch that is never merged")]
fn plain() -> bool {
    static PLAIN: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var_os("MORK_LOOK_PLAIN").is_some());
    *PLAIN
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

/// How much of its face `face` a voxel covers against the neighbour on that side.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cover {
    Empty,
    Full,
    Half(Facing),
}

fn cover(volume: &LightVolume, voxel: usize, face: usize) -> Cover {
    if let Some(facing) = volume.slant(voxel) {
        let (f_axis, f_pos) = facing.direction();
        let back_face = 2 * f_axis + usize::from(f_pos);
        if face == 2 || face == back_face {
            Cover::Full
        } else if face / 2 != 1 && face / 2 != f_axis {
            Cover::Half(facing)
        } else {
            Cover::Empty
        }
    } else if volume.opaque(voxel) {
        Cover::Full
    } else {
        Cover::Empty
    }
}

/// Whether face `face` of `voxel` toward `front` is seen, and if so its slant code (0 for a full
/// square, 5 or 6 for a slanted block's triangular cut side). A ladder has no cube faces.
fn shows(volume: &LightVolume, voxel: usize, front: usize, face: usize) -> Option<u8> {
    let block = volume.id(voxel);
    if block == AIR || volume.ladder(voxel).is_some() {
        return None;
    }
    let front_cover = cover(volume, front, face ^ 1);
    if let Some(facing) = volume.slant(voxel) {
        match cover(volume, voxel, face) {
            Cover::Empty => None,
            Cover::Full => (front_cover != Cover::Full).then_some(0),
            Cover::Half(f) => (front_cover != Cover::Full && front_cover != Cover::Half(f))
                .then_some(if facing.direction().1 { 5 } else { 6 }),
        }
    } else {
        (front_cover != Cover::Full && volume.id(front) != block).then_some(0)
    }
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

impl Mesher {
    pub fn new() -> Self {
        Self { cells: Vec::with_capacity(MAX_CELLS), finisher: Finisher::new(), plain: plain() }
    }

    /// Whether the centre chunk of `volume`, laid, has any face to draw: most chunks of a view
    /// distance are all air or buried, and need no light.
    pub fn has_faces(volume: &LightVolume) -> bool {
        (0..VOLUME).any(|i| {
            let (x, y, z) = local_xyz(i);
            let voxel = volume_index(CENTRE + x, CENTRE + y, CENTRE + z);
            // A ladder always draws its panel, and a slant always draws its slope.
            volume.ladder(voxel).is_some()
                || volume.slant(voxel).is_some()
                || (0..6).any(|face| {
                    let step = if face % 2 == 1 { STEP[face / 2] } else { -STEP[face / 2] };
                    shows(volume, voxel, voxel.wrapping_add_signed(step), face).is_some()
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
        Self::slants(volume, out);
        if !self.plain {
            self.finisher.near(volume, out);
        }
        Self::ladders(volume, out);
    }

    /// The centre chunk's slanted blocks' diagonal slopes. Each sits on the block's low corner as a
    /// `+y` quad whose uphill edge the shader lifts by the cell edge, lit from the open space in
    /// front of and above each edge so that adjacent slants share exact corner light.
    fn slants(volume: &LightVolume, out: &mut Vec<Quad>) {
        for i in 0..VOLUME {
            let (x, y, z) = local_xyz(i);
            let voxel = volume_index(CENTRE + x, CENTRE + y, CENTRE + z);
            let Some(facing) = volume.slant(voxel) else {
                continue;
            };
            let block = volume.id(voxel);
            let (f_axis, f_pos) = facing.direction();
            let front_step = if f_pos { -STEP[f_axis] } else { STEP[f_axis] };
            let side_axis = if f_axis == 2 { 0 } else { 2 };
            let above = voxel.wrapping_add_signed(STEP[1]);
            let front = voxel.wrapping_add_signed(front_step);
            let diag = above.wrapping_add_signed(front_step);
            let slant_code = 1 + facing.index();
            // Face 3 (+y): u = z (axis 2), v = x (axis 0), corners (-1,-1),(1,-1),(1,1),(-1,1).
            let lit = [(-1isize, -1isize), (1, -1), (1, 1), (-1, 1)].map(|(cu, cv)| {
                let (high, side_dir) = match slant_code {
                    1 => (cu > 0, cv),
                    2 => (cv > 0, cu),
                    3 => (cu < 0, cv),
                    _ => (cv < 0, cu),
                };
                let (base, other) = if high { (above, front) } else { (front, above) };
                let base_opaque = volume.opaque(base);
                let side_v = base.wrapping_add_signed(side_dir * STEP[side_axis]);
                let side_opaque = volume.opaque(side_v);
                let mut light = if !base_opaque {
                    volume.light(base)
                } else if !volume.opaque(other) {
                    volume.light(other)
                } else {
                    volume.light(diag)
                };
                if !side_opaque {
                    light = brighter(light, volume.light(side_v));
                }
                let ao = if base_opaque {
                    u8::from(!side_opaque)
                } else if side_opaque {
                    2
                } else {
                    3
                };
                Corner { light, ao }
            });
            out.push(Quad::new(Grid::FINE, [x, y, z], 3, (1, 1), block, lit).with_slant(slant_code));
        }
    }

    /// The centre chunk's ladders. Each draws a panel where the face of the wall it faces would be,
    /// seen from the ladder's own voxel, so that it is lit and shaded as that face is. A run's top,
    /// the voxel with no ladder of its facing above it, also draws its top face, which shows where it
    /// bears a walker.
    fn ladders(volume: &LightVolume, out: &mut Vec<Quad>) {
        for i in 0..VOLUME {
            let (x, y, z) = local_xyz(i);
            let voxel = volume_index(CENTRE + x, CENTRE + y, CENTRE + z);
            let Some(facing) = volume.ladder(voxel) else {
                continue;
            };
            let block = volume.id(voxel);
            let at = [x, y, z];
            let (axis, toward_wall) = facing.direction();
            let (_, ua, va) = AXES[axis];
            let origin = Grid::FINE.origin(axis, at[axis] + usize::from(toward_wall), (ua, at[ua]), (va, at[va]));
            let face = 2 * axis + usize::from(!toward_wall);
            let lit = corners(volume, voxel, (STEP[ua], STEP[va]));
            out.push(Quad::new(Grid::FINE, origin, face, (1, 1), block, lit).of_ladder(facing));
            let above = voxel.wrapping_add_signed(STEP[1]);
            if volume.ladder(above) != Some(facing) && !volume.opaque(above) {
                let (axis, ua, va) = AXES[1];
                let origin = Grid::FINE.origin(axis, y + 1, (ua, at[ua]), (va, at[va]));
                let lit = corners(volume, above, (STEP[ua], STEP[va]));
                out.push(Quad::new(Grid::FINE, origin, 2 * axis + 1, (1, 1), block, lit).of_ladder(facing));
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
                let Some(slant) = shows(volume, voxel, front, face) else {
                    continue;
                };
                let mut lit = corners(volume, front, (STEP[ua], STEP[va]));
                if slant == 6 {
                    lit[2] = lit[if axis == 0 { 3 } else { 1 }];
                }
                let origin = Grid::FINE.origin(axis, layer + usize::from(positive), (ua, u), (va, v));
                let quad = Quad::new(Grid::FINE, origin, face, (1, 1), volume.id(voxel), lit);
                out.push(if slant != 0 { quad.with_slant(slant) } else { quad });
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
            self.cells.push(Cell::of(volume, &[span(x), span(y), span(z)], level == 1));
        }
        for (axis, ua, va) in AXES {
            for positive in [false, true] {
                for layer in 0..grid.cells {
                    self.coarse_slice(volume, grid, (axis, ua, va), positive, layer, out);
                }
            }
        }
        if level == 1 {
            self.coarse_slants(grid, out);
        }
        if !self.plain {
            finish::tones(volume, out);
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
                if own.block == AIR {
                    continue;
                }
                let front_cover = coarse_cover(front, face ^ 1, front_is_outside, own.block);
                let slant = if let Some(facing) = own.slant {
                    match coarse_cover(own, face, false, own.block) {
                        Cover::Empty => continue,
                        Cover::Full => {
                            if front_cover == Cover::Full {
                                continue;
                            }
                            0
                        }
                        Cover::Half(f) => {
                            if front_cover == Cover::Full || front_cover == Cover::Half(f) {
                                continue;
                            }
                            if facing.direction().1 { 5 } else { 6 }
                        }
                    }
                } else {
                    if front_cover == Cover::Full {
                        continue;
                    }
                    0
                };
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
                let mut corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(corner);
                if slant == 6 {
                    corners[2] = corners[if axis == 0 { 3 } else { 1 }];
                }
                let origin = grid.origin(axis, layer + usize::from(positive), (ua, u), (va, v));
                let quad = Quad::new(grid, origin, face, (grid.edge, grid.edge), own.block, corners);
                out.push(if slant != 0 { quad.with_slant(slant) } else { quad });
            }
        }
    }

    /// Emits diagonal 1 m slope quads for every `level == 1` cell whose voxels lie on and
    /// under a 1 m slope (`Cell::slant`).
    fn coarse_slants(&self, grid: Grid, out: &mut Vec<Quad>) {
        let around = grid.cells + 2;
        let step = [1, around * around, around].map(usize::cast_signed);
        for cy in 0..grid.cells {
            for cz in 0..grid.cells {
                for cx in 0..grid.cells {
                    let own_at = (cx + 1) + around * ((cz + 1) + around * (cy + 1));
                    let own = self.cells[own_at];
                    let Some(facing) = own.slant else {
                        continue;
                    };
                    let (f_axis, f_pos) = facing.direction();
                    let front_step = if f_pos { -step[f_axis] } else { step[f_axis] };
                    let side_axis = if f_axis == 2 { 0 } else { 2 };
                    let above_at = own_at.wrapping_add_signed(step[1]);
                    let front_at = own_at.wrapping_add_signed(front_step);
                    let diag_at = above_at.wrapping_add_signed(front_step);
                    let slant_code = 1 + facing.index();
                    let corners = [(-1isize, -1isize), (1, -1), (1, 1), (-1, 1)].map(|(cu, cv)| {
                        let (high, side_dir) = match slant_code {
                            1 => (cu > 0, cv),
                            2 => (cv > 0, cu),
                            3 => (cu < 0, cv),
                            _ => (cv < 0, cu),
                        };
                        let (base_at, other_at) = if high { (above_at, front_at) } else { (front_at, above_at) };
                        let base = self.cells[base_at];
                        let other = self.cells[other_at];
                        let side = self.cells[base_at.wrapping_add_signed(side_dir * step[side_axis])];
                        let base_solid = base.block != AIR;
                        let side_solid = side.block != AIR;
                        let mut light = brighter(
                            own.light,
                            if !base_solid {
                                base.light
                            } else if other.block == AIR {
                                other.light
                            } else {
                                self.cells[diag_at].light
                            },
                        );
                        if !side_solid {
                            light = brighter(light, side.light);
                        }
                        let ao = if base_solid {
                            u8::from(!side_solid)
                        } else if side_solid {
                            2
                        } else {
                            3
                        };
                        Corner { light, ao }
                    });
                    let origin = [cx * grid.edge, cy * grid.edge, cz * grid.edge];
                    out.push(
                        Quad::new(grid, origin, 3, (grid.edge, grid.edge), own.block, corners).with_slant(slant_code),
                    );
                }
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

/// How much of its face `face` a coarse cell covers against the neighbour cell on that side.
fn coarse_cover(cell: Cell, face: usize, outside: bool, own_block: MorkBlockId) -> Cover {
    if cell.block == AIR {
        return Cover::Empty;
    }
    if let Some(facing) = cell.slant {
        let (f_axis, f_pos) = facing.direction();
        let back_face = 2 * f_axis + usize::from(f_pos);
        if face == 2 || face == back_face {
            Cover::Full
        } else if face / 2 != 1 && face / 2 != f_axis {
            Cover::Half(facing)
        } else {
            Cover::Empty
        }
    } else if !outside || cell.hides(own_block) {
        Cover::Full
    } else {
        Cover::Empty
    }
}

/// A cell of a coarse mesh: a cube of voxels drawn as one block, or at `level == 1` a 1 m slope.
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
    /// When `level == 1` and the cell's voxels lie on and under a 1 m slope, its facing.
    slant: Option<Facing>,
}

impl Cell {
    /// Checks whether a `level == 1` cell (2×2×2, or a 1×2×2 / 2×2×1 chunk-border slice along a
    /// slope's ridge axis) is drawn as a 1 m slope: all it holds lies on one 1 m slant or under it. In every
    /// ridge slice upper-front is air, lower-front and upper-back are slants of one facing and kind or air,
    /// lower-back is an opaque cube or air, and the cell has such a slant at all. So a roof one block thick stays a
    /// slope afar, and so do its eaves and gable ends where they fill half a cell; a cube there would stand out over
    /// the slope.
    fn detect_slope(volume: &LightVolume, [xs, ys, zs]: &[Range<usize>; 3]) -> Option<(Facing, MorkBlockId)> {
        if ys.len() != 2 {
            return None;
        }
        let y0 = ys.start;
        for shape in super::block::MORK_SHAPE_SLANT_FIRST..=super::block::MORK_SHAPE_SLANT_LAST {
            let facing = Facing::of_slant_shape(shape)?;
            let (f_axis, f_pos) = facing.direction();
            let (slope_span, side_span) = if f_axis == 2 { (zs, xs) } else { (xs, zs) };
            if slope_span.len() != 2 || side_span.is_empty() {
                continue;
            }
            let (back, front) =
                if f_pos { (slope_span.start + 1, slope_span.start) } else { (slope_span.start, slope_span.start + 1) };
            let mut slant_block = None;
            let mut ok = true;
            for s in side_span.clone() {
                let at = |y: usize, f: usize| {
                    let (x, z) = if f_axis == 2 { (s, f) } else { (f, s) };
                    volume_index(x, y, z)
                };
                let lb = at(y0, back);
                let lf = at(y0, front);
                let ub = at(y0 + 1, back);
                let uf = at(y0 + 1, front);
                let under = volume.id(lb) == AIR || volume.opaque(lb) && volume.slant(lb).is_none();
                if !under || volume.id(uf) != AIR {
                    ok = false;
                    break;
                }
                for on in [lf, ub].into_iter().filter(|&on| volume.id(on) != AIR) {
                    let id = volume.id(on);
                    ok &= volume.slant(on) == Some(facing) && *slant_block.get_or_insert(id) == id;
                }
                if !ok {
                    break;
                }
            }
            if ok && let Some(id) = slant_block {
                return Some((facing, id));
            }
        }
        None
    }

    /// The cell of the volume's voxels within `spans`, along x, y and z.
    fn of(volume: &LightVolume, spans: &[Range<usize>; 3], allow_slope: bool) -> Self {
        let [xs, ys, zs] = spans;
        let first = volume.id(volume_index(xs.start, ys.start, zs.start));
        let mut cell = Self { block: AIR, uniform: true, full: true, light: 0, slant: None };
        let mut topmost_opaque = None;
        let mut topmost = None;
        for (y, z, x) in ys.clone().rev().flat_map(|y| zs.clone().flat_map(move |z| xs.clone().map(move |x| (y, z, x))))
        {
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
        if allow_slope && let Some((facing, slant_block)) = Self::detect_slope(volume, spans) {
            cell.slant = Some(facing);
            cell.block = slant_block;
        }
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
    use crate::world::chunk::air;
    use crate::world::coords::VoxelPos;
    use crate::world::coords::{AREA, SHIFT, local_xyz};
    use crate::world::day::LEVEL_THOUSANDTHS;
    use crate::world::light::{
        CARRIED_GRID_SIDE, CARRIED_GRID_VOXELS, CARRIED_LIGHT_BYTES, MAX_LIGHT, NEIGHBOUR_COLUMNS, NEIGHBOURS, NO_TOP,
        POOLED_EDGES, POOLED_OFFSETS, SkyLevels, block, grid_index, neighbour, neighbour_offset, perceived, pool,
        pooled_side, sky,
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
            if passed_over(reach, corner, p, (3 << coarse) as f32 + 2.5) {
                return 0.0;
            }
            if coarse == 0 {
                let r: [f32; 3] = std::array::from_fn(|k| p[k] + out_of[k]);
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
                            pictured_carried(&rough, &reach, [0; 3], face, 0, before),
                            pictured_carried(&rough, &reach, [0; 3], face, 0, after),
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
            let at = |u: f32| pictured_carried(&one, &reach, [0; 3], 3, 0, [u, centre, centre + 0.5]);
            assert_eq!(at(centre + 0.5), 8.0, "the lit voxel's middle");
            assert!(at(centre - 0.5) > 0.0 && at(centre - 0.5) < 8.0, "fading over the voxel before it");
            assert_eq!(at(centre - 1.0), 0.0, "and nothing a voxel past it");
        }

        /// `terrain.c`'s ladder: its vertex stage's pull of a panel off its wall, and its fragment stage's
        /// cut of all of a ladder's face but its rails and rungs, at the point it lights.
        const LADDER_GLSL: [&str; 12] = [
            "const float PANEL_GAP = 1.0 / 16.0;",
            "uint axis = face >> 1;",
            "if (axis != 1u) {",
            "v_seen[axis] += ((face & 1u) == 1u ? PANEL_GAP : -PANEL_GAP) * VOXEL_METRES;",
            "uint across = (block & RUNGS_ALONG_Z) != 0u ? 2u : 0u;",
            "uint climb = 3u - (face >> 1) - across;",
            "float from_middle = abs(fract(p[across]) - 0.5);",
            "bool rail = from_middle > 0.32 && from_middle < 0.44;",
            "bool rung = from_middle < 0.44 && abs(fract(p[climb] * 2.0) - 0.5) < 0.1;",
            "return !rail && !rung;",
            "if (cut(v_seen / VOXEL_METRES + carried_eye.xyz, v_block, v_face)) {",
            "beam_light(v_seen / VOXEL_METRES + carried_eye.xyz, normal_of(v_face)",
        ];
        const PANEL_GAP: f32 = 1.0 / 16.0;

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
            let Some(across) = quad.rungs_along() else {
                return false;
            };
            let climb = 3 - quad.face() / 2 - across;
            let from_middle = (p[across].rem_euclid(1.0) - 0.5).abs();
            let rail = from_middle > 0.32 && from_middle < 0.44;
            let rung = from_middle < 0.44 && ((p[climb] * 2.0).rem_euclid(1.0) - 0.5).abs() < 0.1;
            !rail && !rung
        }

        /// The ladders' faces of `run_against_a_wall` for each facing, with the facing.
        fn ladder_faces() -> impl Iterator<Item = ((usize, usize, bool), Quad)> {
            FACINGS.into_iter().flat_map(|facing| {
                let quads = meshed(&run_against_a_wall(facing), 0);
                quads.into_iter().filter(|quad| quad.rungs_along().is_some()).map(move |quad| (facing, quad))
            })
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
                        pictured_carried(&words, &reach, at, quad.face(), 0, drawn),
                        pictured_carried(&words, &reach, at, quad.face(), 0, p),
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
                    "{seen}: a gap to the next ladder"
                );
                assert_eq!(bands(&|c| drawn(0.5, c)), 2, "{seen}: two rungs a voxel");
                assert_eq!(bands(&|a| drawn(a, 0.0)), 2, "{seen}: two rails between rungs");
            }
            assert_eq!(tops, FACINGS.len(), "each facing's run has its top");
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
            let sources: [(&str, &str, &[&str]); 12] = [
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
                ("terrain.c", TERRAIN_C, &LADDER_GLSL),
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
        // A round trip alone would let both Rust sides move while the shader still reads the
        // old layout. Pin its reads and the same three words with distinct corners and extents.
        let shader = include_str!("../../../client/src/terrain.c");
        for read in [
            "uint shape = quads[at];",
            "uint look = quads[at + 1u];",
            "uint light = quads[at + 2u];",
            "uint face = shape >> 15 & 7u;",
            "uvec3(shape & 31u, shape >> 5 & 31u, shape >> 10 & 31u)",
            "bool slid = (shape >> 31) != 0u;",
            "uint wide = slid ? 0u : shape >> 18 & 15u, high = slid ? 0u : shape >> 22 & 15u;",
            "uint level = slid ? 0u : look >> 24;",
            "uint pair = k < 2u ? (shape >> 18 & 255u) | (shape >> 27 & 15u) << 8 : (look >> 11 & 31u) | (look >> 24 & 127u) << 5;",
            "int code = int(pair >> (6u * (k & 1u)));",
            "uint lit = light >> (8u * k);",
            "float(lit >> 4 & 15u), float(lit & 15u), float(look >> (16u + 2u * k) & 3u)",
            "v_block = look & 0x7ffu | level << 16;",
            "uint tone = block >> 6 & 7u, dirt = block >> 9 & 3u;",
            "vec3 albedo = finished(colours[v_block & 63u].rgb, v_block);",
            "v_block |= (shape & RUNGS_ALONG_Z_BIT) >> 3;",
            "return int(block >> 16 & 255u);",
            "const uint RUNGS_ALONG_Z = 1u << 24u;",
            &format!("const uint RUNGS_ALONG_Z_BIT = 1u << {}u;", RUNGS_ALONG_Z_BIT.trailing_zeros()),
        ] {
            assert!(shader.contains(read), "terrain.c no longer reads `{read}`");
        }
        for level in 0..=COARSE_LEVELS {
            let quad = Quad::new(Grid::coarse(level), [16, 0, 7], 5, (16, 3), 44, corners);
            assert_eq!(quad.0, [0x00be_9c10, 0x0063_002c | (level as u32) << 24, 0x007a_01f3]);
            let made = (quad.origin(), quad.face(), quad.size(), quad.block(), quad.level());
            assert_eq!(made, ([16, 0, 7], 5, (16, 3), 44, level));
            assert_eq!((0..4).map(|k| quad.corner(k)).collect::<Vec<_>>(), corners);
        }
        // A ladder's face keeps the rest as it was, and says the axis its rungs lie along.
        let plain = Quad::new(Grid::FINE, [16, 0, 7], 5, (1, 1), 44, corners);
        assert_eq!(plain.rungs_along(), None);
        for (shape, along, bits) in [(MORK_SHAPE_LADDER_FIRST, 0, 1 << 26), (MORK_SHAPE_LADDER_FIRST + 1, 2, 3 << 26)] {
            let ladder = plain.of_ladder(Facing::of_shape(shape).expect("a ladder's shape"));
            assert_eq!(ladder.0, [plain.0[0] | bits, plain.0[1], plain.0[2]]);
            assert_eq!(ladder.rungs_along(), Some(along));
            assert_eq!((ladder.origin(), ladder.face(), ladder.size()), ([16, 0, 7], 5, (1, 1)));
        }
    }

    /// A block table like `test_shared().table()` with four opaque slanted blocks appended (facings 0..4).
    fn slant_table() -> (crate::world::block::MorkBlockTable, [MorkBlockId; 4]) {
        let mut table = test_shared().table();
        let first = table.kinds as MorkBlockId;
        for f in 0..4u8 {
            table.blocks[usize::from(first) + usize::from(f)] = crate::world::block::MorkBlock {
                opaque: 1,
                emission: 0,
                solid: 1,
                shape: super::super::block::MORK_SHAPE_SLANT_FIRST + f,
            };
        }
        table.kinds += 4;
        (table, std::array::from_fn(|f| first + f as MorkBlockId))
    }

    fn laid_with(table: &crate::world::block::MorkBlockTable, fill: impl Fn([usize; 3]) -> MorkBlockId) -> LightVolume {
        let mut volume = LightVolume::new();
        volume.begin(ChunkPos::new(0, 0, 0), [&[NO_TOP; AREA]; NEIGHBOUR_COLUMNS]);
        for n in 0..NEIGHBOURS {
            let corner = neighbour_offset(n).map(|d| (d + 1) as usize * EDGE);
            let blocks = (0..VOLUME).map(|i| {
                let (x, y, z) = local_xyz(i);
                fill([corner[0] + x, corner[1] + y, corner[2] + z])
            });
            volume.lay(n, blocks, table);
        }
        volume.flood(table);
        volume
    }

    #[test]
    fn a_face_against_a_slanted_block_s_open_half_is_drawn_and_one_against_its_full_side_is_not() {
        let (table, slants) = slant_table();
        let stone = test_block("stone");
        let c = [CENTRE + 8; 3];
        for (f, &slant_id) in slants.iter().enumerate() {
            let facing = Facing::of_slant_shape(super::super::block::MORK_SHAPE_SLANT_FIRST + f as u8).unwrap();
            let (f_axis, f_pos) = facing.direction();
            let volume = laid_with(&table, |at| {
                if at == c {
                    slant_id
                } else if (0..3).map(|k| at[k].abs_diff(c[k])).sum::<usize>() == 1 {
                    stone
                } else {
                    AIR
                }
            });
            let quads = meshed(&volume, 0);
            let mut inward = [false; 6];
            for quad in &quads {
                if quad.block() != stone || quad.slant() != 0 {
                    continue;
                }
                for (_, front) in faces(*quad) {
                    if front == volume_index(c[0], c[1], c[2]) {
                        inward[quad.face()] = true;
                    }
                }
            }
            // The cube below faces +y (3) into the slant's full bottom; the cube behind faces
            // `(f_axis, !f_pos)` into the slant's full vertical back. Neither is drawn. The four
            // other cubes (above, open front, and both cut sides) face the slant's open half and
            // must all be drawn.
            let back_inward = 2 * f_axis + usize::from(!f_pos);
            let mut expected = [true; 6];
            expected[3] = false;
            expected[back_inward] = false;
            assert_eq!(inward, expected, "facing {f}: inward cube faces drawn into slant");
        }
    }

    #[test]
    fn two_slanted_blocks_side_by_side_draw_nothing_between_them() {
        let (table, slants) = slant_table();
        for (f, &slant_id) in slants.iter().enumerate() {
            let facing = Facing::of_slant_shape(super::super::block::MORK_SHAPE_SLANT_FIRST + f as u8).unwrap();
            let (f_axis, _) = facing.direction();
            let side_axis = 2 - f_axis;
            let a = [CENTRE + 8; 3];
            let mut b = a;
            b[side_axis] += 1;
            let volume = laid_with(&table, |at| if at == a || at == b { slant_id } else { AIR });
            let quads = meshed(&volume, 0);
            let shared_plane = 9;
            let between: Vec<_> = quads
                .iter()
                .filter(|q| q.face() / 2 == side_axis && q.origin()[side_axis] == shared_plane)
                .copied()
                .collect();
            assert!(between.is_empty(), "facing {f}: drew faces between side-by-side slants: {between:?}");
            let outer_cuts = quads
                .iter()
                .filter(|q| {
                    q.face() / 2 == side_axis
                        && (5..=6).contains(&q.slant())
                        && (q.origin()[side_axis] == 8 || q.origin()[side_axis] == 10)
                })
                .count();
            assert_eq!(outer_cuts, 2, "facing {f}: both outer cut sides are still drawn");
        }
    }

    #[test]
    fn a_roof_of_slants_over_steps_is_closed_from_every_side() {
        let (table, slants) = slant_table();
        let stone = test_block("stone");
        // A complete hollow gable-roofed house inside the chunk (x in 4..12, z in 4..12, y in 4..12):
        // floor y = 4, hollow room & loft inside, walls + gables up to the roof, two courses of
        // 45-degree steps and matching slants meeting at ridge z = 8 (facing 0 for z < 8, facing 2 for z >= 8).
        let volume = laid_with(&table, |at| {
            let [x, y, z] = at.map(|c| c as i32 - CENTRE as i32);
            if !(4..12).contains(&x) || !(4..12).contains(&z) || !(4..13).contains(&y) {
                return AIR;
            }
            let d = if z >= 8 { z - 8 } else { 7 - z }; // 0 at ridge .. 3 at eave
            let step_top = 10 - d; // outer step y: 10, 9, 8, 7
            let slant_y = step_top + 1; // slant y: 11, 10, 9, 8
            if y == slant_y {
                return if z >= 8 { slants[2] } else { slants[0] };
            }
            if y == step_top || (d < 3 && y == step_top - 1 && (5..11).contains(&x)) {
                return stone;
            }
            if y == 4 || (y < step_top && (x == 4 || x == 11 || (y < 7 && (z == 4 || z == 11)))) {
                return stone;
            }
            AIR
        });
        let quads = meshed(&volume, 0);
        assert!(quads.iter().any(|q| q.is_slope()), "roof drew slope quads");
        assert!(quads.iter().any(|q| (5..=6).contains(&q.slant())), "roof drew gable cut sides");
        // Reconstruct every emitted triangle in integer voxel coords (subdividing merged cube quads
        // into unit squares) using terrain.c's exact vertex decode and verify every directed edge
        // cancels with its opposite: a closed watertight 2-manifold has zero unmatched edges.
        let mut edges = std::collections::BTreeMap::<([usize; 3], [usize; 3]), i32>::new();
        let mut add_tri = |a: [usize; 3], b: [usize; 3], c: [usize; 3]| {
            if a == b || b == c || c == a {
                return;
            }
            for (u, v) in [(a, b), (b, c), (c, a)] {
                if let Some(count) = edges.get_mut(&(v, u)) {
                    *count -= 1;
                    if *count == 0 {
                        edges.remove(&(v, u));
                    }
                } else {
                    *edges.entry((u, v)).or_insert(0) += 1;
                }
            }
        };
        let corner_of = |origin: [usize; 3], face: usize, (w, h): (usize, usize), slant: u8, k: usize| {
            let axis = face / 2;
            let mut p = origin;
            if k == 1 || k == 2 {
                p[(axis + 1) % 3] += w;
            }
            if k >= 2 {
                p[(axis + 2) % 3] += h;
            }
            if (1..=4).contains(&slant) {
                let raise = (slant == 1 && (k == 1 || k == 2))
                    || (slant == 2 && (k == 2 || k == 3))
                    || (slant == 3 && (k == 0 || k == 3))
                    || (slant == 4 && (k == 0 || k == 1));
                if raise {
                    p[1] += w;
                }
            } else if slant == 5 {
                if (axis == 0 && k == 1) || (axis == 2 && k == 3) {
                    p[1] -= if axis == 0 { w } else { h };
                }
            } else if slant == 6 && k == 2 {
                p[1] -= if axis == 0 { w } else { h };
            }
            p
        };
        for quad in &quads {
            let face = quad.face();
            let slant = quad.slant();
            let (w, h) = quad.size();
            let (_, ua, va) = AXES[face / 2];
            let ks = if face % 2 == 1 { [0, 1, 3, 2] } else { [0, 3, 1, 2] };
            if slant == 0 {
                for du in 0..w {
                    for dv in 0..h {
                        let mut o = quad.origin();
                        o[ua] += du;
                        o[va] += dv;
                        let p = ks.map(|k| corner_of(o, face, (1, 1), 0, k));
                        add_tri(p[0], p[1], p[2]);
                        add_tri(p[2], p[1], p[3]);
                    }
                }
            } else {
                let p = ks.map(|k| corner_of(quad.origin(), face, (w, h), slant, k));
                add_tri(p[0], p[1], p[2]);
                add_tri(p[2], p[1], p[3]);
            }
        }
        assert!(edges.is_empty(), "slanted roof over steps is not watertight; unmatched edges: {edges:?}");
    }

    #[test]
    fn a_1m_cell_draws_a_slope_when_all_it_holds_lies_on_or_under_one() {
        let (table, slants) = slant_table();
        let stone = test_block("stone");
        for (f, &slant_id) in slants.iter().enumerate() {
            let facing = Facing::of_slant_shape(super::super::block::MORK_SHAPE_SLANT_FIRST + f as u8).unwrap();
            let (f_axis, f_pos) = facing.direction();
            let (back, front) = if f_pos { (CENTRE + 9, CENTRE + 8) } else { (CENTRE + 8, CENTRE + 9) };
            let cell_block = |at: [usize; 3]| -> MorkBlockId {
                let [x, y, z] = at;
                if !(CENTRE + 8..CENTRE + 10).contains(&x)
                    || !(CENTRE + 8..CENTRE + 10).contains(&y)
                    || !(CENTRE + 8..CENTRE + 10).contains(&z)
                {
                    return AIR;
                }
                let f_coord = if f_axis == 2 { z } else { x };
                match (y - (CENTRE + 8), f_coord == back) {
                    (0, true) => stone,
                    (0, false) | (1, true) => slant_id,
                    _ => AIR,
                }
            };
            let full = laid_with(&table, cell_block);
            let quads = meshed(&full, 1);
            let slopes: Vec<_> = quads.iter().filter(|q| q.is_slope()).copied().collect();
            assert_eq!(slopes.len(), 1, "facing {f}: exact 1 m cell draws one slope quad: {quads:?}");
            assert_eq!(slopes[0].slant(), 1 + f as u8, "facing {f}: slope matches facing");
            assert_eq!(slopes[0].size(), (2, 2), "facing {f}: 1 m slope is 2x2 voxels");
            assert_eq!(
                quads.iter().filter(|q| (5..=6).contains(&q.slant())).count(),
                2,
                "facing {f}: both 1 m cut sides are drawn"
            );
            // Any one of the six blocks may be gone, and all but one slant; a block in the open half, or no slant,
            // makes a cube of it.
            for dy in 0..2 {
                for dz in 0..2 {
                    for dx in 0..2 {
                        let drop = [CENTRE + 8 + dx, CENTRE + 8 + dy, CENTRE + 8 + dz];
                        let altered = laid_with(&table, |at| {
                            if at == drop { if cell_block(at) == AIR { stone } else { AIR } } else { cell_block(at) }
                        });
                        let slopes = meshed(&altered, 1).iter().filter(|q| q.is_slope()).count();
                        assert_eq!(
                            slopes,
                            usize::from(cell_block(drop) != AIR),
                            "facing {f}: changing {drop:?} (front {front})"
                        );
                        let only = laid_with(&table, |at| if at == drop { cell_block(at) } else { AIR });
                        let slopes = meshed(&only, 1).iter().filter(|q| q.is_slope()).count();
                        assert_eq!(slopes, usize::from(cell_block(drop) == slant_id), "facing {f}: {drop:?} alone");
                    }
                }
            }
        }
    }
}
