//! The cone light (D-ZS43UVPNS5JBWJAV): light from a carrier's eye along its look, which
//! reaches a point within the cone's half angle and range at a level falling linearly from the
//! item's to 0 at the range, when the straight line from the eye to the point crosses no opaque
//! voxel. It is the sim's model of a beam, so that the picture's walk and, once it reads light, the
//! server's perception answer alike; it answers for a point, as perception asks, in the frame of
//! the eye's chunk (D-NSOU4ADVCOQXUYOB), in voxels.
//!
//! A beam is drawn from an `OpacityBox`, a bit a voxel around the eye's voxel with a coarse level a
//! bit a block and a table of how far it is open by direction, which a cone job builds; walking the box gives what walking the world does. Only a slant
//! differs: the sim takes the whole of its voxel as shut, and the picture's walk meets its solid (`Walk::passes`), so
//! that a roof is lit where it is seen lit. What the picture shuts the sim shuts too, so it is never darker.

// The cone is light, not worldgen: it is the same on every machine of one build (D-276Z5EFVMZJ73CIW).
#![allow(clippy::float_arithmetic, clippy::cast_precision_loss)]

use super::block::{Facing, MorkBlockTable};
use super::chunk;
use super::coords::{ChunkPos, EDGE, SHIFT, VOXELS_PER_METRE, VoxelPos, local_index};
use super::light::ColumnTops;
use super::shape::{Cover, SolidShape};
use super::voxel::Voxel;
use crate::actors::position::MorkPosition;
use crate::content::ConeContent;
use crate::movement::facets::{BURIED_NEIGHBOURS, CELL_VOXELS, CHUNK_CELLS, CellCorners, ChunkGround, Mark};
use crate::movement::{heading_radians, pitch_radians};

mod ahead;
mod shade;
pub use shade::{
    ShadeActorPose, ShadeSnapshot, middle_same, shade_beam_snapshot, shade_snapshots_match, shade_words_for,
};

/// How far outside the cone's angle a beam's light fades out, in thousandths of a cosine: the
/// picture's soft edge, shared with the shader (`MORK_BEAM_EDGE_PER_MILLE` -> `BEAM_EDGE_COSINE`).
pub const BEAM_EDGE_PER_MILLE: u32 = 60;
/// `BEAM_EDGE_PER_MILLE` as a cosine.
pub const BEAM_EDGE_COSINE: f32 = BEAM_EDGE_PER_MILLE as f32 / 1000.0;
const _: () = assert!(BEAM_EDGE_COSINE.to_bits() == 0.06_f32.to_bits());

/// The furthest a cone light reaches: a bound of the mechanism, which sizes a beam's box.
pub const MAX_CONE_RANGE_M: u8 = 20;
/// The widest a cone's half angle is: short of a half space, so a cone has a look.
pub const MAX_CONE_HALF_ANGLE_DEGREES: u8 = 89;
/// `MAX_CONE_RANGE_M` in voxels.
pub const MAX_CONE_RANGE_VOXELS: usize = MAX_CONE_RANGE_M as usize * VOXELS_PER_METRE as usize;

/// The least a beam's eye is from its frame's lowest planes, in voxels. Around 0 an `f32` tells apart numbers so close
/// that 1 over the way between them is past every number, and the walk's crossing times mean nothing; from here on, 1
/// over the way to any other number is one. An eye elsewhere is as far from every plane by its own spacing.
pub const EYE_OFF_CORNER: f32 = 1.0 / (1 << 20) as f32;

/// A cone light posed: its eye and look, in the frame of the eye's chunk, in voxels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    /// The chunk whose lowest corner the frame starts at.
    pub frame: ChunkPos,
    /// The eye's point, in voxels from the frame's corner, `EYE_OFF_CORNER` or more on each axis.
    pub eye: [f32; 3],
    /// The look, of unit length.
    pub look: [f32; 3],
    /// The cosine of the cone's half angle.
    pub cos_half_angle: f32,
    /// How far it reaches, in voxels: the level is 0 there.
    pub range: f32,
    /// Its level at the eye.
    pub level: u8,
}

impl Beam {
    /// A cone of `cone` and `level` from the eye at `eye`, looking at `yaw` and `pitch` as an actor
    /// does (`movement::ActorState`).
    pub fn new(cone: ConeContent, level: u8, eye: &MorkPosition, yaw: u16, pitch: i16) -> Self {
        let (heading, pitch) = (heading_radians(yaw), pitch_radians(pitch));
        let along = pitch.cos();
        Self {
            frame: ChunkPos::new(eye.chunk[0], eye.chunk[1], eye.chunk[2]),
            eye: eye.offset.map(|metres| (metres * VOXELS_PER_METRE as f32).max(EYE_OFF_CORNER)),
            look: [heading.sin() * along, pitch.sin(), heading.cos() * along],
            cos_half_angle: f32::from(cone.half_angle_degrees).to_radians().cos(),
            range: f32::from(cone.range_m) * VOXELS_PER_METRE as f32,
            level,
        }
    }

    /// The world voxel the eye is in.
    #[allow(clippy::cast_possible_truncation)] // inside the frame's chunk
    pub fn eye_voxel(&self) -> VoxelPos {
        let [x, y, z] = self.eye.map(|at| at.floor() as i32);
        VoxelPos::new((self.frame.x << SHIFT) + x, (self.frame.y << SHIFT) + y, (self.frame.z << SHIFT) + z)
    }

    /// `at` in the beam's frame, in voxels.
    pub fn point(&self, at: &MorkPosition) -> [f32; 3] {
        let frame = [self.frame.x, self.frame.y, self.frame.z];
        std::array::from_fn(|axis| {
            ((at.chunk[axis] - frame[axis]) << SHIFT) as f32 + at.offset[axis] * VOXELS_PER_METRE as f32
        })
    }

    /// The level the cone gives `point`, unrounded, were nothing in the way; `None` outside it.
    pub fn reach(&self, point: [f32; 3]) -> Option<f32> {
        let to: [f32; 3] = std::array::from_fn(|axis| point[axis] - self.eye[axis]);
        let distance = to.iter().map(|d| d * d).sum::<f32>().sqrt();
        let along: f32 = to.iter().zip(&self.look).map(|(d, look)| d * look).sum();
        let inside = distance < self.range && (distance == 0.0 || along >= distance * self.cos_half_angle);
        inside.then(|| f32::from(self.level) * (1.0 - distance / self.range))
    }

