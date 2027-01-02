//! What a step gathers of ground with plants on it, as the Rust has it, for the port to Blood (`drawn::run` says how it
//! is called, and `faceted::gathers` how a case lies).

use std::error::Error;

use mork_core::world;

mod drawn;
mod faceted;

fn main() -> Result<(), Box<dyn Error>> {
    drawn::run::<faceted::gathers::Gathers<true>>()
}
