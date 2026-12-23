//! The stage: what is carved out of the field, and the list of digs and placed blocks that both sides read.

use super::field::{Bore, Field, Flat};
use super::rules::Act;

/// The passages and the levelled places that belong to the field itself.
pub fn carved() -> (Vec<Bore>, Vec<Flat>) {
    (Vec::new(), Vec::new())
}

pub fn acts(_field: &Field) -> Vec<Act> {
    Vec::new()
}