    /// Whether the box from `low` to `high` may hold a point inside the cone's angle: false only when the
    /// sphere around it lies wholly outside.
    fn meets(&self, low: [f32; 3], high: [f32; 3]) -> bool {
        let to: [f32; 3] = std::array::from_fn(|axis| f32::midpoint(low[axis], high[axis]) - self.eye[axis]);
        let radius = (0..3).map(|axis| (high[axis] - low[axis]).powi(2)).sum::<f32>().sqrt() / 2.0;
        let along: f32 = to.iter().zip(&self.look).map(|(d, look)| d * look).sum();
        let across = (to.iter().map(|d| d * d).sum::<f32>() - along * along).max(0.0).sqrt();
        // How far the centre is outside the cone's surface; past its apex's reach this is no more than the
        // distance to the cone, so it never says outside of a sphere that meets it.
        let sine = (1.0 - self.cos_half_angle * self.cos_half_angle).max(0.0).sqrt();
        across * self.cos_half_angle - along * sine <= radius
    }

    /// Whether the box from `low` to `high` comes within the range and may hold a point inside the angle.
    pub fn looks_into(&self, low: [f32; 3], high: [f32; 3]) -> bool {
        let apart: [f32; 3] =
            std::array::from_fn(|axis| self.eye[axis].clamp(low[axis], high[axis].max(low[axis])) - self.eye[axis]);
        apart.iter().map(|d| d * d).sum::<f32>() < self.range * self.range && self.meets(low, high)
    }

    /// Whether the box from `low` to `high` comes within the range and may hold a point inside the
    /// cone widened by `BEAM_EDGE_COSINE` (the shader's soft edge).
    pub fn looks_into_widened(&self, low: [f32; 3], high: [f32; 3]) -> bool {
        self.widened().looks_into(low, high)
    }

    /// The beam with its cone as wide as the shader's soft edge reaches, by `BEAM_EDGE_COSINE`.
    #[must_use]
    pub fn widened(&self) -> Self {
        Self { cos_half_angle: (self.cos_half_angle - BEAM_EDGE_COSINE).max(-1.0), ..*self }
    }

    /// The light the beam gives `point`: its reach rounded down, so that a picture drawing it
    /// unrounded is never darker (D-DN5S2O3ILYK6OQWP), where the walk to it finds no voxel for
    /// which `opaque`, given world voxels, holds. An eye in an opaque voxel lights nothing.
    pub fn light_at(&self, point: [f32; 3], opaque: impl FnMut(VoxelPos) -> bool) -> u8 {
        self.lit(point, |walk| walk.clear(self.frame, opaque))
    }

    fn lit(&self, point: [f32; 3], clear: impl FnOnce(Walk) -> bool) -> u8 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 0..=MAX_LIGHT
        let level = self.reach(point).map_or(0, |level| level.floor() as u8);
        if level > 0 && clear(Walk::new(self.eye, point)) { level } else { 0 }
    }
}

/// The walk from an eye to a point through the voxels the segment between them passes, in the
/// frame's voxels: from the eye's voxel, one step a face the segment crosses before it ends, the
/// faces in the order it crosses them, as their crossing times are computed afresh from the voxel
/// (so the walk is a function of where it is, which `OpacityBox::walk` relies on), a tie stepping
/// the highest axis first. Each axis takes as many steps as faces lie strictly between the ends,
/// so the walk stays in the box the two ends span, and ends in the voxel the segment ends in from
/// the eye's side: on a face, the open voxel in front of it.
#[derive(Clone, Copy, Debug)]
struct Walk {
    eye: [f32; 3],
    point: [f32; 3],
    inverse: [f32; 3],
    sign: [i32; 3],
    voxel: [i32; 3],
    /// The steps left on each axis.
    left: [i32; 3],
}

impl Walk {
    #[allow(clippy::cast_possible_truncation)] // a beam's ends are a few dozen voxels from its frame
    fn new(eye: [f32; 3], point: [f32; 3]) -> Self {
        let voxel = eye.map(|at| at.floor() as i32);
        let mut walk = Self { eye, point, inverse: [0.0; 3], sign: [0; 3], voxel, left: [0; 3] };
        for axis in 0..3 {
            let delta = point[axis] - eye[axis];
            walk.inverse[axis] = 1.0 / delta;
            (walk.sign[axis], walk.left[axis]) = if delta > 0.0 {
                (1, (point[axis].ceil() as i32 - 1 - voxel[axis]).max(0))
            } else if delta < 0.0 {
                (-1, (voxel[axis] - point[axis].floor() as i32).max(0))
            } else {
                (0, 0)
            };
        }
        walk
    }

    /// When, along the segment, a step on `axis` from the walk's voxel `at` on it is taken.
    fn time(&self, axis: usize, at: i32) -> f32 {
        let face = at + i32::from(self.sign[axis] > 0);
        (face as f32 - self.eye[axis]) * self.inverse[axis]
    }

