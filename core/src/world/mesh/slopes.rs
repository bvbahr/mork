//! What a chunk draws of the slopes over its ground. A slope lies whole in the open voxel over its
//! ground and is drawn by the chunk that holds that voxel, the ground of the chunk below included,
//! so every chunk draws inside its own box and none has to know how a neighbour is meshed. Its top
//! takes the place of the ground's flat one and of the sides it hides whole, and a riser closes each
//! lifted edge that this chunk cannot answer for.

use super::{AXES, Corner, Quad, STEP, TOP_CORNERS, brighter, corners};
use crate::actors::arena::Full;
use crate::world::block::{AIR, MorkBlockTable};
use crate::world::coords::{EDGE, SHIFT, VOLUME, VoxelPos, local_index, local_xyz};
use crate::world::light::{CENTRE, Gather, Heap, LightVolume, Store, volume_index};
use crate::world::slope::{Ground, RISE_ONE, Ramps, Slope};

/// A rise that reaches the top of the slope's voxel.
const WHOLE: u8 = 64;
const _: () = assert!(WHOLE as i32 == RISE_ONE);

/// The slopes a chunk draws, what a worker keeps of them between jobs: made once, so that a job
/// allocates nothing.
pub struct Slopes<S: Store = Heap> {
    /// The slope in each open voxel of the chunk, by `local_index`.
    cells: S::Buf<Option<Slope>>,
    /// Whether any cell holds one, so that a chunk with none asks no cell.
    any: bool,
    /// Whether one lies on the chunk's floor, over ground of the chunk below.
    floor: bool,
}

/// A worker holds a slope's room for every voxel.
const _: () = assert!(size_of::<Option<Slope>>() == 5);

impl Default for Slopes {
    fn default() -> Self {
        Self::made_in(&Heap).expect("the heap makes any buffer")
    }
}

impl<S: Store> Slopes<S> {
    pub fn made_in(store: &S) -> Result<Self, Full> {
        Ok(Self { cells: store.buf(VOLUME, None)?, any: false, floor: false })
    }

    /// Works out the slopes of the centre chunk of `volume`, laid, from the blocks and marks of
    /// `ground`, with runs of at most `cap` cells: none at a cap of 0. Only an open voxel over a
    /// block is asked about, and ground that bears no ramp answers from that block and the voxel.
    pub fn derive(&mut self, volume: &LightVolume<S>, ground: &impl Ground, table: &MorkBlockTable, cap: u8) {
        if self.any {
            self.cells.fill(None);
        }
        (self.any, self.floor) = (false, false);
        if cap == 0 {
            return;
        }
        let ramps = Ramps::new(ground, table, cap);
        let centre = volume.centre();
        let low = [centre.x, centre.y, centre.z].map(|c| c << SHIFT);
        for i in 0..VOLUME {
            let (x, y, z) = local_xyz(i);
            let voxel = volume_index(CENTRE + x, CENTRE + y, CENTRE + z);
            if volume.id(voxel) != AIR || volume.id(voxel.wrapping_add_signed(-STEP[1])) == AIR {
                continue;
            }
            let [dx, dy, dz] = [x, y, z].map(|c| i32::try_from(c).expect("a chunk's voxel"));
            let under = VoxelPos::new(low[0] + dx, low[1] + dy - 1, low[2] + dz);
            if let Some(slope) = ramps.slope_by_corner(under) {
                self.cells[i] = Some(slope);
                self.any = true;
                self.floor |= y == 0;
            }
        }
    }

    /// Whether any voxel of the chunk has a slope.
    pub(super) fn any(&self) -> bool {
        self.any
    }

    /// Whether a slope lies on the chunk's floor, which a chunk with no face of its own draws.
    pub(super) fn on_floor(&self) -> bool {
        self.floor
    }

    /// Whether the open voxel at `at` in the chunk holds a slope, so `world::finish` pins corners
    /// touching it even when the ramp rests on a finished block.
    pub(in crate::world) fn has_slope(&self, at: [usize; 3]) -> bool {
        self.any && self.at(at).is_some()
    }

