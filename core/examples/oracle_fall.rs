//! How a body falls and what bears it, as the Rust has it, for the port to Blood (`drawn::run` says how it is called, and
//! `stepped` how a case lies).

use std::error::Error;

use mork_core::world;

mod drawn;
mod stepped;

fn main() -> Result<(), Box<dyn Error>> {
    drawn::run::<stepped::cases::Steps<{ stepped::cases::FALL }>>()
}
