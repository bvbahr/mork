//! World positions as an integer chunk coordinate plus an f32 offset inside the chunk (D-NSOU4ADVCOQXUYOB). All
//! arithmetic across chunk borders goes through here.

/// A chunk's edge in metres: 16 blocks of half a metre.
pub const ACTORS_CHUNK_METRES: f32 = 8.0;
const CHUNK: f64 = ACTORS_CHUNK_METRES as f64;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ActorsPosition {
    pub chunk: [i32; 3],
    /// Metres from the chunk's low corner, each in [0, ACTORS_CHUNK_METRES).
    pub offset: [f32; 3],
}

impl ActorsPosition {
    /// Moved by `delta` metres, carried into the chunk coordinate so the offset stays inside its chunk.
    pub fn moved(&self, delta: [f32; 3]) -> Self {
        let mut out = *self;
        for axis in 0..3 {
            let metres = f64::from(self.offset[axis]) + f64::from(delta[axis]);
            let mut chunks = (metres / CHUNK).floor();
            let mut offset = (metres - chunks * CHUNK) as f32;
            // Rounding to f32 can land exactly on the edge, which belongs to the next chunk.
            if offset >= ACTORS_CHUNK_METRES {
                chunks += 1.0;
                offset = 0.0;
            }
            out.chunk[axis] = self.chunk[axis].wrapping_add(chunks as i32);
            out.offset[axis] = offset;
        }
        out
    }

    /// Metres from `self` to `to`, small enough for f32 when the two are near, as camera and actor are.
    pub fn to(&self, to: &Self) -> [f32; 3] {
        let mut out = [0.0; 3];
        for axis in 0..3 {
            let chunks = i64::from(to.chunk[axis]) - i64::from(self.chunk[axis]);
            let metres = chunks as f64 * CHUNK + f64::from(to.offset[axis]) - f64::from(self.offset[axis]);
            out[axis] = metres as f32;
        }
        out
    }

    pub fn is_valid(&self) -> bool {
        self.offset.iter().all(|o| o.is_finite() && (0.0..ACTORS_CHUNK_METRES).contains(o))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_carries_into_chunks_and_back() {
        let far = ActorsPosition { chunk: [100_000, 0, -50_000], offset: [7.5, 1.0, 0.25] };
        let moved = far.moved([1.0, -2.0, -0.5]);
        assert_eq!(moved.chunk, [100_001, -1, -50_001]);
        assert_eq!(moved.offset, [0.5, 7.0, 7.75]);
        assert_eq!(far.to(&moved), [1.0, -2.0, -0.5]);
        assert!(moved.is_valid());
    }
}