    fn at(&self, [x, y, z]: [usize; 3]) -> Option<Slope> {
        self.cells[local_index(x, y, z)]
    }

    /// Whether the face `face` of the block at `at` in the chunk is left out for the slope in front
    /// of it: the top of ground this chunk draws sloped, and a side a slope meets with both corners
    /// a whole voxel up, which hides all of it. A slope of another chunk's hides nothing, as that
    /// chunk may be meshed without it.
    pub(super) fn hides(&self, at: [usize; 3], face: usize) -> bool {
        let Some(slope) = beside(at, face).and_then(|front| self.at(front)) else {
            return false;
        };
        match face {
            2 => false,
            3 => true,
            side => edge(slope, side ^ 1) == [WHOLE; 2],
        }
    }

    /// What the open voxel at `at` in the chunk, `voxel` in the volume, draws of its slope toward
    /// `face`: the top, or the riser on that side.
    // Hinted: without it, meshing sloped ground took 2 % longer once the volume's store was generic.
    #[inline]
    pub(super) fn draw(
        &self,
        volume: &LightVolume<S>,
        at: [usize; 3],
        voxel: usize,
        face: usize,
        out: &mut impl Gather<Quad>,
    ) {
        let Some(slope) = self.at(at) else {
            return;
        };
        let block = volume.id(voxel.wrapping_add_signed(-STEP[1]));
        if face == 3 {
            out.push(Quad::top(at, block, slope, slope_corners(volume, voxel, slope.rises)));
            return;
        }
        if face == 2 {
            return;
        }
        let rises = edge(slope, face);
        if rises == [0; 2] {
            return;
        }
        let (axis, ua, va) = AXES[face / 2];
        let step = if face % 2 == 1 { STEP[axis] } else { -STEP[axis] };
        let across = voxel.wrapping_add_signed(step);
        // What hides a riser is what hides any face, and the slope across where both edges agree.
        let met = beside(at, face).and_then(|across| self.at(across)).is_some_and(|s| edge(s, face ^ 1) == rises);
        if met || volume.opaque(across) {
            return;
        }
        out.push(Quad::riser(at, face, block, rises, corners(volume, across, (STEP[ua], STEP[va]))));
    }
}

/// The voxel of the chunk next to `at` toward `face`, if the chunk holds it.
fn beside(mut at: [usize; 3], face: usize) -> Option<[usize; 3]> {
    let axis = face / 2;
    at[axis] = if face % 2 == 1 { at[axis] + 1 } else { at[axis].checked_sub(1)? };
    (at[axis] < EDGE).then_some(at)
}

/// The rises of the two corners of `slope` on the side the side face `face` points to, the one lower
/// along that edge first.
fn edge(slope: Slope, face: usize) -> [u8; 2] {
    let (rises, far) = (slope.rises, face % 2);
    match face / 2 {
        0 => [rises[2 * far], rises[2 * far + 1]],
        _ => [rises[far], rises[2 + far]],
    }
}

/// The corners of a sloped top in the open voxel `voxel`, its corners standing `rises` in the
/// model's order (`Slope::rises`): each as a top face's over the ground, in the slope's own layer.
/// A corner lifted the whole way, under an open voxel, is also as bright as the layer above has it,
/// never less than in its own, and is occluded as that layer is, which is what stands over it.
pub(super) fn slope_corners<S: Store>(volume: &LightVolume<S>, voxel: usize, rises: [u8; 4]) -> [Corner; 4] {
    let (_, ua, va) = AXES[1];
    let mut lit = corners(volume, voxel, (STEP[ua], STEP[va]));
    let above = voxel.wrapping_add_signed(STEP[1]);
    if !volume.opaque(above) {
        let upper = corners(volume, above, (STEP[ua], STEP[va]));
        for (k, corner) in TOP_CORNERS.into_iter().enumerate() {
            if rises[corner] == WHOLE {
                lit[k] = Corner { light: brighter(lit[k].light, upper[k].light), ao: upper[k].ao };
            }
        }
    }
    lit
}
