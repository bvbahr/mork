//! The cone light (D-ZS43UVPNS5JBWJAV): light from a carrier's eye along its look, which
//! reaches a point within the cone's half angle and range at a level falling linearly from the
//! item's to 0 at the range, when the straight line from the eye to the point crosses no opaque
//! voxel. It is the sim's model of a beam, so that the picture's walk and, once it reads light, the
//! server's perception answer alike; it answers for a point, as perception asks, in the frame of
//! the eye's chunk (D-NSOU4ADVCOQXUYOB), in voxels.
//!
//! A beam is drawn from an `OpacityBox`, a bit a voxel around the eye's voxel with a coarse level a
//! bit a block, which a cone job builds; walking the box gives what walking the world does.

// The cone is light, not worldgen: it is the same on every machine of one build (D-276Z5EFVMZJ73CIW).
#![allow(clippy::float_arithmetic, clippy::cast_precision_loss)]

use super::block::{MorkBlockId, MorkBlockTable};
use super::coords::{ChunkPos, EDGE, SHIFT, VOXELS_PER_METRE, VoxelPos, local_index};
use super::light::ColumnTops;
use crate::actors::position::MorkPosition;
use crate::content::ConeContent;
use crate::movement::{heading_radians, pitch_radians};

/// The furthest a cone light reaches: a bound of the mechanism, which sizes a beam's box.
pub const MAX_CONE_RANGE_M: u8 = 20;
/// The widest a cone's half angle is: short of a half space, so a cone has a look.
pub const MAX_CONE_HALF_ANGLE_DEGREES: u8 = 89;
/// `MAX_CONE_RANGE_M` in voxels.
pub const MAX_CONE_RANGE_VOXELS: usize = MAX_CONE_RANGE_M as usize * VOXELS_PER_METRE as usize;

