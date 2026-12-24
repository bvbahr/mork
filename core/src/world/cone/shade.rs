//! A trial of rougher beam shadows on actors: in place of a walk a fragment, a few walks an actor and beam, and a
//! record the fragment looks itself up in. The records are relative to the body: its feet and its bones.
//!
//! Way C, a value for each limb: whether the walk to each bone's middle is clear.

#![allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, clippy::cast_precision_loss)]
#![allow(clippy::cast_sign_loss)]

use super::{BEAM_BOX_SIDE, Beam, OpacityBox, Walk, beam_box_origin, proof_from};
use crate::actors::position::MorkPosition;
use crate::actors::rigs::MAX_BONES;
use crate::world::coords::{SHIFT, VOXELS_PER_METRE};

/// The words of one actor's record for one beam: a bit a bone.
pub const SHADE_WORDS: usize = MAX_BONES.div_ceil(32);

/// An actor as a beam's record is made of it, all in metres from one position.
#[derive(Clone, Copy, Debug)]
pub struct ShadeFigure<'a> {
    pub feet: [f32; 3],
    /// The middle of each bone's vertices as posed, not a number for a bone with none.
    pub bones: &'a [[f32; 3]],
}

impl OpacityBox<'_> {
    /// Whether the walk from `beam`'s eye to `point`, in the beam's frame, is clear; false past the box.
    fn sees(&self, beam: &Beam, point: [f32; 3]) -> bool {
        let origin = beam_box_origin(self.centre);
        let shift = [
            (beam.frame.x << SHIFT) - origin.x,
            (beam.frame.y << SHIFT) - origin.y,
            (beam.frame.z << SHIFT) - origin.z,
        ];
        let inside = (0..3).all(|axis| {
            let at = point[axis].floor() + shift[axis] as f32;
            at >= 0.0 && at < BEAM_BOX_SIDE as f32
        });
        inside && self.walk(beam.frame, Walk::new(beam.eye, point))
    }

    /// Writes `figure`'s record for `beam` into `out`, `SHADE_WORDS` long, `figure` in metres from `at`: a bit a
    /// bone, set where its middle is lit.
    pub fn shade(&self, beam: &Beam, at: &MorkPosition, figure: ShadeFigure<'_>, out: &mut [u32]) {
        out.fill(0);
        let Some(from) = proof_from(beam.frame, at) else { return };
        let metres = VOXELS_PER_METRE as f32;
        for (bone, middle) in figure.bones.iter().enumerate().take(MAX_BONES) {
            if middle[1].is_finite() && self.sees(beam, std::array::from_fn(|axis| from[axis] + middle[axis] * metres))
            {
                out[bone / 32] |= 1 << (bone % 32);
            }
        }
    }
}
