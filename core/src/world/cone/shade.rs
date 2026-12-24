//! A trial of rougher beam shadows on actors: in place of a walk a fragment, a few walks an actor and beam, and a
//! record the fragment looks itself up in. The records are relative to the body: its feet and its bones.
//!
//! Way A, a height for each figure: the height from which the upright line through its feet is seen.

#![allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, clippy::cast_precision_loss)]
#![allow(clippy::cast_sign_loss)]

use super::{BEAM_BOX_SIDE, Beam, OpacityBox, Walk, beam_box_origin, proof_from};
use crate::actors::position::MorkPosition;
use crate::world::coords::{SHIFT, VOXELS_PER_METRE};

/// The words of one actor's record for one beam.
pub const SHADE_WORDS: usize = 1;

/// The times the span between a blocked height and a clear one is halved.
const HALVINGS: u32 = 4;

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

    /// The height from which the upright line at (`x`, `z`) is seen, searched between `low` and `high`: the least
    /// `f32` where its foot is seen, the greatest where neither its top nor its middle is.
    fn seen_from(&self, beam: &Beam, [x, z]: [f32; 2], low: f32, high: f32) -> f32 {
        let sees = |y: f32| self.sees(beam, [x, y, z]);
        if sees(low) {
            return f32::MIN;
        }
        let mut clear = high;
        if !sees(clear) {
            clear = f32::midpoint(low, high);
            if !sees(clear) {
                return f32::MAX;
            }
        }
        let mut blocked = low;
        for _ in 0..HALVINGS {
            let middle = f32::midpoint(blocked, clear);
            if sees(middle) {
                clear = middle;
            } else {
                blocked = middle;
            }
        }
        f32::midpoint(blocked, clear)
    }

    /// Writes `figure`'s record for `beam` into `out`, `SHADE_WORDS` long, `figure` in metres from `at`: the
    /// height, in those metres, from which it is lit.
    pub fn shade(&self, beam: &Beam, at: &MorkPosition, figure: ShadeFigure<'_>, out: &mut [u32]) {
        let metres = VOXELS_PER_METRE as f32;
        let Some(from) = proof_from(beam.frame, at) else {
            out[0] = f32::MAX.to_bits();
            return;
        };
        let (low, high) = figure
            .bones
            .iter()
            .filter(|bone| bone[1].is_finite())
            .fold((f32::MAX, f32::MIN), |(low, high), bone| (low.min(bone[1]), high.max(bone[1])));
        if low > high {
            out[0] = f32::MAX.to_bits();
            return;
        }
        let across = [from[0] + figure.feet[0] * metres, from[2] + figure.feet[2] * metres];
        let seen = self.seen_from(beam, across, from[1] + low * metres, from[1] + high * metres);
        // The ends stay as far past every height as they are.
        let height = if seen.abs() < f32::MAX { (seen - from[1]) / metres } else { seen };
        out[0] = height.to_bits();
    }
}