    /// Orders steps by when they are taken, a tie taking the highest axis first.
    fn earlier(a: (f32, usize), b: (f32, usize)) -> std::cmp::Ordering {
        a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))
    }

    /// The axis of the next step; `None` at the walk's last voxel.
    fn next(&self) -> Option<usize> {
        (0..3)
            .filter(|&axis| self.left[axis] > 0)
            .map(|axis| (self.time(axis, self.voxel[axis]), axis))
            .min_by(|&a, &b| Self::earlier(a, b))
            .map(|(_, axis)| axis)
    }

    fn step(&mut self, axis: usize) {
        self.voxel[axis] += self.sign[axis];
        self.left[axis] -= 1;
    }

    /// Whether the walk crosses the voxel it is in without meeting the slant there, which rises toward `uphill`.
    ///
    /// It meets it where it comes in or goes out by the slant's whole faces, its bottom and its back, and where it is
    /// under the slope as it comes in, goes out or ends: between those it runs straight, and the slant has no hollow.
    /// By the open front and top it is over the slope whatever the rounding.
    #[allow(clippy::cast_possible_truncation)] // a few dozen voxels from the frame
    fn passes(&self, uphill: Facing) -> bool {
        let (along, positive) = uphill.direction();
        let across = 2 - along;
        let up = if positive { 1 } else { -1 };
        let over = |at: [f32; 3]| {
            let far = at[along] - self.voxel[along] as f32;
            let far = if positive { far } else { 1.0 - far };
            far <= at[1] - self.voxel[1] as f32
        };
        let crossing = |time: f32| over(std::array::from_fn(|k| self.eye[k] + (self.point[k] - self.eye[k]) * time));
        // The step that came in is the last one taken: the latest, and of a tie the lowest axis.
        let came = (0..3)
            .filter(|&axis| self.voxel[axis] != self.eye[axis].floor() as i32)
            .map(|axis| (self.time(axis, self.voxel[axis] - self.sign[axis]), axis))
            .max_by(|&a, &b| Self::earlier(a, b));
        let comes_in = match came {
            None => over(self.eye),
            Some((time, axis)) if axis == across => crossing(time),
            Some((_, 1)) => self.sign[1] < 0,
            Some(_) => self.sign[along] == up,
        };
        comes_in
            && match self.next() {
                None => over(self.point),
                Some(axis) if axis == across => crossing(self.time(axis, self.voxel[axis])),
                Some(1) => self.sign[1] > 0,
                Some(_) => self.sign[along] != up,
            }
    }

    /// Whether no voxel of the walk is opaque, `opaque` given world voxels of the frame `frame`.
    fn clear(mut self, frame: ChunkPos, mut opaque: impl FnMut(VoxelPos) -> bool) -> bool {
        let corner = [frame.x << SHIFT, frame.y << SHIFT, frame.z << SHIFT];
        loop {
            let [x, y, z] = std::array::from_fn(|axis| corner[axis] + self.voxel[axis]);
            if opaque(VoxelPos::new(x, y, z)) {
                return false;
            }
            let Some(axis) = self.next() else { return true };
            self.step(axis);
        }
    }
}

/// Whether the straight segment from `from` to `to`, in voxels of the chunk `frame`, crosses no
/// voxel for which `opaque` (given world voxels) holds: the walk `Beam::light_at` uses.
pub fn line_of_sight_clear(
    frame: ChunkPos,
    from: [f32; 3],
    to: [f32; 3],
    opaque: impl FnMut(VoxelPos) -> bool,
) -> bool {
    Walk::new(from, to).clear(frame, opaque)
}

/// How far a beam's box reaches from its centre voxel on each axis: every walk from an eye in the
/// centre voxel to a point the longest cone reaches, with a voxel to spare.
pub const BEAM_REACH: usize = MAX_CONE_RANGE_VOXELS + 1;
/// The edge of a block of the box's coarse level, in voxels: a walk crosses a block with no opaque
/// voxel in one step. A choice of the walk's cost, measured (task/beam).
pub const BEAM_BLOCK: usize = 4;
/// The box's side in voxels: its centre and `BEAM_REACH` each way, whole blocks.
pub const BEAM_BOX_SIDE: usize = (2 * BEAM_REACH + 1).next_multiple_of(BEAM_BLOCK);
/// The box's side in blocks.
pub const BEAM_BLOCKS_A_SIDE: usize = BEAM_BOX_SIDE / BEAM_BLOCK;
const BLOCK_VOXELS: usize = BEAM_BLOCK.pow(3);
/// The words of the box's voxel bits: a 4-voxel block's 64 bits together as eight 2-voxel
/// sub-blocks of one byte each (blocks x fastest, then z, then y; sub-blocks and voxels within
/// them likewise), so a single word read gives both a 2-voxel sub-block's occupancy and the
/// voxel's bit.
pub const BEAM_VOXEL_WORDS: usize = BEAM_BLOCKS_A_SIDE.pow(3) * BLOCK_VOXELS / 32;
/// The words of the coarse level, after the voxel bits: a bit a block, set where any of its voxels
/// is opaque.
pub const BEAM_COARSE_WORDS: usize = BEAM_BLOCKS_A_SIDE.pow(3).div_ceil(32);
/// Where the slants' shapes start among a box's words, after the coarse level: two numbers a word, a block's own in
/// block order, 0 for a block that keeps none and else the number, from 1, of its shapes among those after the
/// numbers.
pub const BEAM_SHAPES_AT: usize = BEAM_VOXEL_WORDS + BEAM_COARSE_WORDS;
/// Where the blocks' shapes start: `BLOCK_SHAPE_WORDS` each.
pub const BEAM_SLANTS_AT: usize = BEAM_SHAPES_AT + BEAM_BLOCKS_A_SIDE.pow(3).div_ceil(2);
/// The words of one block's shapes: three times its 64 bits as the voxel bits have them, first whether a voxel is a
/// slant, then the low and the high bit of the quarter turns it faces.
pub const BLOCK_SHAPE_WORDS: usize = 3 * BLOCK_VOXELS / 32;
/// How many of a box's blocks can keep their slants' shapes. A slant past them stays wholly shut, as the sim has it.
/// A house's roof has 20 to 48 such blocks.
pub const BEAM_SLANT_BLOCKS: usize = 1024;
/// Where the table of how far the box is open by direction starts, its last part (`ahead`): a byte a tile, low byte
/// first, tiles by face, then row, then place in it. The faces are +x, -x, +y, -y, +z, -z, and a tile's place and row
/// count along the two axes that follow the face's, x after z.
pub const BEAM_AHEAD_AT: usize = BEAM_SLANTS_AT + BEAM_SLANT_BLOCKS * BLOCK_SHAPE_WORDS;
/// The tiles along an edge of each face.
pub const BEAM_AHEAD_TILES: usize = 16;
/// What a tile counts a voxel's length as.
pub const BEAM_AHEAD_A_VOXEL: usize = 4;
/// The words of a beam's box.
pub const BEAM_BOX_WORDS: usize = BEAM_AHEAD_AT + 6 * BEAM_AHEAD_TILES.pow(2) / 4;
/// The chunks a box meets on each axis, wherever it starts. Its chunks and columns are numbered
/// from the chunk of its lowest corner, x fastest, then z, then y, as an actor box's are.
pub const BEAM_BOX_CHUNKS_A_SIDE: usize = (BEAM_BOX_SIDE - 1).div_ceil(EDGE) + 1;
pub const BEAM_BOX_CHUNKS: usize = BEAM_BOX_CHUNKS_A_SIDE.pow(3);
pub const BEAM_BOX_COLUMNS: usize = BEAM_BOX_CHUNKS_A_SIDE.pow(2);
const _: () = assert!(BLOCK_VOXELS.is_multiple_of(32), "a block's bits are whole words");

