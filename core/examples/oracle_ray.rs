//! What a ray meets on the ground, as the Rust has it, for the port to Blood (`drawn::run` says how it is called, and
//! `stepped::rays` how a case lies).

use std::error::Error;

use mork_core::world;

mod drawn;
mod stepped;

fn main() -> Result<(), Box<dyn Error>> {
    drawn::run::<stepped::rays::Rays>()
}
