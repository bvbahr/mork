//! How far a box gets over the ground and what stops it, as the Rust has it, for the port to Blood (`drawn::run` says
//! how it is called, and `faceted::sweeps` how a case lies).

use std::error::Error;

use mork_core::world;

mod drawn;
mod faceted;

fn main() -> Result<(), Box<dyn Error>> {
    drawn::run::<faceted::sweeps::Sweeps<false>>()
}