/// How far the volume `OpacityBox::clear_to` tests is widened, in voxels: more than a picture's point and
/// walk, in `f32`, stray from the segments it stands for, or a tie steps past them.
const CLEAR_MARGIN: f32 = 1.0 / 16.0;

/// The heights over a figure's feet, in voxels, from which `OpacityBox::shade_actor` tries to prove it, lowest first,
/// as the lower it holds the fewer bones need walking: just over the margin, so that the ground stood on stays out;
/// one voxel; and two, over ground a voxel higher beside the figure.
const PROOF_FLOORS: [f32; 3] = [1.5 * CLEAR_MARGIN, 1.0, 2.0];

/// The furthest from a beam's frame, in voxels on each axis, that a picture's place may lie for anything to be
/// proved of it: an `f32` there is spaced 2⁻¹¹ voxels, so the sums with it stray far less than `CLEAR_MARGIN`.
const PROOF_REACH: f32 = 4096.0;

/// `at` in the frame `frame`, in voxels, as `Beam::point` gives it, for a place within `PROOF_REACH`; `None` past
/// it, whatever the chunks.
#[allow(clippy::cast_precision_loss)] // one past the reach is refused however it rounds
pub(crate) fn proof_from(frame: ChunkPos, at: &MorkPosition) -> Option<[f32; 3]> {
    let frame = [frame.x, frame.y, frame.z];
    let from: [f32; 3] = std::array::from_fn(|axis| {
        let chunks = i64::from(at.chunk[axis]) - i64::from(frame[axis]);
        (chunks << SHIFT) as f32 + at.offset[axis] * VOXELS_PER_METRE as f32
    });
    from.iter().all(|from| from.abs() <= PROOF_REACH).then_some(from)
}

/// A box by its lowest and highest corners, in metres from a position: what a drawn figure lies within.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorkBounds {
    pub low: [f32; 3],
    pub high: [f32; 3],
}

/// The lowest voxel of the box centred on `centre`.
#[allow(clippy::cast_possible_wrap)] // a few dozen
pub const fn beam_box_origin(centre: VoxelPos) -> VoxelPos {
    let reach = BEAM_REACH as i32;
    VoxelPos::new(centre.x - reach, centre.y - reach, centre.z - reach)
}

/// The number among a box's chunks of the one `dx`, `dy`, `dz` chunks from its first.
pub const fn beam_box_chunk(dx: usize, dy: usize, dz: usize) -> usize {
    dx + BEAM_BOX_CHUNKS_A_SIDE * (dz + BEAM_BOX_CHUNKS_A_SIDE * dy)
}

/// How many chunks from the box's first its chunk `n` is on each axis.
pub const fn beam_box_chunk_offset(n: usize) -> [usize; 3] {
    let side = BEAM_BOX_CHUNKS_A_SIDE;
    [n % side, n / (side * side), n / side % side]
}

/// The bit of the box's voxel `x`, `y`, `z`: eight 2-voxel sub-blocks of one byte each inside
/// each 4-voxel block.
const fn voxel_bit(x: usize, y: usize, z: usize) -> usize {
    let block = block_index(x / BEAM_BLOCK, y / BEAM_BLOCK, z / BEAM_BLOCK);
    let (bx, by, bz) = (x % BEAM_BLOCK, y % BEAM_BLOCK, z % BEAM_BLOCK);
    let sub = (bx >> 1) + 2 * ((bz >> 1) + 2 * (by >> 1));
    let vox = (bx & 1) + 2 * ((bz & 1) + 2 * (by & 1));
    block * BLOCK_VOXELS + sub * 8 + vox
}

/// What each `x` adds to `voxel_bit`: `x`, `y` and `z` set bits, or counts of blocks, apart from one another, so that
/// the bit of `x`, `y`, `z` is that of 0, `y`, `z` and this.
const BIT_ALONG_X: [usize; BEAM_BOX_SIDE] = {
    let mut along = [0; BEAM_BOX_SIDE];
    let mut x = 0;
    while x < BEAM_BOX_SIDE {
        along[x] = voxel_bit(x, 0, 0);
        x += 1;
    }
    along
};

const fn block_index(x: usize, y: usize, z: usize) -> usize {
    x + BEAM_BLOCKS_A_SIDE * (z + BEAM_BLOCKS_A_SIDE * y)
}

fn bit(words: &[u32], at: usize) -> bool {
    words[at / 32] >> (at % 32) & 1 != 0
}

/// One held chunk of a beam's opacity box: its packed voxel payload (`chunk::voxel`) and, on a
/// faceted world, its `ChunkGround`.
#[derive(Clone, Copy)]
pub struct BeamChunk<'a> {
    pub bytes: &'a [u8],
    pub ground: Option<&'a ChunkGround>,
}

/// Whether the voxel `voxel` lets no light by its side `face`: what the mesh leaves a face out against (`Cover`).
fn shuts(voxel: Voxel, face: usize, table: &MorkBlockTable) -> bool {
    table.opaque(voxel.block()) && Cover::of(true, SolidShape::of(voxel, table), face).is_whole()
}

