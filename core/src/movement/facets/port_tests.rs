//! What the port to Blood is held to and only these tests can reach. They assert nothing and write nothing of their own
//! accord, so they are ignored: the port's tests say which of them gave them a figure or a file.

use crate::movement::heading_sin_cos;
use crate::world::hash::{OFFSET_BASIS, fnv1a_step};

/// One digest of every heading's sine and cosine, for `blood/core/movement/movement_tests.blood`.
#[test]
#[ignore = "prints a figure for the port"]
fn print_the_digest_of_every_heading() {
    let bits = (0..=u16::MAX).map(heading_sin_cos).flat_map(|(sin, cos)| [sin.to_bits(), cos.to_bits()]);
    println!("{:#018x}", bits.flat_map(u32::to_le_bytes).fold(OFFSET_BASIS, fnv1a_step));
}
