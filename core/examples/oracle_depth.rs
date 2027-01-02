//! What the depth says of a box in a cell, as the Rust has it, for the port to Blood (`drawn::run` says how it is
//! called, and `faceted::depths` how a case lies).

use std::error::Error;

use mork_core::world;

mod drawn;
mod faceted;

fn main() -> Result<(), Box<dyn Error>> {
    drawn::run::<faceted::depths::Depths>()
}
