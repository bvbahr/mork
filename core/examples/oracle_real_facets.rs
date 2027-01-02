//! What the ground of generated chunks answers, as the Rust has it, for the port to Blood: `write FILE CHUNKS`.

use std::error::Error;

mod real;

fn main() -> Result<(), Box<dyn Error>> {
    real::write(|chunk| real::recorded::answers(&chunk.ground))
}
