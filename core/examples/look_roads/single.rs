//! `look_drive`'s physics and driver, in single precision as the game would run them.

pub use rapier3d as rapier;
#[path = "../look_drive/drive.rs"]
pub mod drive;
#[path = "../look_drive/sim.rs"]
pub mod sim;