/// Whether the neighbour at `[lx, ly, lz] + [ox, oy, oz]` of chunk `[dx, dy, dz]` shuts the whole side it shares with
/// that voxel; a neighbour whose chunk is not held in `chunks` does not.
#[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)] // chunk edge is 16, box is a few chunks
fn neighbour_shuts(
    bytes: &[u8],
    [dx, dy, dz]: [usize; 3],
    [lx, ly, lz]: [usize; 3],
    [ox, oy, oz]: [isize; 3],
    chunks: &[Option<BeamChunk<'_>>; BEAM_BOX_CHUNKS],
    table: &MorkBlockTable,
) -> bool {
    // The neighbour's side toward the voxel.
    let axis = usize::from(ox == 0) + usize::from(ox == 0 && oy == 0);
    let face = 2 * axis + usize::from(ox + oy + oz < 0);
    let edge = EDGE as isize;
    let (nx, ny, nz) = (lx as isize + ox, ly as isize + oy, lz as isize + oz);
    if (0..edge).contains(&nx) && (0..edge).contains(&ny) && (0..edge).contains(&nz) {
        return shuts(chunk::voxel(bytes, local_index(nx as usize, ny as usize, nz as usize)), face, table);
    }
    let side = BEAM_BOX_CHUNKS_A_SIDE as isize;
    let (cx, cy, cz) = (dx as isize + ox, dy as isize + oy, dz as isize + oz);
    if !(0..side).contains(&cx) || !(0..side).contains(&cy) || !(0..side).contains(&cz) {
        return false;
    }
    let Some(neighbour) = chunks[beam_box_chunk(cx as usize, cy as usize, cz as usize)] else {
        return false;
    };
    let wrap = |c: isize| c.rem_euclid(edge) as usize;
    shuts(chunk::voxel(neighbour.bytes, local_index(wrap(nx), wrap(ny), wrap(nz))), face, table)
}

/// Whether the voxel directly above `[lx, ly, lz]` of chunk `[dx, dy, dz]` was built and shuts its bottom, or lies in a
/// chunk above that is not held in `chunks` (which stays opaque).
fn whole_wall_above(
    entry: BeamChunk<'_>,
    ground: &ChunkGround,
    [dx, dy, dz]: [usize; 3],
    [lx, ly, lz]: [usize; 3],
    chunks: &[Option<BeamChunk<'_>>; BEAM_BOX_CHUNKS],
    table: &MorkBlockTable,
) -> bool {
    if ly + 1 < EDGE {
        return ground.mark([lx, ly + 1, lz]).is_some_and(Mark::is_built)
            && shuts(chunk::voxel(entry.bytes, local_index(lx, ly + 1, lz)), 2, table);
    }
    if dy + 1 >= BEAM_BOX_CHUNKS_A_SIDE {
        return true;
    }
    let Some(above) = chunks[beam_box_chunk(dx, dy + 1, dz)] else {
        return true;
    };
    let above_ground = above.ground.expect("faceted beam box carries ChunkGround");
    above_ground.mark([lx, 0, lz]).is_some_and(Mark::is_built)
        && shuts(chunk::voxel(above.bytes, local_index(lx, 0, lz)), 2, table)
}

/// Builds a beam's box in `words`, `BEAM_BOX_WORDS` long, from the chunks and column tops it meets,
/// as an actor box is laid (`light::ActorBox`).
pub struct OpacityBoxWriter<'a> {
    words: &'a mut [u32],
    origin: VoxelPos,
    /// How many blocks keep their slants' shapes, and how many slants found no room to.
    shaped: usize,
    lost: u32,
}

/// The facing of the slant a stored word is, if it is one.
fn slant(word: u16, table: &MorkBlockTable) -> Option<Facing> {
    let voxel = Voxel::from_bits(word)?;
    match SolidShape::of(voxel, table) {
        Some(SolidShape::Slant(uphill)) => Some(uphill),
        _ => None,
    }
}

impl<'a> OpacityBoxWriter<'a> {
    /// Starts the box centred on `centre` from the tops of the columns it meets, by number from the
    /// column of its lowest corner: until a chunk is laid in, its voxels are what the tops make of
    /// them.
    #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)] // a box is a few chunks
    pub fn begin(words: &'a mut [u32], centre: VoxelPos, tops: [&ColumnTops; BEAM_BOX_COLUMNS]) -> Self {
        assert_eq!(words.len(), BEAM_BOX_WORDS, "a beam box's words");
        let origin = beam_box_origin(centre);
        words.fill(0);
        let first = origin.chunk();
        let n = BEAM_BOX_SIDE;
        for z in 0..n {
            for x in 0..n {
                let at = VoxelPos::new(origin.x + x as i32, 0, origin.z + z as i32);
                let (dx, dz) = ((at.chunk().x - first.x) as usize, (at.chunk().z - first.z) as usize);
                let top = tops[dx + BEAM_BOX_CHUNKS_A_SIDE * dz][at.column_index()];
                // The voxels at or under the top, those inside the box.
                let under = (top - origin.y + 1).clamp(0, n as i32) as usize;
                for y in 0..under {
                    let at = voxel_bit(x, y, z);
                    words[at / 32] |= 1 << (at % 32);
                }
            }
        }
        Self { words, origin, shaped: 0, lost: 0 }
    }

    /// Keeps the shape of the slant at the box's voxel bit `at`, while there is room.
    fn keep_slant(&mut self, at: usize, uphill: Facing) {
        let (block, within) = (at / BLOCK_VOXELS, at % BLOCK_VOXELS);
        let half = 16 * (block % 2);
        let number = &mut self.words[BEAM_SHAPES_AT + block / 2];
        let mut own = (*number >> half & 0xffff) as usize;
        if own == 0 {
            if self.shaped == BEAM_SLANT_BLOCKS {
                self.lost += 1;
                return;
            }
            self.shaped += 1;
            own = self.shaped;
            #[allow(clippy::cast_possible_truncation)] // under `BEAM_SLANT_BLOCKS`
            let kept = own as u32;
            *number |= kept << half;
        }
        let shapes = BEAM_SLANTS_AT + (own - 1) * BLOCK_SHAPE_WORDS + within / 32;
        let turns = u32::from(uphill.turns());
        for (plane, bit) in [1, turns & 1, turns >> 1].into_iter().enumerate() {
            self.words[shapes + 2 * plane] |= bit << (within % 32);
        }
    }

    /// Lays in the box's voxels of its chunk `n` (`beam_box_chunk`), `word` giving the chunk's
    /// stored word at each voxel index.
    #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)] // a box is a few chunks
    pub fn lay(&mut self, n: usize, word: impl Fn(usize) -> u16, table: &MorkBlockTable) {
        let first = self.origin.chunk();
        let [dx, dy, dz] = beam_box_chunk_offset(n);
        let chunk = [first.x + dx as i32, first.y + dy as i32, first.z + dz as i32];
        let origin = [self.origin.x, self.origin.y, self.origin.z];
        let span = |axis: usize| {
            let low = (chunk[axis] << SHIFT) - origin[axis];
            low.max(0)..(low + EDGE as i32).min(BEAM_BOX_SIDE as i32)
        };
        let local = |at: i32, axis: usize| (at + origin[axis]).rem_euclid(EDGE as i32) as usize;
        let first = span(0).start;
        for y in span(1) {
            for z in span(2) {
                let row = voxel_bit(0, y as usize, z as usize);
                // A chunk's voxels lie along x one after another.
                let held_from = local_index(local(first, 0), local(y, 1), local(z, 2));
                for x in span(0) {
                    let held = word(held_from + (x - first) as usize);
                    let opaque = table.opaque(Voxel::block_of(held));
                    let at = row + BIT_ALONG_X[x as usize];
                    let bits = &mut self.words[at / 32];
                    *bits = *bits & !(1 << (at % 32)) | u32::from(opaque) << (at % 32);
                    if let Some(uphill) = if opaque { slant(held, table) } else { None } {
                        self.keep_slant(at, uphill);
                    }
                }
            }
        }
    }

    /// Builds a beam's whole opacity box from its held chunks and column tops, shared by the
    /// worker's cone job and `Replica::check_light`'s `light_beams`. With `faceted` off, lays every
    /// chunk through [`Self::lay`] unchanged to the bit. Returns what `finish` does.
    pub fn build(
        words: &'a mut [u32],
        centre: VoxelPos,
        tops: [&ColumnTops; BEAM_BOX_COLUMNS],
        chunks: &[Option<BeamChunk<'_>>; BEAM_BOX_CHUNKS],
        faceted: bool,
        table: &MorkBlockTable,
    ) -> u32 {
        let mut writer = Self::begin(words, centre, tops);
        if faceted {
            for (n, entry) in chunks.iter().enumerate() {
                let Some(&entry) = entry.as_ref() else { continue };
                writer.lay_faceted(n, entry, chunks, table);
            }
        } else {
            for (n, entry) in chunks.iter().enumerate() {
                let Some(entry) = entry else { continue };
                writer.lay(n, |index| chunk::voxel(entry.bytes, index).bits(), table);
            }
        }
        writer.finish()
    }

    /// Lays in the box's voxels of its chunk `n` (`beam_box_chunk`) on faceted ground. Marked
    /// voxels (`Mark::Whole`, `Mark::Nothing`) keep `table.opaque(block)` as-is. An unmarked
    /// natural opaque voxel filled only in part (`!wholly_ground`) clears unless:
    /// - one of its five non-top neighbours (`-y`, `-x`, `+x`, `-z`, `+z`) does not cover the whole face
    ///   between the two (`Cover`; an unheld neighbour chunk covers none), and that face lies wholly
    ///   underground (all four corners have `depth >= 0`); or
    /// - the voxel directly above holds an opaque block marked `Mark::Whole` (or lies in an unheld
    ///   chunk above), sealing the foot of a wall built on a slope.
    #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)] // a box is a few chunks
    fn lay_faceted(
        &mut self,
        n: usize,
        entry: BeamChunk<'_>,
        chunks: &[Option<BeamChunk<'_>>; BEAM_BOX_CHUNKS],
        table: &MorkBlockTable,
    ) {
        let ground = entry.ground.expect("faceted beam box carries ChunkGround");
        let solid_cells = ground.solid_cells();
        if solid_cells == u64::MAX {
            self.lay(n, |index| chunk::voxel(entry.bytes, index).bits(), table);
            return;
        }
        let first = self.origin.chunk();
        let [dx, dy, dz] = beam_box_chunk_offset(n);
        let chunk = [first.x + dx as i32, first.y + dy as i32, first.z + dz as i32];
        let origin = [self.origin.x, self.origin.y, self.origin.z];
        let low = [0, 1, 2].map(|axis| (chunk[axis] << SHIFT) - origin[axis]);
        let mut l_start = [0_usize; 3];
        let mut l_end = [0_usize; 3];
        for axis in 0..3 {
            let start = low[axis].max(0);
            let end = (low[axis] + EDGE as i32).min(BEAM_BOX_SIDE as i32);
            if start >= end {
                return;
            }
            l_start[axis] = (start - low[axis]) as usize;
            l_end[axis] = (end - low[axis]) as usize;
        }
        let c_start = l_start.map(|at| at / CELL_VOXELS);
        let c_end = l_end.map(|at| (at - 1) / CELL_VOXELS);
        for cy in c_start[1]..=c_end[1] {
            let y0 = (cy * CELL_VOXELS).max(l_start[1]);
            let y1 = ((cy + 1) * CELL_VOXELS).min(l_end[1]);
            for cz in c_start[2]..=c_end[2] {
                let z0 = (cz * CELL_VOXELS).max(l_start[2]);
                let z1 = ((cz + 1) * CELL_VOXELS).min(l_end[2]);
                for cx in c_start[0]..=c_end[0] {
                    let x0 = (cx * CELL_VOXELS).max(l_start[0]);
                    let x1 = ((cx + 1) * CELL_VOXELS).min(l_end[0]);
                    let cell = cx + CHUNK_CELLS * (cz + CHUNK_CELLS * cy);
                    let cell_solid = (solid_cells >> cell) & 1 != 0;
                    let mut marked_mask: Option<u64> = None;
                    let mut cell_corners: Option<CellCorners> = None;
                    for ly in y0..y1 {
                        let by = (low[1] + ly as i32) as usize;
                        let sub_y = ly % CELL_VOXELS;
                        for lz in z0..z1 {
                            let bz = (low[2] + lz as i32) as usize;
                            let sub_z = lz % CELL_VOXELS;
                            for lx in x0..x1 {
                                let bx = (low[0] + lx as i32) as usize;
                                let voxel = chunk::voxel(entry.bytes, local_index(lx, ly, lz));
                                let mut opaque = table.opaque(voxel.block());
                                if opaque && !cell_solid {
                                    let sub_x = lx % CELL_VOXELS;
                                    let vbit = 1_u64 << (sub_x + CELL_VOXELS * (sub_z + CELL_VOXELS * sub_y));
                                    let marked = *marked_mask
                                        .get_or_insert_with(|| ground.whole_mask(cell) | ground.dug_mask(cell));
                                    if marked & vbit == 0 {
                                        let corners = *cell_corners.get_or_insert_with(|| ground.cell_corners(cell));
                                        let sub = [sub_x, sub_y, sub_z];
                                        if !corners.wholly_ground(sub) {
                                            let mut seal = whole_wall_above(
                                                entry,
                                                ground,
                                                [dx, dy, dz],
                                                [lx, ly, lz],
                                                chunks,
                                                table,
                                            );
                                            if !seal {
                                                let buried = corners.buried_faces(sub);
                                                for (bit, offset) in BURIED_NEIGHBOURS.into_iter().enumerate() {
                                                    if (buried >> bit) & 1 != 0
                                                        && !neighbour_shuts(
                                                            entry.bytes,
                                                            [dx, dy, dz],
                                                            [lx, ly, lz],
                                                            offset,
                                                            chunks,
                                                            table,
                                                        )
                                                    {
                                                        seal = true;
                                                        break;
                                                    }
                                                }
                                            }
                                            opaque = seal;
                                        }
                                    }
                                }
                                let at = voxel_bit(bx, by, bz);
                                let word = &mut self.words[at / 32];
                                *word = *word & !(1 << (at % 32)) | u32::from(opaque) << (at % 32);
                                if let Some(uphill) = if opaque { slant(voxel.bits(), table) } else { None } {
                                    self.keep_slant(at, uphill);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Sets the coarse level and the table of `ahead` from the voxels laid. Returns how many slants stay wholly shut, as the box had no room for
    /// their shapes.
    pub fn finish(self) -> u32 {
        let (voxels, coarse) = self.words[..BEAM_SHAPES_AT].split_at_mut(BEAM_VOXEL_WORDS);
        coarse.fill(0);
        for (block, words) in voxels.chunks(BLOCK_VOXELS / 32).enumerate() {
            if words.iter().any(|&word| word != 0) {
                coarse[block / 32] |= 1 << (block % 32);
            }
        }
        ahead::lay(self.words);
        self.lost
    }
}

/// What a walk meets at a voxel of a box: see `OpacityBox::cell`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cell {
    Opaque,
    /// A clear cell of this edge in voxels, a whole block, a 2-voxel sub-block or a voxel.
    Clear(i32),
}

/// A beam's box as built: what the picture's walk reads.
#[derive(Clone, Copy, Debug)]
pub struct OpacityBox<'a> {
    pub words: &'a [u32],
    /// The voxel it is centred on: every walk from an eye in it lies in the box.
    pub centre: VoxelPos,
}

impl OpacityBox<'_> {
    /// The box's voxel `x`, `y`, `z`, from its lowest.
    #[cfg(test)]
    fn opaque(&self, at: [usize; 3]) -> bool {
        bit(self.words, voxel_bit(at[0], at[1], at[2]))
    }

    fn block_opaque(&self, block: [usize; 3]) -> bool {
        bit(&self.words[BEAM_VOXEL_WORDS..], block_index(block[0], block[1], block[2]))
    }

    /// The facing of the slant in world voxel `at`, if it is in the box and the box keeps its shape.
    pub(crate) fn slant_at(&self, at: VoxelPos) -> Option<Facing> {
        let origin = beam_box_origin(self.centre);
        let within = [at.x - origin.x, at.y - origin.y, at.z - origin.z].map(|c| usize::try_from(c).ok());
        let [Some(x), Some(y), Some(z)] = within else { return None };
        (x.max(y).max(z) < BEAM_BOX_SIDE).then(|| self.slant([x, y, z])).flatten()
    }

    /// The facing of the slant that shuts the box's voxel `at`, if the box keeps its shape.
    #[allow(clippy::cast_possible_truncation)] // two bits
    fn slant(&self, at: [usize; 3]) -> Option<Facing> {
        let at = voxel_bit(at[0], at[1], at[2]);
        let (block, within) = (at / BLOCK_VOXELS, at % BLOCK_VOXELS);
        let own = (self.words[BEAM_SHAPES_AT + block / 2] >> (16 * (block % 2)) & 0xffff) as usize;
        let shapes = BEAM_SLANTS_AT + own.checked_sub(1)? * BLOCK_SHAPE_WORDS + within / 32;
        let [slant, low, high] = [0, 2, 4].map(|plane| self.words[shapes + plane] >> (within % 32) & 1);
        (slant != 0).then(|| Facing::of_turns((low | high << 1) as u8)).flatten()
    }

    /// The eight voxel bits of the 2-voxel sub-block holding `at`.
    fn sub_bits(&self, at: [usize; 3]) -> u32 {
        let block = block_index(at[0] / BEAM_BLOCK, at[1] / BEAM_BLOCK, at[2] / BEAM_BLOCK);
        let word = self.words[block * 2 + ((at[1] >> 1) & 1)];
        let byte = ((at[0] >> 1) & 1) | (at[2] & 2);
        (word >> (byte * 8)) & 0xff
    }

    /// What the walk meets at the box's voxel `at`: the voxel itself when it is opaque, else the
    /// edge of the largest clear cell around it that the walk crosses in one move. A 4-voxel block
    /// with no opaque voxel is one; inside an occupied block, a 2-voxel sub-block with none is
    /// another; else the voxel.
    fn cell(&self, at: [usize; 3]) -> Cell {
        if !self.block_opaque(at.map(|at| at / BEAM_BLOCK)) {
            return Cell::Clear(BEAM_BLOCK as i32);
        }
        let sub = self.sub_bits(at);
        if sub == 0 {
            return Cell::Clear(2);
        }
        let vox = (at[0] & 1) | ((at[2] & 1) << 1) | ((at[1] & 1) << 2);
        if (sub >> vox) & 1 != 0 { Cell::Opaque } else { Cell::Clear(1) }
    }

    /// Whether every voxel from `first` to `last`, the box's own, is open: a block with none opaque is passed
    /// over whole.
    fn open(&self, first: [usize; 3], last: [usize; 3]) -> bool {
        let blocks = |axis: usize| first[axis] / BEAM_BLOCK..=last[axis] / BEAM_BLOCK;
        let within = |axis: usize, block: usize| {
            first[axis].max(block * BEAM_BLOCK)..=last[axis].min(block * BEAM_BLOCK + BEAM_BLOCK - 1)
        };
        blocks(1).all(|by| {
            blocks(2).all(|bz| {
                blocks(0).all(|bx| {
                    !self.block_opaque([bx, by, bz])
                        || within(1, by)
                            .all(|y| within(2, bz).all(|z| within(0, bx).all(|x| !bit(self.words, voxel_bit(x, y, z)))))
                })
            })
        })
    }

    /// Whether every walk from `beam`'s eye to a point of the box from `low` to `high`, in the beam's frame,
    /// is clear. True only when every voxel within `CLEAR_MARGIN` of those segments lies in this box and is
    /// open: the volume is the hull of the eye and the box, taken a slab of voxels at a time across the
    /// axis they are furthest apart on. An eye within the box's span on every axis proves nothing.
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, clippy::cast_sign_loss)] // inside the box
    fn clear_to(&self, beam: &Beam, low: [f32; 3], high: [f32; 3]) -> bool {
        let eye = beam.eye;
        let origin = beam_box_origin(self.centre);
        let frame = beam.frame;
        let shift = [(frame.x << SHIFT) - origin.x, (frame.y << SHIFT) - origin.y, (frame.z << SHIFT) - origin.z];
        for axis in 0..3 {
            let least = eye[axis].min(low[axis]) - CLEAR_MARGIN + shift[axis] as f32;
            let most = eye[axis].max(high[axis]) + CLEAR_MARGIN + shift[axis] as f32;
            // Said so that a corner that is not a number is refused, as is an empty box.
            if !(low[axis] <= high[axis] && least >= 0.0 && most < BEAM_BOX_SIDE as f32) {
                return false;
            }
        }
        let gap: [f32; 3] = std::array::from_fn(|axis| (low[axis] - eye[axis]).max(eye[axis] - high[axis]));
        let along = (1..3).fold(0, |best, axis| if gap[axis] > gap[best] { axis } else { best });
        let near = gap[along];
        if near <= 0.0 {
            return false;
        }
        // From here `from` and `to` are distances from the eye along that axis, toward the box.
        let (sign, far) =
            if low[along] > eye[along] { (1.0, high[along] - eye[along]) } else { (-1.0, eye[along] - low[along]) };
        let end = eye[along] + sign * far;
        let first = (eye[along].min(end) - CLEAR_MARGIN).floor() as i32;
        let last = (eye[along].max(end) + CLEAR_MARGIN).floor() as i32;
        for slab in first..=last {
            let one = sign * (slab as f32 - CLEAR_MARGIN - eye[along]);
            let other = sign * ((slab + 1) as f32 + CLEAR_MARGIN - eye[along]);
            let (from, to) = (one.min(other).max(0.0), one.max(other).min(far));
            if from > to {
                continue;
            }
            // The fractions of the way to the box's points at which a segment can be in the slab.
            let (early, late) = (from / far, (to / near).min(1.0));
            let mut span = [(slab, slab); 3];
            for axis in (0..3).filter(|&axis| axis != along) {
                let (under, over) = (low[axis] - eye[axis], high[axis] - eye[axis]);
                let lowest = eye[axis] + (early * under).min(late * under) - CLEAR_MARGIN;
                let highest = eye[axis] + (early * over).max(late * over) + CLEAR_MARGIN;
                span[axis] = (lowest.floor() as i32, highest.floor() as i32);
            }
            // A span found afresh can round past the box the ends were found in, and a number under 0 would wrap.
            if (0..3).any(|axis| span[axis].0 + shift[axis] < 0 || span[axis].1 + shift[axis] >= BEAM_BOX_SIDE as i32) {
                return false;
            }
            let first_voxel = std::array::from_fn(|axis| (span[axis].0 + shift[axis]) as usize);
            let last_voxel = std::array::from_fn(|axis| (span[axis].1 + shift[axis]) as usize);
            if !self.open(first_voxel, last_voxel) {
                return false;
            }
        }
        true
    }

    /// `Beam::light_at` from the box, for an eye in the box's centre voxel and a cone no longer than
    /// `MAX_CONE_RANGE_M`: the same, but for what is seen over a slant's slope.
    pub fn light_at(&self, beam: &Beam, point: [f32; 3]) -> u8 {
        beam.lit(point, |walk| self.walk(beam.frame, walk))
    }

    /// Whether the walk is clear, crossing a clear 4-voxel block or 2-voxel sub-block in one move:
    /// to the voxel where it leaves the cell, found by the walk's own rule. A slant shuts it only where it meets the
    /// slant's solid.
    #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)] // a box is a few dozen voxels
    fn walk(&self, frame: ChunkPos, mut walk: Walk) -> bool {
        let origin = beam_box_origin(self.centre);
        let shift = [(frame.x << SHIFT) - origin.x, (frame.y << SHIFT) - origin.y, (frame.z << SHIFT) - origin.z];
        loop {
            let at: [i32; 3] = std::array::from_fn(|axis| walk.voxel[axis] + shift[axis]);
            assert!(at.iter().all(|&at| (0..BEAM_BOX_SIDE as i32).contains(&at)), "the walk stays in its box");
            let at_box = at.map(|at| at as usize);
            let cell = match self.cell(at_box) {
                Cell::Clear(cell) => cell,
                Cell::Opaque if self.slant(at_box).is_some_and(|uphill| walk.passes(uphill)) => 1,
                Cell::Opaque => return false,
            };
            if cell == 1 {
                let Some(axis) = walk.next() else { return true };
                walk.step(axis);
                continue;
            }
            let mask = cell - 1;
            // The steps on each axis to its first voxel past the cell, and when the last is taken;
            // an axis with fewer steps left stays in the cell.
            let leaving = (0..3)
                .filter_map(|axis| {
                    let to = if walk.sign[axis] > 0 { cell - (at[axis] & mask) } else { (at[axis] & mask) + 1 };
                    (walk.sign[axis] != 0 && to <= walk.left[axis])
                        .then(|| (walk.time(axis, walk.voxel[axis] + (to - 1) * walk.sign[axis]), axis, to))
                })
                .min_by(|&(a, b, _), &(c, d, _)| Walk::earlier((a, b), (c, d)));
            let Some((when, exit, to)) = leaving else { return true };
            for axis in (0..3).filter(|&axis| axis != exit) {
                while walk.left[axis] > 0
                    && Walk::earlier((walk.time(axis, walk.voxel[axis]), axis), (when, exit)).is_lt()
                {
                    walk.step(axis);
                }
            }
            for _ in 0..to {
                walk.step(exit);
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
