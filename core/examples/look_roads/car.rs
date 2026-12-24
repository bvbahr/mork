//! The frozen car of `look_drive`, and beside it the same with another grip, for a run that decides nothing.

use std::sync::LazyLock;

pub use crate::look_car::{Car, FROZEN, GRAVITY};

/// `LOOK_ROADS_GRIP` puts another peak grip in the place of the car's own; the sliding one keeps its share of it.
pub static CAR: LazyLock<Car> = LazyLock::new(|| match std::env::var("LOOK_ROADS_GRIP") {
    Ok(grip) => {
        let grip: f64 = grip.parse().expect("a grip");
        Car { grip, grip_sliding: grip * FROZEN.grip_sliding / FROZEN.grip, ..FROZEN }
    }
    Err(_) => FROZEN,
});
