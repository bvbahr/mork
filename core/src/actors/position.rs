//! Actor positions as a chunk coordinate plus an f32 offset inside the chunk, so that precision
//! does not fall off with distance from the origin (D-NSOU4ADVCOQXUYOB). All arithmetic across
//! chunk borders goes through here.

use crate::world::coords::{EDGE, SHIFT, VOXEL_METRES};

#[allow(clippy::cast_precision_loss)] // 16
const CHUNK_METRES: f64 = EDGE as f64 * VOXEL_METRES as f64;
#[allow(clippy::cast_possible_truncation)] // 8, exactly
const CHUNK_METRES_F32: f32 = CHUNK_METRES as f32;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorkPosition {
    pub chunk: [i32; 3],
    /// Metres from the chunk's low corner, each at least 0 and less than a chunk's edge.
    pub offset: [f32; 3],
}

/// The longest move on any axis: far past a frame's step or the camera's distance from what it
/// looks at, and short enough that the chunk count it carries is exact.
pub const MAX_MOVE_METRES: f32 = 1024.0;

impl MorkPosition {
    /// The middle of the voxel at `voxel`, which no wall of its column is near.
    pub fn of_voxel_centre(voxel: [i32; 3]) -> Self {
        Self {
            chunk: voxel.map(|at| at >> SHIFT),
            offset: voxel.map(|at| {
                let local = at.rem_euclid(1 << SHIFT);
                // A voxel's place within its chunk is below the chunk's edge, exact in an f32.
                #[allow(clippy::cast_precision_loss)]
                let local = local as f32;
                (local + 0.5) * VOXEL_METRES
            }),
        }
    }

    /// The voxel the point is in.
    pub fn voxel(&self) -> [i32; 3] {
        std::array::from_fn(|axis| {
            // An offset is inside its chunk, so its voxel is one of the chunk's.
            #[allow(clippy::cast_possible_truncation)]
            let local = (self.offset[axis] / VOXEL_METRES).floor() as i32;
            (self.chunk[axis] << SHIFT).wrapping_add(local)
        })
    }

    /// The point `metres` from the world's origin; `None` for one that is not finite or lies past
    /// the world's last chunk.
    #[allow(clippy::cast_possible_truncation)] // checked against i32's range first
    pub fn at_metres(metres: [f64; 3]) -> Option<Self> {
        let mut out = Self::default();
        for ((chunk, offset), metres) in out.chunk.iter_mut().zip(&mut out.offset).zip(metres) {
            let chunks = (metres / CHUNK_METRES).floor();
            if !chunks.is_finite() || chunks < f64::from(i32::MIN) || chunks > f64::from(i32::MAX) {
                return None;
            }
            *chunk = chunks as i32;
            // Below the edge, as the f64 remainder is; rounding to f32 may still reach it.
            *offset = ((metres - chunks * CHUNK_METRES) as f32).min(CHUNK_METRES_F32.next_down());
        }
        Some(out)
    }

    /// Moved by `delta` metres, carried into the chunk coordinate so the offset stays inside its
    /// chunk; `None` for a delta that is not finite or is longer than `MAX_MOVE_METRES` on an axis,
    /// or a move past the world's last chunk.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)] // at most MAX_MOVE_METRES of chunks, checked above
    pub fn moved(&self, delta: [f32; 3]) -> Option<Self> {
        if !delta.iter().all(|d| d.is_finite() && d.abs() <= MAX_MOVE_METRES) {
            return None;
        }
        let mut out = *self;
        for ((chunk, offset), delta) in out.chunk.iter_mut().zip(&mut out.offset).zip(delta) {
            let metres = f64::from(*offset) + f64::from(delta);
            let mut chunks = (metres / CHUNK_METRES).floor();
            *offset = (metres - chunks * CHUNK_METRES) as f32;
            // Rounding to f32 can land exactly on the edge, which belongs to the next chunk.
            if *offset >= CHUNK_METRES_F32 {
                chunks += 1.0;
                *offset = 0.0;
            }
            *chunk = chunk.checked_add(chunks as i32)?;
        }
        Some(out)
    }

    /// Metres from `self` to `to`, small enough for f32 when the two are near, as camera and actor are.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)] // near positions
    pub fn to(&self, to: &Self) -> [f32; 3] {
        std::array::from_fn(|axis| {
            let chunks = i64::from(to.chunk[axis]) - i64::from(self.chunk[axis]);
            let metres = chunks as f64 * CHUNK_METRES + f64::from(to.offset[axis]) - f64::from(self.offset[axis]);
            metres as f32
        })
    }

    pub fn is_valid(&self) -> bool {
        self.offset.iter().all(|o| (0.0..CHUNK_METRES_F32).contains(o))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_carries_into_chunks_and_back() {
        let far = MorkPosition { chunk: [100_000, 0, -50_000], offset: [7.5, 1.0, 0.25] };
        let moved = far.moved([1.0, -2.0, -0.5]).expect("a short move");
        assert_eq!(moved.chunk, [100_001, -1, -50_001]);
        assert_eq!(moved.offset, [0.5, 7.0, 7.75]);
        assert_eq!(far.to(&moved), [1.0, -2.0, -0.5]);
        assert!(moved.is_valid());
        assert!(!MorkPosition { chunk: [0; 3], offset: [f32::NAN, 0.0, 0.0] }.is_valid());
    }

    #[test]
    fn a_point_is_in_the_voxel_whose_centre_it_is_near() {
        for voxel in [[0, 0, 0], [15, 16, -1], [-16, -17, 1_600_000]] {
            let centre = MorkPosition::of_voxel_centre(voxel);
            assert_eq!(centre.voxel(), voxel);
            assert_eq!(centre.moved([0.24, -0.24, 0.24]).expect("near").voxel(), voxel);
            assert_ne!(centre.moved([0.26, 0.0, 0.0]).expect("near").voxel(), voxel);
        }
    }

    #[test]
    fn a_move_too_long_or_past_the_world_is_refused() {
        let origin = MorkPosition::default();
        assert!(origin.moved([MAX_MOVE_METRES, -MAX_MOVE_METRES, 0.0]).is_some());
        assert_eq!(origin.moved([MAX_MOVE_METRES * 2.0, 0.0, 0.0]), None);
        assert_eq!(origin.moved([0.0, f32::MAX, 0.0]), None);
        assert_eq!(origin.moved([0.0, 0.0, f32::INFINITY]), None);
        let edge = MorkPosition { chunk: [i32::MAX, 0, 0], offset: [7.0, 0.0, 0.0] };
        assert_eq!(edge.moved([2.0, 0.0, 0.0]), None);
    }
}
