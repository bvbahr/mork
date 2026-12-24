//! A trial of rougher beam shadows on actors: in place of a walk a fragment, a few walks an actor and beam, and a
//! record the fragment looks itself up in. The records are relative to the body: its feet and its bones.

use super::{Beam, OpacityBox};
use crate::actors::position::MorkPosition;

/// The words of one actor's record for one beam.
pub const SHADE_WORDS: usize = 1;

/// An actor as a beam's record is made of it, all in metres from one position.
#[derive(Clone, Copy, Debug)]
pub struct ShadeFigure<'a> {
    pub feet: [f32; 3],
    /// The middle of each bone's vertices as posed, not a number for a bone with none.
    pub bones: &'a [[f32; 3]],
}

impl OpacityBox<'_> {
    /// Writes `figure`'s record for `beam` into `out`, `SHADE_WORDS` long, `figure` in metres from `at`.
    pub fn shade(&self, _beam: &Beam, _at: &MorkPosition, _figure: ShadeFigure<'_>, out: &mut [u32]) {
        out.fill(0);
    }
}
