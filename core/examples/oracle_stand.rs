//! Whether something bears a body, and where in a column there is a place to stand, as the Rust has it, for the port to
//! Blood (`drawn::run` says how it is called, and `stepped` how a case lies).

use std::error::Error;

use mork_core::world;

mod drawn;
mod stepped;

fn main() -> Result<(), Box<dyn Error>> {
    drawn::run::<stepped::cases::Steps<{ stepped::cases::STAND }>>()
}