/// A cone light posed: its eye and look, in the frame of the eye's chunk, in voxels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    /// The chunk whose lowest corner the frame starts at.
    pub frame: ChunkPos,
    /// The eye's point, in voxels from the frame's corner.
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
            eye: eye.offset.map(|metres| metres * VOXELS_PER_METRE as f32),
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
    fn looks_into(&self, low: [f32; 3], high: [f32; 3]) -> bool {
        let apart: [f32; 3] =
            std::array::from_fn(|axis| self.eye[axis].clamp(low[axis], high[axis].max(low[axis])) - self.eye[axis]);
        apart.iter().map(|d| d * d).sum::<f32>() < self.range * self.range && self.meets(low, high)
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
        let mut walk = Self { eye, inverse: [0.0; 3], sign: [0; 3], voxel, left: [0; 3] };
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
/// The words of a beam's box.
pub const BEAM_BOX_WORDS: usize = BEAM_VOXEL_WORDS + BEAM_COARSE_WORDS;
/// The chunks a box meets on each axis, wherever it starts. Its chunks and columns are numbered
/// from the chunk of its lowest corner, x fastest, then z, then y, as an actor box's are.
pub const BEAM_BOX_CHUNKS_A_SIDE: usize = (BEAM_BOX_SIDE - 1).div_ceil(EDGE) + 1;
pub const BEAM_BOX_CHUNKS: usize = BEAM_BOX_CHUNKS_A_SIDE.pow(3);
pub const BEAM_BOX_COLUMNS: usize = BEAM_BOX_CHUNKS_A_SIDE.pow(2);
const _: () = assert!(BLOCK_VOXELS.is_multiple_of(32), "a block's bits are whole words");

/// How far the volume `OpacityBox::mark_clear` tests is widened, in voxels: more than a picture's point and
/// walk, in `f32`, stray from the segments it stands for, or a tie steps past them.
const CLEAR_MARGIN: f32 = 1.0 / 16.0;

/// The heights over a figure's feet, in voxels, from which `OpacityBox::mark_clear` tries to prove it, lowest first,
/// as the lower it holds the less of the figure walks: just over the margin, so that the ground stood on stays out;
/// one voxel; and two, over ground a voxel higher beside the figure.
const PROOF_FLOORS: [f32; 3] = [1.5 * CLEAR_MARGIN, 1.0, 2.0];

/// The furthest from a beam's frame, in voxels on each axis, that a picture's place may lie for anything to be
/// proved of it: an `f32` there is spaced 2⁻¹¹ voxels, so the sums with it stray far less than `CLEAR_MARGIN`.
const PROOF_REACH: f32 = 4096.0;

/// `at` in the frame `frame`, in voxels, as `Beam::point` gives it, for a place within `PROOF_REACH`; `None` past
/// it, whatever the chunks.
#[allow(clippy::cast_precision_loss)] // one past the reach is refused however it rounds
fn proof_from(frame: ChunkPos, at: &MorkPosition) -> Option<[f32; 3]> {
    let frame = [frame.x, frame.y, frame.z];
    let from: [f32; 3] = std::array::from_fn(|axis| {
        let chunks = i64::from(at.chunk[axis]) - i64::from(frame[axis]);
        (chunks << SHIFT) as f32 + at.offset[axis] * VOXELS_PER_METRE as f32
    });
    from.iter().all(|from| from.abs() <= PROOF_REACH).then_some(from)
}

/// A box by its lowest and highest corners, in metres from a position: what a drawn figure lies within.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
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

const fn block_index(x: usize, y: usize, z: usize) -> usize {
    x + BEAM_BLOCKS_A_SIDE * (z + BEAM_BLOCKS_A_SIDE * y)
}

fn bit(words: &[u32], at: usize) -> bool {
    words[at / 32] >> (at % 32) & 1 != 0
}

/// Builds a beam's box in `words`, `BEAM_BOX_WORDS` long, from the chunks and column tops it meets,
/// as an actor box is laid (`light::ActorBox`).
pub struct OpacityBoxWriter<'a> {
    words: &'a mut [u32],
    origin: VoxelPos,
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
        Self { words, origin }
    }

    /// Lays in the box's voxels of its chunk `n` (`beam_box_chunk`), `block` giving the chunk's
    /// block at each voxel index.
    #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)] // a box is a few chunks
    pub fn lay(&mut self, n: usize, block: impl Fn(usize) -> MorkBlockId, table: &MorkBlockTable) {
        let first = self.origin.chunk();
        let [dx, dy, dz] = beam_box_chunk_offset(n);
        let chunk = [first.x + dx as i32, first.y + dy as i32, first.z + dz as i32];
        let origin = [self.origin.x, self.origin.y, self.origin.z];
        let span = |axis: usize| {
            let low = (chunk[axis] << SHIFT) - origin[axis];
            low.max(0)..(low + EDGE as i32).min(BEAM_BOX_SIDE as i32)
        };
        let local = |at: i32, axis: usize| (at + origin[axis]).rem_euclid(EDGE as i32) as usize;
        for y in span(1) {
            for z in span(2) {
                for x in span(0) {
                    let opaque = table.opaque(block(local_index(local(x, 0), local(y, 1), local(z, 2))));
                    let at = voxel_bit(x as usize, y as usize, z as usize);
                    let word = &mut self.words[at / 32];
                    *word = *word & !(1 << (at % 32)) | u32::from(opaque) << (at % 32);
                }
            }
        }
    }

    /// Sets the coarse level from the voxels laid.
    pub fn finish(self) {
        let (voxels, coarse) = self.words.split_at_mut(BEAM_VOXEL_WORDS);
        coarse.fill(0);
        for (block, words) in voxels.chunks(BLOCK_VOXELS / 32).enumerate() {
            if words.iter().any(|&word| word != 0) {
                coarse[block / 32] |= 1 << (block % 32);
            }
        }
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

    /// Sets bit `slot` of `masks[i]` where `beam`'s walk, through this box, to every point of `standing[i]` from
    /// some height up is clear; a picture need not walk the beam there. `standing[i]` holds a figure from its feet,
    /// `low[1]`, in metres from `at`. The height is the lowest of `PROOF_FLOORS` over the feet that holds, and
    /// `above[i]`, in the same metres, is raised to it: one height serves all the bits of a mask, the highest any of
    /// its beams holds from, as a beam clear to all over a height is clear to all over a greater one. Figures past
    /// the beam's range or outside its cone are not looked into, and are left as they are, as are those nothing is
    /// proved of: all of them where `at` lies past `PROOF_REACH` of the beam's frame.
    pub fn mark_clear(
        &self,
        slot: u32,
        beam: &Beam,
        at: &MorkPosition,
        standing: &[MorkBounds],
        masks: &mut [u32],
        above: &mut [f32],
    ) {
        let Some(from) = proof_from(beam.frame, at) else { return };
        let voxels = VOXELS_PER_METRE as f32;
        for ((bounds, mask), above) in standing.iter().zip(masks).zip(above) {
            let low: [f32; 3] = std::array::from_fn(|axis| from[axis] + bounds.low[axis] * voxels);
            let high: [f32; 3] = std::array::from_fn(|axis| from[axis] + bounds.high[axis] * voxels);
            let over = |floor: f32| [low[0], low[1] + floor, low[2]];
            // The lowest floor's box holds the others: a beam that does not look into it is asked nothing of them.
            if !beam.looks_into(over(PROOF_FLOORS[0]), high) {
                continue;
            }
            if let Some(floor) = PROOF_FLOORS.into_iter().find(|&floor| self.clear_to(beam, over(floor), high)) {
                *mask |= 1 << slot;
                *above = above.max(bounds.low[1] + floor / voxels);
            }
        }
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

    /// `Beam::light_at` from the box: the same for an eye in the box's centre voxel, with a cone
    /// no longer than `MAX_CONE_RANGE_M`.
    pub fn light_at(&self, beam: &Beam, point: [f32; 3]) -> u8 {
        beam.lit(point, |walk| self.walk(beam.frame, walk))
    }

    /// Whether the walk is clear, crossing a clear 4-voxel block or 2-voxel sub-block in one move:
    /// to the voxel where it leaves the cell, found by the walk's own rule.
    #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)] // a box is a few dozen voxels
    fn walk(&self, frame: ChunkPos, mut walk: Walk) -> bool {
        let origin = beam_box_origin(self.centre);
        let shift = [(frame.x << SHIFT) - origin.x, (frame.y << SHIFT) - origin.y, (frame.z << SHIFT) - origin.z];
        loop {
            let at: [i32; 3] = std::array::from_fn(|axis| walk.voxel[axis] + shift[axis]);
            assert!(at.iter().all(|&at| (0..BEAM_BOX_SIDE as i32).contains(&at)), "the walk stays in its box");
            let Cell::Clear(cell) = self.cell(at.map(|at| at as usize)) else { return false };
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

mod shade;
pub use shade::{SHADE_WORDS, ShadeFigure};

impl OpacityBox<'_> {
    /// Whether `beam`, its cone's edge widened by `edge` in cosines, looks into the figure within `bounds`, in
    /// metres from `at`.
    pub fn looks_into(beam: &Beam, at: &MorkPosition, bounds: &MorkBounds, edge: f32) -> bool {
        let Some(from) = proof_from(beam.frame, at) else { return false };
        let voxels = VOXELS_PER_METRE as f32;
        let low = std::array::from_fn(|axis| from[axis] + bounds.low[axis] * voxels);
        let high = std::array::from_fn(|axis| from[axis] + bounds.high[axis] * voxels);
        Beam { cos_half_angle: beam.cos_half_angle - edge, ..*beam }.looks_into(low, high)
    }

    /// Whether `above`, in the metres of `bounds`, is the lowest height a figure is proved from.
    pub fn proved_from_its_feet(bounds: &MorkBounds, above: f32) -> bool {
        above <= bounds.low[1] + PROOF_FLOORS[0] / VOXELS_PER_METRE as f32 + 1e-4
    }
}

#[cfg(test)]
pub(crate) mod tests;
